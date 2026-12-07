//! The Android runtime: a program is one [`MobileApp`] and a call to [`run`] from its `android_main`.
//!
//! It is the phone's counterpart of [`crate::app`]: the same [`Ui`], widgets and software canvas, but the window is the
//! activity's `ANativeWindow` and the pointer is a finger. There is no keyboard, clipboard, menus or decorations yet.
//!
//! **Touch.** Widgets react to the press itself (`ui.click`). That is right for a mouse, but under a finger it would fire
//! the button the finger only meant to scroll past. So a touch is held back until it is clear what it is:
//! * it moves more than the touch slop, mostly vertically: a **scroll**. `ui.scroll` follows the finger exactly (`ui.touch`
//!   is set, so scroll areas do not glide after it) and goes on as a fling that slows down after the finger lifts;
//! * it moves sideways, or stays still for [`PRESS_DELAY`]: the **press** is given to the widgets where it began, and the
//!   pointer follows the finger from there (a slider drag);
//! * it lifts before either: a **tap** (a press, one frame, a release).
//!
//! After the finger lifts, the pointer is moved away, so nothing stays "hovered".
//!
//! **Drawing.** A frame is painted whole into a buffer of the window's size and copied into the window
//! (`ANativeWindow_lock`, BGRA to RGBA on the way). Nothing is drawn while nothing moves. Moving finished layers on the
//! graphics card instead of painting them again is the next step (see the Android notes in `docs/`).

use crate::canvas::Canvas;
use crate::soft::{Gfx, SoftDraw};
use crate::style::Style;
use crate::ui::{State, Ui};
use android_activity::input::{InputEvent, KeyAction, Keycode, MotionAction};
use android_activity::{AndroidApp, AndroidAppWaker, InputStatus, MainEvent, PollEvent};
use ndk::hardware_buffer_format::HardwareBufferFormat;
use ndk::native_window::NativeWindow;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub use android_activity;

/// How far (dp) a finger moves before it is a scroll or a drag rather than a tap. Android's own slop is 8 dp.
const SLOP: f32 = 8.0;
/// How long a still finger waits before it becomes a press (the widgets see it, a slider can be dragged).
pub const PRESS_DELAY: Duration = Duration::from_millis(110);
/// How fast a fling slows down (per second, exponential: iOS's normal 0.998 a millisecond), and the speed (dp/s)
/// where it stops. It goes `speed / FLING_DECAY` dp in all.
const FLING_DECAY: f32 = 2.0;
const FLING_STOP: f32 = 12.0;
/// The slowest lift (dp/s) that still flings, and the fastest fling.
const FLING_MIN: f32 = 60.0;
const FLING_MAX: f32 = 9000.0;
/// The speed at the lift is measured over the moves of this last stretch of time (ns); a finger that has not moved
/// for `STILL_NS` before it lifts does not fling.
const VELOCITY_NS: i64 = 80_000_000;
const STILL_NS: i64 = 60_000_000;

/// Wakes the runtime from another thread; the program's `tick` runs before the next frame.
#[derive(Clone)]
pub struct Waker(AndroidAppWaker);

impl Waker {
    pub fn wake(&self) {
        self.0.wake();
    }
}

