//! The phone as a second monitor: a monitor that no cable leads to. While a program is connected to
//! `$XDG_RUNTIME_DIR/memrium-vmon.sock` (Memrium Link's service, when the switch in the phone's tray menu is on) the
//! desktop gets one more monitor to the right of the others. What changes on it goes out as JPEG pictures, and the
//! touches that come back move the pointer on it. With nobody connected nothing is drawn and nothing is copied.
//!
//! Every message, both ways: one byte of kind, a little-endian `u32` length, that many bytes.
//!   from the other side: `H` width, height of its screen · `A` a picture has been shown · `T` action (0 down, 1 move,
//!   2 up, 3 cancel), x, y · `S` x, y, dx, dy (scrolling) · `R` x, y (right click)
//!   to it: `M` width, height of the monitor · `F` x, y, width, height, JPEG · `C` side, hot x, hot y, the pointer's
//!   picture (ARGB words, not premultiplied) · `P` x, y, shown (where the pointer is)
//! Numbers are `u32`, positions `f32` / `i32`, all in the monitor's own pixels.

use crate::state::State;
use memrium_de::display::{bounds, Placed};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const NAME: &str = "Phone";
/// The shortest time between two pictures.
const PACE: Duration = Duration::from_millis(30);
/// Pictures on the way that have not been shown yet: more would only add delay.
const IN_FLIGHT: u32 = 2;
const QUALITY: u8 = 80;

#[derive(Debug, PartialEq)]
enum In {
    Hello(u32, u32),
    Shown,
    Touch(u32, f32, f32),
    Scroll(f32, f32, f32, f32),
    Right(f32, f32),
    Gone,
}

enum Out {
    Message(u8, Vec<u8>),
    /// BGRA (or RGBA) pixels of a part of the monitor, made into a JPEG on the writer's thread
    Picture { rect: [u32; 4], pixels: Vec<u8>, bgra: bool },
}

struct Client {
    tx: Sender<Out>,
    rx: Receiver<In>,
    /// a byte arrives here with every message, so the loop wakes up
    wake: UnixStream,
    stream: UnixStream,
    size: Option<(u32, u32)>,
    pressed: bool,
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }
}

struct Copying {
    buffer: wgpu::Buffer,
    rect: [u32; 4],
    padded: u32,
    /// 0 waiting, 1 mapped, 2 failed
    done: Arc<AtomicU8>,
}

pub struct VMon {
    listener: Option<UnixListener>,
    client: Option<Client>,
    layout_dirty: bool,
    /// where the monitor lies on the renderer's canvas, device px
    rect: Option<[u32; 4]>,
    /// what changed on it and has not been sent, in its own pixels
    dirty: Option<[u32; 4]>,
    copying: Option<Copying>,
    in_flight: u32,
    last: Instant,
    cursor_gen: Option<u32>,
    pointer: Option<(i32, i32, bool)>,
}

pub fn socket_path() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| std::path::PathBuf::from(d).join("memrium-vmon.sock"))
}

/// The monitor's size for a screen of `w` x `h` pixels: lying down, at most `width` wide (a phone's own pixels would
/// make everything tiny), both sides even.
pub fn monitor_size(w: u32, h: u32, width: u32) -> (u32, u32) {
    let (long, short) = (w.max(h).max(1), w.min(h).max(1));
    let mw = long.min(width).clamp(640, 2560);
    let mh = ((short as u64 * mw as u64 + long as u64 / 2) / long as u64) as u32;
    (mw & !1, mh.clamp(360, 1600) & !1)
}

fn union(a: Option<[u32; 4]>, b: [u32; 4]) -> [u32; 4] {
    let Some(a) = a else { return b };
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
}

/// The part of the canvas region `r` that lies on the monitor at `m`, in the monitor's pixels.
fn on_monitor(r: [u32; 4], m: [u32; 4]) -> Option<[u32; 4]> {
    let (x0, y0) = (r[0].max(m[0]), r[1].max(m[1]));
    let (x1, y1) = ((r[0] + r[2]).min(m[0] + m[2]), (r[1] + r[3]).min(m[1] + m[3]));
    (x1 > x0 && y1 > y0).then(|| [x0 - m[0], y0 - m[1], x1 - x0, y1 - y0])
}

