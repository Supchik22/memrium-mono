//! A picture another process drew, shown without being copied: its graphics buffer (dmabuf) goes straight to the
//! compositor, on a surface of its own under the window (a browser's page, a video).
//!
//! The program sets [`Host::foreign`](crate::app::Host::foreign) every frame while [`Host::dmabuf`](crate::app::Host::dmabuf)
//! is true, and leaves that part of the window unpainted; the rest of the window it paints itself, the background
//! included (the runtime paints none then). A buffer handed over stays in use until `App::foreign_released` names it:
//! only then may whoever drew it draw into it again.

use smithay_client_toolkit::dmabuf::DmabufState;
use smithay_client_toolkit::globals::GlobalData;
use smithay_client_toolkit::reexports::protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1::{Flags, ZwpLinuxBufferParamsV1};
use std::os::fd::{AsFd, OwnedFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_subsurface::WlSubsurface, wl_surface::WlSurface};
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;

/// One plane of a graphics buffer.
#[derive(Debug)]
pub struct Plane {
    pub fd: OwnedFd,
    pub offset: u32,
    pub stride: u32,
}

/// A graphics buffer made elsewhere.
#[derive(Debug)]
pub struct DmaBuf {
    id: u64,
    pub width: u32,
    pub height: u32,
    /// the DRM fourcc of its pixels, and how they lie in memory
    pub format: u32,
    pub modifier: u64,
    pub planes: Vec<Plane>,
}

/// Two are the same only when they are one.
impl PartialEq for DmaBuf {
    fn eq(&self, other: &DmaBuf) -> bool {
        self.id == other.id
    }
}

impl DmaBuf {
    pub fn new(width: u32, height: u32, format: u32, modifier: u64, planes: Vec<Plane>) -> DmaBuf {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        DmaBuf { id: NEXT.fetch_add(1, Ordering::Relaxed), width, height, format, modifier, planes }
    }

    /// What `App::foreign_released` and `App::foreign_failed` call it.
    pub fn id(&self) -> u64 {
        self.id
    }
}

/// What to show under the window in this frame.
#[derive(Clone, Debug)]
pub struct Foreign {
    pub buffer: Arc<DmaBuf>,
    /// goes up when the buffer holds a new picture
    pub serial: u64,
    /// the room for it in the window (logical px)
    pub dest: [f32; 4],
    /// buffer pixels per logical pixel: the picture is shown at its own size, cut where the room ends
    pub scale: f32,
}

enum Made {
    Waiting(ZwpLinuxBufferParamsV1),
    Ready(WlBuffer),
}

pub(crate) struct Surfaces {
    pub surface: WlSurface,
    pub subsurface: WlSubsurface,
    pub viewport: Option<WpViewport>,
}

impl Drop for Surfaces {
    fn drop(&mut self) {
        self.subsurface.destroy();
        if let Some(v) = self.viewport.take() {
            v.destroy();
        }
        self.surface.destroy();
    }
}

/// What the runtime has to tell the program after a change.
#[derive(Default)]
pub(crate) struct News {
    pub released: Vec<u64>,
    pub failed: Vec<u64>,
    /// the window itself must be committed (the surface was made or moved)
    pub commit_window: bool,
}

pub(crate) struct ForeignLayer {
    pub state: DmabufState,
    /// the (format, modifier) pairs the compositor takes
    pub formats: Vec<(u32, u64)>,
    pub surfaces: Option<Surfaces>,
    buffers: Vec<(u64, Weak<DmaBuf>, Made)>,
    /// to be shown as soon as its buffer is made
    next: Option<Foreign>,
    attached: Option<(u64, u64)>,
    place: [i32; 2],
    shape: [i32; 4],
}

impl ForeignLayer {
    pub fn new(state: DmabufState) -> ForeignLayer {
        ForeignLayer { state, formats: Vec::new(), surfaces: None, buffers: Vec::new(), next: None, attached: None, place: [i32::MIN; 2], shape: [0; 4] }
    }

    pub fn takes(&self, b: &DmaBuf) -> bool {
        self.formats.contains(&(b.format, b.modifier))
    }

