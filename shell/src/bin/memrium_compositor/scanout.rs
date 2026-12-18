//! Direct scan-out: when all there is on the screen is one fullscreen window's picture, its buffer is given to the
//! monitor as it is, and nothing is composed. Off unless `MEMRIUM_SCANOUT=1` is set; whatever the screen does not take
//! is composed as before.

use crate::state::{Held, State};
use drm::buffer::{DrmFourcc, PlanarBuffer};
use drm::control::{self, crtc, framebuffer, Device as ControlDevice, PageFlipFlags};
use memrium_de::renderer::{panel_box, Item, Panel};
use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::allocator::Buffer as _;
use smithay::reexports::wayland_server::{backend::ObjectId, protocol::wl_buffer::WlBuffer, Resource};
use std::collections::{HashMap, HashSet};
use std::os::fd::AsFd;

/// A picture that could go to the screen as it is.
pub struct Found {
    buffer: WlBuffer,
    dmabuf: Dmabuf,
    /// which drawing of the buffer this is
    generation: u64,
}

/// What the frame builder and the backend tell each other.
#[derive(Default)]
pub struct Direct {
    /// the backend can take a picture this frame
    pub allowed: bool,
    /// set by the frame builder in place of drawing
    pub found: Option<Found>,
    /// buffers the screen did not take
    refused: HashSet<ObjectId>,
}

impl State {
    /// The picture that is all there is to see, when there is one.
    pub(crate) fn direct_candidate(&self, shell: &[Panel], items: &[Item<'_>]) -> Option<Found> {
        // (whoever reads the composed picture has to get one)
        let read = self.capturing || self.recording.is_some() || !self.screencopies.is_empty() || self.ext.waiting();
        if !self.direct.allowed || read || !self.allow_skip || !self.persistent_target || !self.fullscreen_on_top() {
            return None;
        }
        let [w, h] = self.size;
        let on_screen = |b: [f32; 4]| b[0] < w - 0.5 && b[1] < h - 0.5 && b[2] > 0.5 && b[3] > 0.5;
        if shell.iter().any(|p| on_screen(panel_box(p))) || items.iter().any(|i| matches!(i, Item::Warp(Some(_)))) {
            return None;
        }
        let top = items.iter().rev().find(|i| !matches!(i, Item::Warp(_) | Item::Opaque(_)) && !matches!(i, Item::Frame { panels, .. } if panels.is_empty()))?;
        let &Item::Surface { tex, rect, clip: None, alpha, veil, hole: None, .. } = top else { return None };
        let whole = rect[0].abs() < 0.5 && rect[1].abs() < 0.5 && (rect[2] - w).abs() < 0.5 && (rect[3] - h).abs() < 0.5;
        if !whole || alpha < 0.999 || veil < 0.999 {
            return None;
        }
        let node = self.surfaces.values().find(|n| n.tex.as_deref().is_some_and(|t| std::ptr::eq(t, tex)))?;
        // (a see-through window shows what is under it, which the screen alone cannot)
        let solid = tex.opaque || node.opaque.is_some_and(|o| o[0] <= 0.5 && o[1] <= 0.5 && o[2] >= w - 0.5 && o[3] >= h - 0.5);
        let buffer = node.dma_buf.as_ref()?.buf.clone()?;
        if !solid || self.direct.refused.contains(&buffer.id()) {
            return None;
        }
        let dmabuf = smithay::wayland::dmabuf::get_dmabuf(&buffer).ok()?.clone();
        Some(Found { generation: tex.generation(), buffer, dmabuf })
    }
}

/// A client's buffer as DRM is told about it.
struct Client {
    size: (u32, u32),
    format: DrmFourcc,
    modifier: Option<drm::buffer::DrmModifier>,
    pitch: u32,
    offset: u32,
    handle: drm::buffer::Handle,
}

impl PlanarBuffer for Client {
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn format(&self) -> DrmFourcc {
        self.format
    }
    fn modifier(&self) -> Option<drm::buffer::DrmModifier> {
        self.modifier
    }
    fn pitches(&self) -> [u32; 4] {
        [self.pitch, 0, 0, 0]
    }
    fn handles(&self) -> [Option<drm::buffer::Handle>; 4] {
        [Some(self.handle), None, None, None]
    }
    fn offsets(&self) -> [u32; 4] {
        [self.offset, 0, 0, 0]
    }
}

fn framebuffer_of(card: &impl ControlDevice, found: &Found, size: (u32, u32)) -> Result<framebuffer::Handle, String> {
    let d = &found.dmabuf;
    let got = (d.size().w as u32, d.size().h as u32);
    if got != size {
        return Err(format!("its size is {}x{}", got.0, got.1));
    }
    if d.num_planes() != 1 {
        return Err("it has more than one plane".into());
    }
    let format = d.format();
    // (the older page flip keeps the format the screen has: ours is XRGB8888)
    let code = format.code as u32;
    if code != DrmFourcc::Xrgb8888 as u32 && code != DrmFourcc::Argb8888 as u32 {
        return Err(format!("its format is {:?}", format.code));
    }
    let modifier = u64::from(format.modifier);
    // (all ones short of the top byte: "whatever the driver chose")
    let modifier = (modifier != 0x00ff_ffff_ffff_ffff).then(|| modifier.into());
    let fd = d.handles().next().ok_or("no plane")?;
    let handle = card.prime_fd_to_buffer(fd.as_fd()).map_err(|e| format!("prime import: {e}"))?;
    let planar = Client { size, format: DrmFourcc::Xrgb8888, modifier, pitch: d.strides().next().unwrap_or(0), offset: d.offsets().next().unwrap_or(0), handle };
    let flags = if modifier.is_some() { control::FbCmd2Flags::MODIFIERS } else { control::FbCmd2Flags::empty() };
    let fb = card.add_planar_framebuffer(&planar, flags).map_err(|e| format!("framebuffer: {e}"));
    // the framebuffer keeps the buffer alive
    let _ = card.close_buffer(handle);
    fb
}

/// The backend's side: what is on the screen of the clients' own buffers.
#[derive(Default)]
pub struct Scan {
    fbs: HashMap<ObjectId, framebuffer::Handle>,
    /// on the screen now, and asked for at the next vblank
    front: Option<WlBuffer>,
    pending: Option<WlBuffer>,
    shown: Option<(ObjectId, u64)>,
    /// nothing is being composed
    pub active: bool,
    /// buffers the client has replaced that the screen still reads
    kept: Vec<Held>,
}

impl Scan {
    fn reads(&self, b: &WlBuffer) -> bool {
        self.front.as_ref() == Some(b) || self.pending.as_ref() == Some(b)
    }