/// The parts of the window covered by the system's bars and the camera cutout, in logical pixels.
#[derive(Debug, Clone, Copy, Default)]
pub struct Insets {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

/// What a program asks of the runtime after a frame, and what the runtime tells it.
#[derive(Debug, Default)]
pub struct Host {
    /// set by the program: finish the activity
    pub quit: bool,
    /// set by the program: draw another frame even though nothing animates
    pub redraw: bool,
    /// physical pixels per logical pixel (the screen's density / 160)
    pub scale: f32,
    pub insets: Insets,
    /// the system is in dark mode
    pub dark: bool,
    /// the previous frame's cost in milliseconds: [widgets and painting, copying into the window]
    pub frame_ms: [f32; 2],
    /// a finger is on the screen (a tap not yet decided, a press or a scroll)
    pub finger: bool,
    /// the speed of the fling that goes on after a scroll (logical px/s, + = the content moves up), 0 when none
    pub fling: f32,
    /// set by the program: the scroll it took (a sheet pulled by the finger) is done, end the fling now
    pub stop_fling: bool,
}

pub trait MobileApp {
    /// Called once before the first frame, with a waker for other threads.
    fn start(&mut self, _waker: Waker) {}
    /// Called before every frame (read what other threads sent).
    fn tick(&mut self, _host: &mut Host) {}
    /// Draw the whole screen. `size` is in logical pixels; keep what matters inside `host.insets`.
    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host);
    fn style(&self, dark: bool) -> Style {
        Style::new(dark, [0.23, 0.55, 1.0])
    }
    /// The activity came to the front again (started, or back from another app).
    fn resume(&mut self, _host: &mut Host) {}
    /// The back gesture or key. True when it was used; false lets Android close the activity.
    fn back(&mut self, _host: &mut Host) -> bool {
        false
    }
    /// The program paints every pixel itself (a wallpaper picture first): the runtime does not fill the frame with
    /// [`MobileApp::ground`] before it.
    fn covers_screen(&self) -> bool {
        false
    }
    /// The opaque colour under everything the program paints (RGB).
    fn ground(&self, dark: bool) -> [u8; 3] {
        if dark {
            [16, 17, 21]
        } else {
            [236, 237, 241]
        }
    }
}

/// One step of the pointer as the widgets see it. A press and a release each get a frame of their own.
enum Op {
    Move([f32; 2]),
    Down([f32; 2]),
    Up,
    /// the finger is gone: the pointer leaves the screen
    Lift,
}

enum Touch {
    Idle,
    /// down, not yet known to be a tap, a press or a scroll (physical px)
    Pending { id: i32, at: [f32; 2], since: Instant },
    /// given to the widgets
    Pressed { id: i32 },
    /// scrolling: the last y (physical px)
    Scrolling { id: i32, last: f32 },
}

struct Runtime {
    window: Option<NativeWindow>,
    buf: Vec<u8>,
    gfx: Gfx,
    state: State,
    host: Host,
    touch: Touch,
    ops: VecDeque<Op>,
    /// the speed of a fling after the finger lifted (logical px/s)
    fling: f32,
    /// the finger's recent (event time ns, y physical px), for its speed when it lifts
    samples: VecDeque<(i64, f32)>,
    fling_at: Instant,
    animating: bool,
    dirty: bool,
    resumed: bool,
    destroyed: bool,
    /// insets measured by the system (physical px) when it reports them
    content: Option<[i32; 4]>,
    /// the window's buffers are B G R A, the canvas's own order: the frame is painted straight into them
    bgra: bool,
}

extern "C" {
    // (libandroid; the ndk crate's wrapper only takes the formats of its enum, which has no B G R A)
    fn ANativeWindow_setBuffersGeometry(window: *mut std::ffi::c_void, width: i32, height: i32, format: i32) -> i32;
}

/// HAL_PIXEL_FORMAT_BGRA_8888: not in the NDK's list, but gralloc takes it on the phones tried (MediaTek, Mali)
const FORMAT_BGRA: i32 = 5;

/// Paint the program's frame into `target` (premultiplied B G R A, `w` × `h`). True when a text field was drawn.
#[allow(clippy::too_many_arguments)]
fn paint<A: MobileApp>(app: &mut A, state: &mut State, gfx: &mut Gfx, host: &mut Host, target: &mut [u8], w: usize, h: usize, scale: f32) -> bool {
    if !app.covers_screen() {
        let g = app.ground(host.dark);
        let px = u32::from_le_bytes([g[2], g[1], g[0], 255]).to_le_bytes();
        for c in target.chunks_exact_mut(4) {
            c.copy_from_slice(&px);
        }
    }
    let dt = state.begin_frame();
    let style = app.style(host.dark);
    let mut canvas = Canvas::new(target, w, h);
    let mut painter = SoftDraw::new(&mut canvas, gfx).scaled(scale);
    let mut ui = Ui::new(&mut painter, state, style, dt);
    app.draw(&mut ui, [w as f32 / scale, h as f32 / scale], host);
    ui.edit_seen
}

impl Runtime {
    fn scale(&self) -> f32 {
        self.host.scale.max(0.5)
    }