    /// Show `wanted` (nothing: take the surface off the screen).
    pub fn show<D>(&mut self, wanted: Option<Foreign>, viewport_used: bool, buffer_scale: i32, qh: &QueueHandle<D>) -> News
    where
        D: Dispatch<ZwpLinuxBufferParamsV1, GlobalData> + 'static,
    {
        let mut news = News::default();
        // one that waited and is passed over was never on the screen: it is free
        if let Some(old) = self.next.take() {
            let id = old.buffer.id;
            if wanted.as_ref().is_none_or(|w| w.buffer.id != id) && self.attached.is_none_or(|a| a.0 != id) {
                news.released.push(id);
            }
        }
        let attached = self.attached;
        self.buffers.retain(|(id, alive, made)| {
            let keep = alive.strong_count() > 0 || attached.is_some_and(|a| a.0 == *id);
            if !keep {
                match made {
                    Made::Waiting(p) => p.destroy(),
                    Made::Ready(b) => b.destroy(),
                }
            }
            keep
        });
        let Some(f) = wanted else {
            if let (Some(s), Some(_)) = (&self.surfaces, self.attached.take()) {
                s.surface.attach(None, 0, 0);
                s.surface.commit();
            }
            return news;
        };
        let Some(s) = &self.surfaces else { return news };
        let at = [f.dest[0].round() as i32, f.dest[1].round() as i32];
        if at != self.place {
            self.place = at;
            s.subsurface.set_position(at[0], at[1]);
            news.commit_window = true;
        }
        let made = self.buffers.iter().find(|b| b.0 == f.buffer.id).map(|b| &b.2);
        let buffer = match made {
            Some(Made::Ready(b)) => b.clone(),
            Some(Made::Waiting(_)) => {
                self.next = Some(f);
                return news;
            }
            None => {
                let Ok(params) = self.state.create_params(qh).map_err(|_| ()).and_then(|p| if self.takes(&f.buffer) { Ok(p) } else { Err(()) }) else {
                    news.failed.push(f.buffer.id);
                    return news;
                };
                for (i, plane) in f.buffer.planes.iter().enumerate() {
                    params.add(plane.fd.as_fd(), i as u32, plane.offset, plane.stride, f.buffer.modifier);
                }
                let params = params.create(f.buffer.width as i32, f.buffer.height as i32, f.buffer.format, Flags::empty());
                self.buffers.push((f.buffer.id, Arc::downgrade(&f.buffer), Made::Waiting(params)));
                self.next = Some(f);
                return news;
            }
        };
        // what of the buffer fits the room, and how big that is on the screen
        let scale = f.scale.max(0.1);
        let (bw, bh) = (f.buffer.width as f32, f.buffer.height as f32);
        let w = (bw / scale).min(f.dest[2]).round().max(1.0);
        let h = (bh / scale).min(f.dest[3]).round().max(1.0);
        let shape = [w as i32, h as i32, (w * scale).min(bw).round() as i32, (h * scale).min(bh).round() as i32];
        let now = (f.buffer.id, f.serial);
        if self.attached == Some(now) && self.shape == shape {
            return news;
        }
        match &s.viewport {
            Some(v) if viewport_used => {
                s.surface.set_buffer_scale(1);
                v.set_source(0.0, 0.0, shape[2].max(1) as f64, shape[3].max(1) as f64);
                v.set_destination(shape[0], shape[1]);
            }
            _ => s.surface.set_buffer_scale(buffer_scale),
        }
        if self.attached != Some(now) {
            s.surface.attach(Some(&buffer), 0, 0);
            s.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        }
        s.surface.commit();
        self.attached = Some(now);
        self.shape = shape;
        news
    }

    /// A buffer asked for was made: returns what waits for it.
    pub fn made(&mut self, params: &ZwpLinuxBufferParamsV1, buffer: Option<WlBuffer>) -> (Option<u64>, Option<Foreign>) {
        let Some(i) = self.buffers.iter().position(|b| matches!(&b.2, Made::Waiting(p) if p == params)) else { return (None, None) };
        params.destroy();
        let id = self.buffers[i].0;
        match buffer {
            Some(b) => {
                self.buffers[i].2 = Made::Ready(b);
                let next = self.next.take_if(|n| n.buffer.id == id);
                (None, next)
            }
            None => {
                self.buffers.remove(i);
                self.next.take_if(|n| n.buffer.id == id);
                (Some(id), None)
            }
        }
    }

    /// The compositor let go of a buffer.
    pub fn released(&self, buffer: &WlBuffer) -> Option<u64> {
        self.buffers.iter().find(|b| matches!(&b.2, Made::Ready(r) if r == buffer)).map(|b| b.0)
    }
}