fn read_message(from: &mut impl Read) -> std::io::Result<Option<In>> {
    let mut head = [0u8; 5];
    from.read_exact(&mut head)?;
    let len = u32::from_le_bytes(head[1..].try_into().unwrap()) as usize;
    if len > 64 {
        return Err(std::io::Error::other("a message too long"));
    }
    let mut body = vec![0u8; len];
    from.read_exact(&mut body)?;
    let word = |i: usize| body.get(i * 4..i * 4 + 4).map(|b| <[u8; 4]>::try_from(b).unwrap());
    let u = |i| word(i).map(u32::from_le_bytes);
    let f = |i| word(i).map(f32::from_le_bytes).filter(|v| v.is_finite());
    let parsed = (|| {
        Some(match head[0] {
            b'H' => In::Hello(u(0)?, u(1)?),
            b'A' => In::Shown,
            b'T' => In::Touch(u(0)?, f(1)?, f(2)?),
            b'S' => In::Scroll(f(0)?, f(1)?, f(2)?, f(3)?),
            b'R' => In::Right(f(0)?, f(1)?),
            _ => return None,
        })
    })();
    Ok(parsed)
}

fn write_message(to: &mut impl Write, kind: u8, body: &[u8]) -> std::io::Result<()> {
    let mut head = [kind, 0, 0, 0, 0];
    head[1..].copy_from_slice(&(body.len() as u32).to_le_bytes());
    to.write_all(&head)?;
    to.write_all(body)
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn jpeg(rect: [u32; 4], pixels: &[u8], bgra: bool) -> Option<Vec<u8>> {
    let mut rgb = Vec::with_capacity(pixels.len() / 4 * 3);
    for p in pixels.chunks_exact(4) {
        rgb.extend_from_slice(&if bgra { [p[2], p[1], p[0]] } else { [p[0], p[1], p[2]] });
    }
    let mut body = words(&rect);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut body, QUALITY).encode(&rgb, rect[2], rect[3], image::ExtendedColorType::Rgb8).ok()?;
    Some(body)
}

fn connect(stream: UnixStream) -> std::io::Result<Client> {
    stream.set_nonblocking(false)?;
    let (wake, waker) = UnixStream::pair()?;
    wake.set_nonblocking(true)?;
    waker.set_nonblocking(true)?;
    let (tx, outs) = channel::<Out>();
    let (ins, rx) = channel::<In>();
    let mut from = stream.try_clone()?;
    std::thread::Builder::new().name("phone monitor in".into()).spawn(move || {
        let mut waker = waker;
        loop {
            let message = match read_message(&mut from) {
                Ok(Some(m)) => m,
                Ok(None) => continue,
                Err(_) => In::Gone,
            };
            let gone = message == In::Gone;
            let delivered = ins.send(message).is_ok();
            let _ = waker.write(&[1]);
            if gone || !delivered {
                break;
            }
        }
    })?;
    let mut to = stream.try_clone()?;
    std::thread::Builder::new().name("phone monitor out".into()).spawn(move || {
        for out in outs {
            let sent = match out {
                Out::Message(kind, body) => write_message(&mut to, kind, &body),
                Out::Picture { rect, pixels, bgra } => match jpeg(rect, &pixels, bgra) {
                    Some(body) => write_message(&mut to, b'F', &body),
                    None => Ok(()),
                },
            };
            if sent.is_err() {
                // the reader then hears the end too
                let _ = to.shutdown(std::net::Shutdown::Both);
                break;
            }
        }
    })?;
    Ok(Client { tx, rx, wake, stream, size: None, pressed: false })
}

impl VMon {
    pub fn start() -> VMon {
        let listener = socket_path().and_then(|path| {
            // a socket that still answers belongs to another compositor: leave it
            if UnixStream::connect(&path).is_ok() {
                return None;
            }
            let _ = std::fs::remove_file(&path);
            let l = UnixListener::bind(&path).map_err(|e| eprintln!("phone monitor: {}: {e}", path.display())).ok()?;
            l.set_nonblocking(true).ok()?;
            Some(l)
        });
        VMon { listener, client: None, layout_dirty: false, rect: None, dirty: None, copying: None, in_flight: 0, last: Instant::now(), cursor_gen: None, pointer: None }
    }

    /// What the loop should wake up for.
    pub fn fds(&self) -> impl Iterator<Item = RawFd> {
        [self.listener.as_ref().map(|l| l.as_raw_fd()), self.client.as_ref().map(|c| c.wake.as_raw_fd())].into_iter().flatten()
    }