    fn update_config(&mut self, android: &AndroidApp) {
        let config = android.config();
        let density = config.density().unwrap_or(160).max(80) as f32;
        self.host.scale = density / 160.0;
        self.host.dark = matches!(config.ui_mode_night(), ndk::configuration::UiModeNight::Yes);
        let r = android.content_rect();
        self.content = Some([r.left, r.top, r.right, r.bottom]);
        self.dirty = true;
    }

    /// The bars' insets: what the system reports, or this phone's own numbers when the content rectangle is the whole
    /// window (the window is laid out under the bars).
    fn update_insets(&mut self) {
        let s = self.scale();
        let Some(win) = &self.window else { return };
        let (w, h) = (win.width(), win.height());
        let [l, t, r, b] = self.content.unwrap_or([0, 0, w, h]);
        let mut insets = Insets { left: l.max(0) as f32 / s, top: t.max(0) as f32 / s, right: (w - r).max(0) as f32 / s, bottom: (h - b).max(0) as f32 / s };
        // laid out under the bars: a status bar about 32 dp high and a gesture bar of 16 dp
        if insets.top < 1.0 {
            insets.top = 32.0;
        }
        if insets.bottom < 1.0 {
            insets.bottom = 16.0;
        }
        self.host.insets = insets;
    }

    fn logical(&self, p: [f32; 2]) -> [f32; 2] {
        let s = self.scale();
        [p[0] / s, p[1] / s]
    }

    /// The finger's speed when it lifts (logical px/s, + = the content moves up): the slope of a straight line fitted
    /// through the moves of the last `VELOCITY_NS` (as Android's VelocityTracker), 0 when it had stopped.
    fn lift_speed(&self, t_up: i64) -> f32 {
        let Some(&(t_last, _)) = self.samples.back() else { return 0.0 };
        if t_up - t_last > STILL_NS {
            return 0.0;
        }
        let recent: Vec<(f64, f64)> = self.samples.iter().filter(|(t, _)| t_last - t <= VELOCITY_NS).map(|&(t, y)| ((t - t_last) as f64 * 1e-9, y as f64)).collect();
        if recent.len() < 2 || recent[recent.len() - 1].0 - recent[0].0 < 0.004 {
            return 0.0;
        }
        let n = recent.len() as f64;
        let (mt, my) = (recent.iter().map(|r| r.0).sum::<f64>() / n, recent.iter().map(|r| r.1).sum::<f64>() / n);
        let (mut num, mut den) = (0.0, 0.0);
        for (t, y) in &recent {
            num += (t - mt) * (y - my);
            den += (t - mt) * (t - mt);
        }
        if den <= 0.0 {
            return 0.0;
        }
        // physical px/s of the finger, down positive; the content goes the other way
        (-(num / den) as f32 / self.scale()).clamp(-FLING_MAX, FLING_MAX)
    }

    fn sample(&mut self, t: i64, y: f32) {
        self.samples.push_back((t, y));
        while self.samples.front().is_some_and(|&(t0, _)| t - t0 > 2 * VELOCITY_NS) {
            self.samples.pop_front();
        }
    }