    /// Hands buffers back to their clients, but those the screen still reads.
    pub fn give_back(&mut self, held: impl IntoIterator<Item = Held>) {
        for h in held {
            if h.buf.as_ref().is_some_and(|b| self.reads(b)) {
                self.kept.push(h);
            } else {
                h.done();
            }
        }
    }

    /// Puts a picture on the screen at the next vblank. `Ok(false)`: it is there already.
    pub fn show(&mut self, card: &impl ControlDevice, crtc: crtc::Handle, size: (u32, u32), found: &Found) -> Result<bool, String> {
        let id = found.buffer.id();
        if self.active && self.shown == Some((id.clone(), found.generation)) {
            return Ok(false);
        }
        let fb = match self.fbs.get(&id) {
            Some(&fb) => fb,
            None => {
                let fb = framebuffer_of(card, found, size)?;
                self.fbs.insert(id.clone(), fb);
                fb
            }
        };
        card.page_flip(crtc, fb, PageFlipFlags::EVENT, None).map_err(|e| format!("page flip: {e}"))?;
        if !self.active {
            eprintln!("scanout: a fullscreen window's picture goes to the screen as it is");
        }
        self.pending = Some(found.buffer.clone());
        self.shown = Some((id, found.generation));
        self.active = true;
        Ok(true)
    }

    /// A composed frame is on its way to the screen instead.
    pub fn composing(&mut self) {
        if std::mem::take(&mut self.active) {
            eprintln!("scanout: composed again");
        }
    }

    /// The flip that was asked for happened.
    pub fn flipped(&mut self) {
        self.front = self.pending.take();
        let held = std::mem::take(&mut self.kept);
        self.give_back(held);
    }

    /// After a mode set or a switch of consoles: the screen has a picture of ours again.
    pub fn reset(&mut self) {
        (self.front, self.pending, self.shown, self.active) = (None, None, None, false);
        let held = std::mem::take(&mut self.kept);
        self.give_back(held);
    }

    /// Lets go of framebuffers of buffers that are gone.
    pub fn prune(&mut self, card: &impl ControlDevice, alive: impl Fn(&ObjectId) -> bool) {
        let gone: Vec<ObjectId> = self.fbs.keys().filter(|id| !alive(id) && ![&self.front, &self.pending].iter().any(|b| b.as_ref().is_some_and(|b| b.id() == **id))).cloned().collect();
        for id in gone {
            if let Some(fb) = self.fbs.remove(&id) {
                let _ = card.destroy_framebuffer(fb);
            }
        }
    }
}

impl Direct {
    /// The screen did not take this picture: not tried again.
    pub fn refuse(&mut self, found: &Found, why: &str) {
        eprintln!("scanout: not taken, composed instead ({why})");
        self.refused.insert(found.buffer.id());
    }
}