    /// How long the loop may sleep at most, ms (None: as long as it likes).
    pub fn wait_ms(&self) -> Option<i32> {
        if self.copying.is_some() {
            Some(3)
        } else if self.dirty.is_some() && self.in_flight < IN_FLIGHT {
            Some(PACE.saturating_sub(self.last.elapsed()).as_millis() as i32 + 1)
        } else {
            None
        }
    }

    /// Whether the monitors have to be laid out again (true once for each change).
    pub fn take_layout_dirty(&mut self) -> bool {
        std::mem::take(&mut self.layout_dirty)
    }

    /// A change waits for a moment with no flip in flight: no new frames until then.
    pub fn layout_pending(&self) -> bool {
        self.layout_dirty
    }

    /// The monitors were set up anew without this one: add it again.
    pub fn lay_out_again(&mut self) {
        self.layout_dirty |= self.monitor().is_some();
    }

    fn monitor(&self) -> Option<(u32, u32)> {
        self.client.as_ref().and_then(|c| c.size)
    }

    /// The monitors of the desktop (`real` and, while somebody is connected, this one at their right) and the size of
    /// the canvas that holds them.
    pub fn layout(&mut self, real: &[Placed]) -> (Vec<Placed>, (u32, u32)) {
        let mut all = real.to_vec();
        if let Some((w, h)) = self.monitor() {
            let right = bounds(real).2;
            all.push(Placed { name: NAME.into(), x: right, y: 0, w, h, hz: 60, primary: false });
        }
        let (x0, y0, x1, y1) = bounds(&all);
        self.rect = all.iter().find(|p| p.name == NAME).map(|p| [(p.x - x0) as u32, (p.y - y0) as u32, p.w, p.h]);
        self.dirty = None;
        self.copying = None;
        (all, ((x1 - x0) as u32, (y1 - y0) as u32))
    }

    /// Lay the desktop out with (or again without) the monitor. Returns the canvas size.
    pub fn apply(&mut self, state: &mut State, real: &[Placed], scale: f32) -> (u32, u32) {
        let (all, canvas) = self.layout(real);
        state.apply_layout(&all, scale);
        if self.rect.is_none() {
            state.bring_windows_home();
        }
        state.invalidate();
        eprintln!("phone monitor: {}", self.rect.map_or_else(|| "off".to_string(), |r| format!("{}x{} at {},{}", r[2], r[3], r[0], r[1])));
        canvas
    }

    /// A frame was drawn: `region` of the canvas changed (None: all of it).
    pub fn damage(&mut self, region: Option<(u32, u32, u32, u32)>) {
        let Some(m) = self.rect else { return };
        if let Some(part) = on_monitor(region.map_or(m, |r| [r.0, r.1, r.2, r.3]), m) {
            self.dirty = Some(union(self.dirty, part));
        }
    }

    fn drop_client(&mut self, state: &mut State) {
        if let Some(c) = self.client.take() {
            if c.pressed {
                state.pointer_button(0x110, false);
            }
            self.layout_dirty |= c.size.is_some();
        }
        self.dirty = None;
        self.copying = None;
        self.in_flight = 0;
    }