    /// One step of the first finger: `p` in physical px, `t` the event's time (ns, the system's clock of the events).
    fn motion(&mut self, action: MotionAction, id: i32, p: [f32; 2], t: i64) {
        let s = self.scale();
        let now = Instant::now();
        match action {
            MotionAction::Down => {
                // a finger on a fling stops it, and is not a tap on whatever was under it
                let was_flinging = self.fling.abs() > FLING_STOP * 4.0;
                self.fling = 0.0;
                self.state.touch = false;
                self.samples.clear();
                self.sample(t, p[1]);
                self.touch = if was_flinging {
                    self.state.touch = true;
                    Touch::Scrolling { id, last: p[1] }
                } else {
                    Touch::Pending { id, at: p, since: now }
                };
                self.ops.push_back(Op::Move(self.logical(p)));
            }
            MotionAction::Move => {
                self.sample(t, p[1]);
                match self.touch {
                    Touch::Pending { id: tid, at, .. } if tid == id => {
                        let (dx, dy) = ((p[0] - at[0]) / s, (p[1] - at[1]) / s);
                        if dx.hypot(dy) > SLOP {
                            if dy.abs() > dx.abs() {
                                // the content follows from here, with what the finger went past the slop (no jump)
                                self.state.touch = true;
                                self.state.pointer_scroll(-(dy - SLOP * dy.signum()));
                                self.touch = Touch::Scrolling { id, last: p[1] };
                            } else {
                                self.ops.push_back(Op::Down(self.logical(at)));
                                self.ops.push_back(Op::Move(self.logical(p)));
                                self.touch = Touch::Pressed { id };
                            }
                        }
                    }
                    Touch::Pressed { id: tid } if tid == id => self.ops.push_back(Op::Move(self.logical(p))),
                    Touch::Scrolling { id: tid, last } if tid == id => {
                        self.state.touch = true;
                        self.state.pointer_scroll(-(p[1] - last) / s);
                        self.touch = Touch::Scrolling { id, last: p[1] };
                    }
                    _ => {}
                }
            }
            MotionAction::Up | MotionAction::Cancel => {
                if action == MotionAction::Up {
                    self.sample(t, p[1]);
                }
                match std::mem::replace(&mut self.touch, Touch::Idle) {
                    Touch::Pending { at, .. } if action == MotionAction::Up => {
                        self.ops.push_back(Op::Down(self.logical(at)));
                        self.ops.push_back(Op::Up);
                    }
                    Touch::Pending { .. } => {}
                    Touch::Pressed { .. } => self.ops.push_back(Op::Up),
                    Touch::Scrolling { last, .. } => {
                        // the last move before the lift is still followed
                        self.state.pointer_scroll(-(p[1] - last) / s);
                        let speed = if action == MotionAction::Up { self.lift_speed(t) } else { 0.0 };
                        if speed.abs() > FLING_MIN {
                            self.fling = speed;
                            self.fling_at = now;
                        } else {
                            self.state.touch = false;
                        }
                    }
                    Touch::Idle => {}
                }
                self.ops.push_back(Op::Lift);
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// A finger held still long enough becomes a press.
    fn press_if_held(&mut self) {
        if let Touch::Pending { id, at, since } = self.touch {
            if since.elapsed() >= PRESS_DELAY {
                self.ops.push_back(Op::Down(self.logical(at)));
                self.touch = Touch::Pressed { id };
                self.dirty = true;
            }
        }
    }

    /// Hand the widgets the pointer's next steps, stopping after a press or a release so that each gets a frame.
    fn feed(&mut self) {
        while let Some(op) = self.ops.pop_front() {
            match op {
                Op::Move(p) => self.state.pointer_move(p),
                Op::Lift => self.state.pointer_move([-1000.0; 2]),
                Op::Down(p) => {
                    self.state.pointer_down(p);
                    return;
                }
                Op::Up => {
                    self.state.pointer_up();
                    return;
                }
            }
        }
    }

    fn step_fling(&mut self) {
        if self.fling == 0.0 {
            return;
        }
        let now = Instant::now();
        let dt = now.duration_since(self.fling_at).as_secs_f32().min(0.05);
        self.fling_at = now;
        self.state.pointer_scroll(self.fling * dt);
        self.fling *= (-FLING_DECAY * dt).exp();
        if self.fling.abs() < FLING_STOP {
            self.fling = 0.0;
            self.state.touch = false;
        }
    }

    fn wants_frame(&self) -> bool {
        self.window.is_some() && (self.dirty || self.animating || self.host.redraw || !self.ops.is_empty() || self.fling != 0.0)
    }

    /// How long to sleep in `poll_events`: not at all while something moves, until a held finger becomes a press, or
    /// until something happens.
    fn timeout(&self) -> Option<Duration> {
        if self.wants_frame() {
            return Some(Duration::ZERO);
        }
        match self.touch {
            Touch::Pending { since, .. } => Some(PRESS_DELAY.saturating_sub(since.elapsed())),
            _ => None,
        }
    }

    fn frame<A: MobileApp>(&mut self, app: &mut A) {
        let Some(win) = self.window.clone() else { return };
        let (w, h) = (win.width().max(0) as usize, win.height().max(0) as usize);
        if w == 0 || h == 0 {
            return;
        }
        self.dirty = false;
        self.host.redraw = false;
        self.update_insets();
        self.step_fling();
        self.feed();
        self.host.finger = !matches!(self.touch, Touch::Idle);
        self.host.fling = self.fling;
        app.tick(&mut self.host);

        let t0 = Instant::now();
        let scale = self.scale();
        let mut t1 = None;
        let mut seen = None;
        // B G R A buffers of the window's width: painted in place, nothing to copy
        if self.bgra {
            match win.lock(None) {
                Ok(mut lock) if lock.width() == w && lock.height() == h => {
                    let stride = lock.stride();
                    // SAFETY: the locked buffer holds `h` rows of `stride` 32-bit pixels until the lock is dropped
                    let bits = unsafe { std::slice::from_raw_parts_mut(lock.bits() as *mut u8, stride * h * 4) };
                    if stride == w {
                        seen = Some(paint(app, &mut self.state, &mut self.gfx, &mut self.host, bits, w, h, scale));
                        t1 = Some(Instant::now());
                    } else {
                        self.buf.resize(w * h * 4, 0);
                        seen = Some(paint(app, &mut self.state, &mut self.gfx, &mut self.host, &mut self.buf, w, h, scale));
                        t1 = Some(Instant::now());
                        for y in 0..h {
                            bits[y * stride * 4..][..w * 4].copy_from_slice(&self.buf[y * w * 4..][..w * 4]);
                        }
                    }
                }
                Ok(_) => self.dirty = true,
                Err(e) => {
                    log::warn!("chebrium: lock: {e:?}");
                    self.dirty = true;
                }
            }
        } else {
            self.buf.resize(w * h * 4, 0);
            seen = Some(paint(app, &mut self.state, &mut self.gfx, &mut self.host, &mut self.buf, w, h, scale));
        }
        let Some(seen) = seen else { return };
        self.state.end_frame(seen);
        if std::mem::take(&mut self.host.stop_fling) {
            self.fling = 0.0;
            self.state.touch = false;
            self.state.scroll = 0.0;
        }
        self.animating = self.state.animating();
        let t1 = t1.unwrap_or_else(Instant::now);
        if !self.bgra {
            if let Err(e) = present(&win, &self.buf, w, h) {
                log::warn!("chebrium: frame not shown: {e}");
                self.dirty = true;
            }
        }
        let t2 = Instant::now();
        self.host.frame_ms = [(t1 - t0).as_secs_f32() * 1000.0, (t2 - t1).as_secs_f32() * 1000.0];
    }
}

/// Copy a premultiplied BGRA frame into the window (RGBA).
fn present(win: &NativeWindow, buf: &[u8], w: usize, h: usize) -> Result<(), String> {
    let mut lock = win.lock(None).map_err(|e| format!("lock: {e:?}"))?;
    let (lw, lh, stride) = (lock.width(), lock.height(), lock.stride());
    if lw != w || lh != h {
        return Err(format!("the window is {lw}x{lh}, the frame {w}x{h}"));
    }
    let dst = lock.bits() as *mut u32;
    for y in 0..h {
        let src = &buf[y * w * 4..(y + 1) * w * 4];
        // SAFETY: the locked buffer holds `lh` rows of `stride` 32-bit pixels, and `w <= stride`
        let row = unsafe { std::slice::from_raw_parts_mut(dst.add(y * stride), w) };
        for (d, s) in row.iter_mut().zip(src.chunks_exact(4)) {
            let v = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
            // B G R A -> R G B A: swap the first and third bytes
            *d = (v & 0xff00_ff00) | (v >> 16 & 0xff) | (v & 0xff) << 16;
        }
    }
    Ok(())
}

/// Close the activity (`Activity.finish()` through JNI; android-activity has no call for it).
fn finish(android: &AndroidApp) {
    // SAFETY: the pointers are the process's Java VM and the activity's global reference, both alive while it runs
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(android.vm_as_ptr() as *mut jni::sys::JavaVM) }) else { return };
    let Ok(mut env) = vm.attach_current_thread() else { return };
    let activity = unsafe { jni::objects::JObject::from_raw(android.activity_as_ptr() as jni::sys::jobject) };
    if env.call_method(&activity, "finish", "()V", &[]).is_err() {
        let _ = env.exception_clear();
    }
    // the reference belongs to android-activity: not deleted here
    std::mem::forget(activity);
}

/// Run `app` in this activity until it is destroyed. Call it from `android_main`.
pub fn run<A: MobileApp>(android: AndroidApp, mut app: A) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("chebrium"));
    crate::canvas::set_corner_smoothing(0.6);
    app.start(Waker(android.create_waker()));
    let mut rt = Runtime {
        window: None,
        buf: Vec::new(),
        gfx: Gfx::new(),
        state: State::default(),
        host: Host { scale: 1.0, ..Default::default() },
        touch: Touch::Idle,
        ops: VecDeque::new(),
        fling: 0.0,
        samples: VecDeque::new(),
        fling_at: Instant::now(),
        animating: false,
        dirty: true,
        resumed: false,
        destroyed: false,
        content: None,
        bgra: false,
    };
    rt.update_config(&android);
    let mut perf_at = Instant::now();
    let mut frames = 0u32;
    while !rt.destroyed {
        let timeout = rt.timeout();
        android.poll_events(timeout, |event| {
            // a wake from another thread: the program has news for `tick`, which runs with the next frame
            if let PollEvent::Wake = event {
                rt.dirty = true;
            }
            if let PollEvent::Main(main) = event {
                match main {
                    MainEvent::InitWindow { .. } => {
                        rt.window = android.native_window();
                        if let Some(win) = &rt.window {
                            // SAFETY: the window is alive (held by `rt.window`)
                            rt.bgra = unsafe { ANativeWindow_setBuffersGeometry(win.ptr().as_ptr() as *mut _, 0, 0, FORMAT_BGRA) } == 0;
                            log::info!("chebrium: window buffers {}", if rt.bgra { "B G R A, painted in place" } else { "R G B A, copied" });
                            if !rt.bgra {
                                if let Err(e) = win.set_buffers_geometry(0, 0, Some(HardwareBufferFormat::R8G8B8A8_UNORM)) {
                                    log::warn!("chebrium: buffer format: {e:?}");
                                }
                            }
                            // the fastest the panel goes (a hint: the system still picks the rate it shows)
                            if let Err(e) = win.set_frame_rate(120.0, ndk::native_window::FrameRateCompatibility::Default) {
                                log::warn!("chebrium: frame rate: {e:?}");
                            }
                        }
                        rt.dirty = true;
                    }
                    MainEvent::TerminateWindow { .. } => rt.window = None,
                    MainEvent::WindowResized { .. } | MainEvent::RedrawNeeded { .. } => rt.dirty = true,
                    MainEvent::ContentRectChanged { .. } | MainEvent::ConfigChanged { .. } => rt.update_config(&android),
                    MainEvent::Resume { .. } => {
                        rt.resumed = true;
                        rt.dirty = true;
                        app.resume(&mut rt.host);
                    }
                    MainEvent::Pause => rt.resumed = false,
                    MainEvent::Destroy => rt.destroyed = true,
                    _ => {}
                }
            }
        });
        rt.press_if_held();
        if let Ok(mut events) = android.input_events_iter() {
            loop {
                let more = events.next(|event| match event {
                    InputEvent::MotionEvent(m) => {
                        let i = m.pointer_index();
                        let p = m.pointer_at_index(i);
                        // only the first finger counts for now
                        let first = m.pointer_at_index(0).pointer_id();
                        if p.pointer_id() == first {
                            rt.motion(m.action(), p.pointer_id(), [p.x(), p.y()], m.event_time());
                        }
                        InputStatus::Handled
                    }
                    InputEvent::KeyEvent(k) if k.key_code() == Keycode::Back => {
                        if k.action() == KeyAction::Up && !app.back(&mut rt.host) {
                            rt.host.quit = true;
                        }
                        rt.dirty = true;
                        InputStatus::Handled
                    }
                    _ => InputStatus::Unhandled,
                });
                if !more {
                    break;
                }
            }
        }
        if rt.wants_frame() {
            rt.frame(&mut app);
            frames += 1;
            if perf_at.elapsed() > Duration::from_secs(2) {
                log::info!("chebrium: {frames} frames in 2 s, last: paint {:.1} ms, copy {:.1} ms", rt.host.frame_ms[0], rt.host.frame_ms[1]);
                perf_at = Instant::now();
                frames = 0;
            }
        }
        if rt.host.quit {
            rt.host.quit = false;
            finish(&android);
        }
    }
}