    /// Accept, hear, and send. `canvas` is the picture of the last frame. Returns true when a touch moved the pointer
    /// (to `state.mouse`).
    pub fn tick(&mut self, state: &mut State, canvas: &wgpu::Texture) -> bool {
        if let Some(l) = &self.listener {
            if let Ok((stream, _)) = l.accept() {
                // the newest one wins
                self.drop_client(state);
                self.client = connect(stream).map_err(|e| eprintln!("phone monitor: {e}")).ok();
                (self.cursor_gen, self.pointer) = (None, None);
            }
        }
        let Some(client) = self.client.as_mut() else { return false };
        let mut sink = [0u8; 64];
        while matches!(client.wake.read(&mut sink), Ok(n) if n > 0) {}
        // canvas pixels per logical pixel
        let k = canvas.width() as f32 / (state.world[2] - state.world[0]).max(1.0);
        let world = [state.world[0], state.world[1]];
        let rect = self.rect;
        let at = |x: f32, y: f32| {
            rect.map(|r| {
                let (x, y) = (x.clamp(0.0, r[2] as f32 - 1.0), y.clamp(0.0, r[3] as f32 - 1.0));
                [world[0] + (r[0] as f32 + x) / k, world[1] + (r[1] as f32 + y) / k]
            })
        };
        let mut moved = false;
        let mut gone = false;
        while let Ok(message) = client.rx.try_recv() {
            let mut go = |state: &mut State, p: [f32; 2]| {
                state.pointer_motion(p[0], p[1]);
                state.flush_relative();
                moved = true;
            };
            match message {
                In::Hello(w, h) if client.size.is_none() => {
                    let width = std::env::var("MEMRIUM_VMON_WIDTH").ok().and_then(|v| v.parse().ok()).unwrap_or(1440);
                    let size = monitor_size(w, h, width);
                    client.size = Some(size);
                    let _ = client.tx.send(Out::Message(b'M', words(&[size.0, size.1])));
                    self.layout_dirty = true;
                }
                In::Hello(..) => {}
                In::Shown => self.in_flight = self.in_flight.saturating_sub(1),
                In::Touch(action, x, y) => {
                    let Some(p) = at(x, y) else { continue };
                    go(state, p);
                    match action {
                        0 if !client.pressed => {
                            client.pressed = true;
                            state.pointer_button(0x110, true);
                        }
                        2 | 3 if client.pressed => {
                            client.pressed = false;
                            state.pointer_button(0x110, false);
                        }
                        _ => {}
                    }
                }
                In::Scroll(x, y, dx, dy) => {
                    let Some(p) = at(x, y) else { continue };
                    go(state, p);
                    state.pointer_axis((dx / k) as f64, (dy / k) as f64);
                }
                In::Right(x, y) => {
                    let Some(p) = at(x, y) else { continue };
                    go(state, p);
                    state.pointer_button(0x111, true);
                    state.pointer_button(0x111, false);
                }
                In::Gone => gone = true,
            }
        }
        if gone {
            self.drop_client(state);
            return moved;
        }
        // the layout asked for is not applied yet
        let Some(m) = self.rect.filter(|m| m[0] + m[2] <= canvas.width() && m[1] + m[3] <= canvas.height()) else { return moved };
        // the pointer is not part of the picture (the monitors draw it on a plane of its own): it is sent beside it
        if self.cursor_gen != Some(state.cursor_gen) {
            self.cursor_gen = Some(state.cursor_gen);
            let img = crate::session::cursor_picture(state, k, 0.0);
            let mut body = words(&[img.size, img.hot.0 as u32, img.hot.1 as u32]);
            for p in img.argb.iter().take((img.size * img.size) as usize) {
                let a = p >> 24;
                let straight = |shift: u32| if a == 0 { 0 } else { (((p >> shift) & 255) * 255 / a).min(255) << shift };
                body.extend_from_slice(&((a << 24) | straight(16) | straight(8) | straight(0)).to_le_bytes());
            }
            let _ = client.tx.send(Out::Message(b'C', body));
        }
        let px = ((state.mouse[0] - world[0]) * k) as i32 - m[0] as i32;
        let py = ((state.mouse[1] - world[1]) * k) as i32 - m[1] as i32;
        let shown = !state.typing_hid_cursor && px >= 0 && py >= 0 && px < m[2] as i32 && py < m[3] as i32;
        let pointer = if shown { (px, py, true) } else { (0, 0, false) };
        if self.pointer != Some(pointer) {
            self.pointer = Some(pointer);
            let _ = client.tx.send(Out::Message(b'P', words(&[pointer.0 as u32, pointer.1 as u32, pointer.2 as u32])));
        }
        self.copy(state, canvas, m);
        moved
    }

    /// Move the changed part of the monitor from the GPU to the writer, without waiting for the GPU.
    fn copy(&mut self, state: &mut State, canvas: &wgpu::Texture, m: [u32; 4]) {
        let device = state.renderer.device().clone();
        if let Some(c) = &self.copying {
            let _ = device.poll(wgpu::PollType::Poll);
            match c.done.load(Ordering::Acquire) {
                0 => return,
                1 => {
                    let mut pixels = Vec::with_capacity((c.rect[2] * c.rect[3] * 4) as usize);
                    {
                        let mapped = c.buffer.slice(..).get_mapped_range();
                        for row in mapped.chunks(c.padded as usize).take(c.rect[3] as usize) {
                            pixels.extend_from_slice(&row[..c.rect[2] as usize * 4]);
                        }
                    }
                    c.buffer.unmap();
                    let bgra = matches!(canvas.format(), wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
                    if let Some(client) = &self.client {
                        if client.tx.send(Out::Picture { rect: c.rect, pixels, bgra }).is_ok() {
                            self.in_flight += 1;
                        }
                    }
                }
                _ => self.dirty = Some(union(self.dirty, c.rect)),
            }
            self.copying = None;
        }
        if self.in_flight >= IN_FLIGHT || self.last.elapsed() < PACE {
            return;
        }
        let Some(rect) = self.dirty.take() else { return };
        let padded = (rect[2] * 4).div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("phone monitor"), size: (padded * rect[3]) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: canvas, mip_level: 0, origin: wgpu::Origin3d { x: m[0] + rect[0], y: m[1] + rect[1], z: 0 }, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(rect[3]) } },
            wgpu::Extent3d { width: rect[2], height: rect[3], depth_or_array_layers: 1 },
        );
        state.renderer.queue().submit([enc.finish()]);
        let done = Arc::new(AtomicU8::new(0));
        let flag = done.clone();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| flag.store(if r.is_ok() { 1 } else { 2 }, Ordering::Release));
        self.last = Instant::now();
        self.copying = Some(Copying { buffer, rect, padded, done });
    }
}

impl State {
    /// Windows whose title bar is on no monitor any more come to the main one.
    pub fn bring_windows_home(&mut self) {
        let home = self.work_area_at([0.0, 0.0]);
        let mons = self.mons.clone();
        let on_some = |x: f32, y: f32| mons.iter().any(|m| x >= m[0] && x < m[0] + m[2] && y >= m[1] && y < m[1] + m[3]);
        let mut n = 0.0;
        for w in self.wins.iter_mut().filter(|w| w.mapped && !w.or) {
            if on_some(w.x.target + 60.0, w.y.target + 12.0) {
                continue;
            }
            n += 32.0;
            let (x, y) = (home[0] + 40.0 + n, home[1] + 20.0 + n);
            w.x.target = x;
            w.y.target = y;
            // a maximised or full-screen window takes its own size again
            let back = w.fs.take().map(|f| f.0).or_else(|| w.restore.take());
            if let Some(r) = back {
                (w.restore, w.tile) = (None, crate::state::Placed::Snapped(0));
                let size = (((r[2] - w.ins[0] - w.ins[2]) as i32).max(1), ((r[3] - w.ins[1] - w.ins[3]) as i32).max(1));
                w.role.configure(Some(size), ((x + w.ins[0]) as i32, (y + w.ins[1]) as i32), Some(false), Some(false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_monitor_follows_the_phones_screen() {
        assert_eq!(monitor_size(1080, 2400, 1440), (1440, 648));
        assert_eq!(monitor_size(2400, 1080, 1440), (1440, 648));
        assert_eq!(monitor_size(800, 480, 1440), (800, 480));
    }

    #[test]
    fn only_what_falls_on_it_is_sent() {
        let m = [1920, 0, 1440, 648];
        assert_eq!(on_monitor([0, 0, 1920, 1080], m), None);
        assert_eq!(on_monitor([1900, 600, 40, 100], m), Some([0, 600, 20, 48]));
        assert_eq!(union(Some([0, 0, 2, 2]), [10, 10, 2, 2]), [0, 0, 12, 12]);
    }

    #[test]
    fn messages_are_read() {
        let mut bytes = Vec::new();
        write_message(&mut bytes, b'H', &words(&[1080, 2400])).unwrap();
        write_message(&mut bytes, b'?', &[1, 2]).unwrap();
        let mut touch = words(&[0]);
        touch.extend(2.0f32.to_le_bytes().into_iter().chain(3.0f32.to_le_bytes()));
        write_message(&mut bytes, b'T', &touch).unwrap();
        let mut from = &bytes[..];
        assert_eq!(read_message(&mut from).unwrap(), Some(In::Hello(1080, 2400)));
        assert_eq!(read_message(&mut from).unwrap(), None);
        assert_eq!(read_message(&mut from).unwrap(), Some(In::Touch(0, 2.0, 3.0)));
        assert!(read_message(&mut from).is_err());
    }
}
