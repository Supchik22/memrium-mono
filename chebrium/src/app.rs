//! The window runtime: a Wayland client that paints with the software canvas.
//!
//! A program implements [`App`] and calls [`run`]. The runtime owns everything else: the window, the shared-memory
//! buffers, HiDPI scale, pointer and keyboard (with repeat), and the redraw policy. It draws a frame only after
//! input and while [`ui::State::animating`](crate::ui::State::animating) says something moves, then goes back to
//! sleep, so an idle program costs no CPU.
//!
//! ```ignore
//! struct Hello;
//! impl chebrium::app::App for Hello {
//!     fn draw(&mut self, ui: &mut Ui, size: [f32; 2], host: &mut Host) {
//!         if ui.button([20.0, 20.0, 120.0, 32.0], "Quit", true) { host.quit = true; }
//!     }
//! }
//! chebrium::app::run(Config::new("Hello", "hello"), Hello);
//! ```

use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use crate::input::{Key, KeyMods};
use crate::record::{Cmd, Frame, GlassRect, Recorder};
use crate::soft::Gfx;
use crate::style::Style;
use crate::theme::Appearance;
use crate::dmabuf::{Foreign, ForeignLayer, News, Surfaces};
use crate::shadow::WindowShadow;
mod dialog;
mod pip;
pub use pip::{controls as pip_controls, PipAction, PipSpec};
pub use dialog::{alert, DialogSpec};
use dialog::Dialog;
use wayland_protocols_plasma::shadow::client::{org_kde_kwin_shadow::OrgKdeKwinShadow, org_kde_kwin_shadow_manager::OrgKdeKwinShadowManager};
use crate::ui::{State, Ui};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    data_device_manager::{
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer},
        data_source::{CopyPasteSource, DataSourceHandler},
        DataDeviceManagerState, WritePipe,
    },
    delegate_compositor, delegate_data_device, delegate_dmabuf, delegate_keyboard, delegate_output, delegate_pointer, delegate_registry, delegate_seat, delegate_shm, delegate_xdg_shell, delegate_xdg_window,
    dmabuf::{DmabufFeedback, DmabufHandler, DmabufState},
    output::{OutputHandler, OutputState},
    reexports::calloop::{EventLoop, LoopHandle},
    reexports::calloop_wayland_source::WaylandSource,
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::KeyboardHandler,
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer as OverLayer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        xdg::{
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
            XdgShell,
        },
        WaylandSurface,
    },
    shm::{
        slot::{Buffer, SlotPool},
        Shm, ShmHandler,
    },
};
use smithay_client_toolkit::reexports::csd_frame::WindowState;
use smithay_client_toolkit::reexports::protocols::wp::linux_dmabuf::zv1::client::{zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1, zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1};
use smithay_client_toolkit::reexports::protocols::xdg::shell::client::xdg_toplevel::ResizeEdge;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::time::Duration;
use wayland_client::{
    globals::registry_queue_init,
    protocol::{
        wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource, wl_keyboard, wl_output, wl_pointer, wl_region::WlRegion, wl_seat, wl_shm, wl_subcompositor::WlSubcompositor,
        wl_subsurface::WlSubsurface, wl_surface,
    },
    Connection, QueueHandle,
};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const COPY_MIMES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

/// What a program that handles the keyboard itself (a terminal) gets: the key as the keyboard layout produced it.
pub use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym, Modifiers};

/// A pointer event as it came: all buttons, motion, the wheel in both directions.
#[derive(Clone, Copy, Debug)]
pub enum PointerKind {
    Enter,
    Leave,
    Motion,
    Press { button: u32, serial: u32 },
    Release { button: u32 },
    /// scrolling: smooth amounts and whole wheel notches, vertical and horizontal
    Axis { dx: f32, dy: f32, discrete_x: i32, discrete_y: i32 },
}

#[derive(Clone, Copy, Debug)]
pub struct PointerEvt {
    /// position in logical pixels
    pub pos: [f32; 2],
    pub kind: PointerKind,
}

/// A message box from other threads to the program that wakes it when something arrives: a terminal's reader thread, a
/// decoder. The program calls `connect` with the waker it gets in `App::start`, then reads with `drain`.
pub struct Inbox<T> {
    rx: std::sync::mpsc::Receiver<T>,
    link: std::sync::Arc<std::sync::Mutex<Option<Waker>>>,
}

pub struct Outbox<T> {
    tx: std::sync::mpsc::Sender<T>,
    link: std::sync::Arc<std::sync::Mutex<Option<Waker>>>,
}

impl<T> Clone for Outbox<T> {
    fn clone(&self) -> Self {
        Outbox { tx: self.tx.clone(), link: self.link.clone() }
    }
}

pub fn channel<T>() -> (Outbox<T>, Inbox<T>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let link = std::sync::Arc::new(std::sync::Mutex::new(None));
    (Outbox { tx, link: link.clone() }, Inbox { rx, link })
}

impl<T> Outbox<T> {
    /// Send, and wake the program (once it has connected).
    pub fn send(&self, msg: T) {
        let _ = self.tx.send(msg);
        if let Ok(g) = self.link.lock() {
            if let Some(w) = g.as_ref() {
                w.wake();
            }
        }
    }
}

impl<T> Inbox<T> {
    pub fn connect(&self, waker: Waker) {
        if let Ok(mut g) = self.link.lock() {
            *g = Some(waker);
        }
    }

    /// Everything that has arrived.
    pub fn drain(&self) -> Vec<T> {
        self.rx.try_iter().collect()
    }
}

/// Who draws the header (and border) of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Decorations {
    /// the shell draws it, in the theme's style (the default: nothing to do)
    #[default]
    Server,
    /// the program draws its own (see `chrome`); the shell still rounds the corners and casts the shadow
    Client,
    /// no header at all: the program is its content (a viewer, a player, a splash screen)
    None,
}

pub struct Config {
    pub title: String,
    /// the desktop file / icon name of the program
    pub app_id: String,
    pub size: (u32, u32),
    pub min_size: (u32, u32),
    pub decorations: Decorations,
    /// the user may resize the window, maximise it or take it fullscreen (a calculator may not)
    pub resizable: bool,
}

impl Config {
    pub fn new(title: &str, app_id: &str) -> Config {
        Config { title: title.into(), app_id: app_id.into(), size: (480, 360), min_size: (200, 160), decorations: Decorations::Server, resizable: true }
    }

    pub fn decorations(mut self, d: Decorations) -> Config {
        self.decorations = d;
        self
    }

    pub fn size(mut self, w: u32, h: u32) -> Config {
        self.size = (w, h);
        self
    }

    /// A window of one size, that cannot be resized, maximised or made fullscreen (the program changes its size itself).
    pub fn resizable(mut self, on: bool) -> Config {
        self.resizable = on;
        self
    }

    pub fn min_size(mut self, w: u32, h: u32) -> Config {
        self.min_size = (w, h);
        self
    }
}

/// Something dragged out of the window (see `Host::start_drag`).
pub struct DragOut {
    /// What is offered, best first: a type (`image/png`, `text/uri-list` ...) and what makes its bytes. That runs on a
    /// thread of its own when the program it is dropped on asks for it, so it may wait for work still being done.
    pub offers: Vec<(String, std::sync::Arc<dyn Fn() -> Vec<u8> + Send + Sync>)>,
    /// the picture that follows the pointer
    pub icon: Option<DragIcon>,
}

/// The picture under the pointer while something is dragged.
pub struct DragIcon {
    /// straight RGBA, `w * h * 4` bytes, in physical pixels (`scale` of them per logical pixel)
    pub rgba: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub scale: i32,
    /// the point of the picture that is under the pointer (logical px from its top-left corner)
    pub hot: [i32; 2],
}

/// What the program can ask of the runtime.
#[derive(Default)]
pub struct Host {
    /// close the window
    pub quit: bool,
    /// change the window title
    pub title: Option<String>,
    /// draw one more frame even though nothing is animating
    pub redraw: bool,
    /// the window is not being shown (minimized, or wholly behind others): `tick` still runs when another thread wakes
    /// the program, nothing is drawn
    pub covered: bool,
    /// go fullscreen (`Some(true)`) or leave it (`Some(false)`)
    pub fullscreen: Option<bool>,
    /// physical pixels per logical pixel (the runtime sets it before every frame): a program that renders its own
    /// pictures wants to know how big they have to be
    pub scale: f32,
    /// the look of the desktop (kept up to date: a program follows a theme switch while it is open)
    pub appearance: Appearance,
    /// the window is maximised right now (set by the runtime)
    pub maximized: bool,
    /// ask the shell to start moving the window (call it on the press that begins a drag of the header)
    pub drag: bool,
    /// ask the shell to start resizing the window from an edge or corner
    pub resize: Option<Edge>,
    pub minimize: bool,
    /// make the window this size (logical px), and stop it being made smaller than the other size: a program whose
    /// content changes shape (a calculator with more keys) asks for the room it needs
    pub set_size: Option<(u32, u32)>,
    /// the window cannot be resized by the user (set by the runtime from the config)
    pub fixed: bool,
    pub set_min_size: Option<(u32, u32)>,
    /// maximise, or bring the window back when it is maximised
    pub toggle_maximize: bool,
    /// the desktop's menu bar shows this program's `App::menus` (set by the runtime): the program can leave its own
    /// mode pickers and option buttons out of the window
    pub menu_bar: bool,
    /// the program's menus drawn in its header when the desktop has no bar for them (see `chrome::header_menus`)
    pub strip: crate::chrome::MenuStrip,
    /// the window has the keyboard focus (set by the runtime)
    pub activated: bool,
    /// put this text on the clipboard
    pub copy: Option<String>,
    /// put this picture (PNG bytes) on the clipboard
    pub copy_image: Option<Vec<u8>>,
    /// ask for the clipboard's text: it arrives in `App::clipboard`
    pub paste: bool,
    /// Start dragging something out of the window, to another program (set it while the button of a press is still
    /// down). From then on the desktop runs the drag: the window gets no pointer events until it ends.
    pub start_drag: Option<DragOut>,
    /// a drag begun with `start_drag` is still going (set by the runtime; it goes false at the drop or a cancel)
    pub dragging: bool,
    /// Something dragged from elsewhere (files, text) is over the window here (logical px; set by the runtime, None when
    /// nothing is). While `App::dropped` runs it is where the drop happened, so a program can drop onto what is under it.
    pub drag_over: Option<[f32; 2]>,
    /// the pointer shape to show (`None`: whatever the widgets under the pointer asked for)
    pub cursor: Option<crate::ui::Cursor>,
    /// A picture to show on the graphics card, under everything the program draws (set it every frame, only when
    /// `gpu_layer` is true; the window's own background is then left see-through for it). A program that zooms and pans
    /// a big picture uses it instead of `Ui::picture`, which paints every pixel on the processor.
    pub layer: Option<crate::picture::PictureLayer>,
    /// A live frame (camera, video) to show on the card the same way; set it every frame, only when `gpu_layer` is true.
    /// Without a card, draw `frame.to_pic()` yourself. If both this and `layer` are set, this one is shown.
    pub live: Option<crate::live::LiveLayer>,
    /// The program's own drawing on the card (see `scene`); set it every frame, only when `gpu_layer` is true. It wins
    /// over `layer`; `live` wins over it.
    #[cfg(feature = "gpu")]
    pub scene: Option<crate::scene::SceneLayer>,
    /// the runtime can show a `layer` (set by the runtime; false when there is no graphics card to do it, so the program
    /// draws the picture itself)
    pub gpu_layer: bool,
    /// A picture another process drew, to be shown under the window without a copy (see [`crate::dmabuf`]; set it every
    /// frame, only when `dmabuf` is true). The window's background is then the program's to paint, around it.
    pub foreign: Option<Foreign>,
    /// the runtime can show a `foreign` picture (set by the runtime, once the compositor said what it takes)
    pub dmabuf: bool,
    /// the (DRM fourcc, modifier) pairs the compositor takes (set with `dmabuf`)
    pub dmabuf_formats: std::sync::Arc<Vec<(u32, u64)>>,
}

/// An edge or corner of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Edge {
    fn raw(self) -> ResizeEdge {
        match self {
            Edge::Top => ResizeEdge::Top,
            Edge::Bottom => ResizeEdge::Bottom,
            Edge::Left => ResizeEdge::Left,
            Edge::Right => ResizeEdge::Right,
            Edge::TopLeft => ResizeEdge::TopLeft,
            Edge::TopRight => ResizeEdge::TopRight,
            Edge::BottomLeft => ResizeEdge::BottomLeft,
            Edge::BottomRight => ResizeEdge::BottomRight,
        }
    }
}

/// What the card shows under the window: a picture, or a live frame.
enum Layer {
    Still(crate::picture::PictureLayer),
    Live(crate::live::LiveLayer),
    #[cfg(feature = "gpu")]
    Scene(crate::scene::SceneLayer),
}

/// Wakes the program from another thread: a decoder that finished a picture, a player with a new video frame. The
/// runtime then draws a frame. Cheap to clone and to call.
#[derive(Clone)]
pub struct Waker(smithay_client_toolkit::reexports::calloop::ping::Ping);

impl Waker {
    pub fn wake(&self) {
        self.0.ping();
    }

    /// A waker that wakes nothing, for a program without a window that runs the same capture code (the gesture service).
    pub fn detached() -> Waker {
        let (ping, _source) = smithay_client_toolkit::reexports::calloop::ping::make_ping().expect("wake-up channel");
        Waker(ping)
    }
}

pub trait App {
    /// The other windows the program wants open now (settings, a warning...), asked after every frame: one that is no
    /// longer listed closes. See [`alert`].
    fn dialogs(&mut self) -> Vec<DialogSpec> {
        Vec::new()
    }

    /// Paint the dialog with this number. `host.drag` moves it and `host.quit` shuts it (it alone, not the program).
    fn draw_dialog(&mut self, _id: u32, _ui: &mut Ui, _size: [f32; 2], _host: &mut Host) {}

    /// The user shut a dialog: stop asking for it.
    fn dialog_closed(&mut self, _id: u32) {}
    /// The picture-in-picture the program wants open now (see [`PipSpec`]), asked like `dialogs`.
    fn pip(&mut self) -> Option<PipSpec> {
        None
    }
    fn draw_pip(&mut self, _ui: &mut Ui, _size: [f32; 2], _host: &mut Host) {}
    /// The user shut it: the program stops wanting it.
    fn pip_closed(&mut self) {}

    /// Called once when the window is set up: keep the waker if other threads will need it.
    fn start(&mut self, _waker: Waker) {}

    /// A key press, raw: the keysym, the text it produced and the modifiers. Return true when the program used it, and
    /// the widgets will not see it. A terminal, a text editor and games want this; most programs use `key`.
    fn raw_key(&mut self, _event: &KeyEvent, _mods: &Modifiers, _serial: u32, _host: &mut Host) -> bool {
        false
    }

    /// A key let go, for a program that passes the keyboard on (a browser, a game).
    fn raw_key_release(&mut self, _event: &KeyEvent, _mods: &Modifiers) {}

    /// A pointer event, raw (all buttons, motion, both wheels). Return true when the program used it.
    fn raw_pointer(&mut self, _event: &PointerEvt, _mods: &Modifiers, _host: &mut Host) -> bool {
        false
    }

    /// The text of the clipboard, after `Host::paste`.
    fn clipboard(&mut self, _text: String, _host: &mut Host) {}

    /// Files or text dropped on the window (from a drag of the Files app, or of selected text).
    fn dropped(&mut self, _files: Vec<std::path::PathBuf>, _text: String, _host: &mut Host) {}

    /// The menus for the desktop's menu bar (View, Edit, ...). Called before every frame and sent only when they changed,
    /// so it is the place to say what is checked or disabled right now. Empty: the program has no menus there.
    fn menus(&self) -> Vec<crate::appmenu::Menu> {
        Vec::new()
    }

    /// An entry of `menus` was chosen in the menu bar.
    fn menu_action(&mut self, _id: u32, _host: &mut Host) {}

    /// The compositor is done with a buffer given as `Host::foreign` (by `DmaBuf::id`): it may be drawn into again.
    fn foreign_released(&mut self, _id: u64) {}

    /// A buffer given as `Host::foreign` cannot be shown here: the program draws the picture another way.
    fn foreign_failed(&mut self, _id: u64) {}

    /// Called before every frame: the place to read what other threads sent.
    fn tick(&mut self, _host: &mut Host) {}

    /// Build this frame's widgets. `size` is the window in logical pixels.
    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host);

    /// A key press the widgets did not use (a text field being edited takes the typing first).
    fn key(&mut self, _key: Key, _mods: KeyMods, _host: &mut Host) {}

    /// The colours of the widgets. By default they follow the desktop's look.
    fn style(&self, look: &Appearance) -> Style {
        look.style()
    }

    /// The window background (straight RGB) and its opacity. By default the glass of the desktop's theme: translucent, so
    /// the shell frosts what is behind the window.
    fn background(&self, look: &Appearance) -> ([f32; 3], f32) {
        look.background()
    }
}

/// `CHEBRIUM_PERF=1`: once a second, where the frames of this program went (milliseconds a frame, on average).
#[derive(Default)]
struct Perf {
    on: bool,
    since: Option<std::time::Instant>,
    frames: u32,
    skipped: u32,
    build: f64,
    update: f64,
    copy: f64,
    pixels: u64,
}

impl Perf {
    fn report(&mut self) {
        let since = *self.since.get_or_insert_with(std::time::Instant::now);
        if since.elapsed() < Duration::from_secs(1) || self.frames + self.skipped == 0 {
            return;
        }
        let n = self.frames.max(1) as f64;
        eprintln!(
            "chebrium: {} frames, {} unchanged | per frame: build {:.2} ms, paint {:.2} ms, copy {:.2} ms | {:.0}k px painted",
            self.frames,
            self.skipped,
            self.build / (n + self.skipped as f64),
            self.update / (n + self.skipped as f64),
            self.copy / n,
            self.pixels as f64 / n / 1000.0
        );
        *self = Perf { on: true, since: Some(std::time::Instant::now()), ..Default::default() };
    }
}

struct Runtime<A: App> {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    window: Window,
    qh: QueueHandle<Runtime<A>>,
    loop_handle: LoopHandle<'static, Runtime<A>>,
    width: u32,
    height: u32,
    scale: i32,
    /// the exact scale the desktop asked for (`wp_fractional_scale`), when it speaks it and there is a viewport to use it with
    frac: Option<f32>,
    viewport: Option<WpViewport>,
    /// kept alive: the desktop sends the scale through it
    _fractional: Option<WpFractionalScaleV1>,
    configured: bool,
    dirty: bool,
    frame_pending: bool,
    /// when the frame the compositor has not asked for yet was sent
    frame_sent: std::time::Instant,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    /// `wp_cursor_shape_v1`: the compositor draws the cursor, the program only names it
    shape_manager: Option<smithay_client_toolkit::seat::pointer::cursor_shape::CursorShapeManager>,
    shape_device: Option<smithay_client_toolkit::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::WpCursorShapeDeviceV1>,
    enter_serial: u32,
    shown_cursor: Option<crate::ui::Cursor>,
    mods: Modifiers,
    state: State,
    gfx: Gfx,
    /// the pixels and commands of the last frame: a frame that changed nothing is not sent, and a small change
    /// repaints only its own rectangle
    frame: Frame,
    host: Host,
    app: A,
    seat: Option<wl_seat::WlSeat>,
    /// serial of the last pointer press: moving and resizing need it
    serial: u32,
    look_stamp: Option<std::time::SystemTime>,
    /// the program draws its own frame: under another desktop it rounds its corners itself
    client_frame: bool,
    /// The shadow handed to KWin, which gives none to a window that draws its own frame.
    shadow: Option<WindowShadow>,
    /// maximised, fullscreen or tiled: square corners
    squared: bool,
    data_device_manager: DataDeviceManagerState,
    data_device: Option<DataDevice>,
    copy_source: Option<CopyPasteSource>,
    /// a drag out of the window: its source, what it offers, and the picture under the pointer (kept alive until it ends)
    drag_source: Option<smithay_client_toolkit::data_device_manager::data_source::DragSource>,
    drag_offers: Vec<(String, std::sync::Arc<dyn Fn() -> Vec<u8> + Send + Sync>)>,
    drag_icon: Option<(wl_surface::WlSurface, SlotPool)>,
    clip_text: String,
    /// the picture on the clipboard when we copied one (then `clip_text` is empty)
    clip_png: Vec<u8>,
    /// serial of the last key press or click: setting the clipboard needs one
    input_serial: u32,
    paste_out: Outbox<String>,
    paste_in: Inbox<String>,
    /// what was dropped on the window: (files, text)
    drop_out: Outbox<(Vec<std::path::PathBuf>, String, Option<[f32; 2]>)>,
    drop_in: Inbox<(Vec<std::path::PathBuf>, String, Option<[f32; 2]>)>,
    perf: Perf,
    /// window buffers kept for the next frames (see `Kept`)
    buffers: Vec<Kept>,
    /// a frame was drawn since memory was last handed back to the system
    trim_wanted: bool,
    /// the timer that hands it back is armed
    trim_armed: bool,
    /// the appearance file is watched (inotify): no need to look at it on a timer
    look_watched: bool,
    menu: Option<crate::appmenu::Client>,
    conn: Connection,
    wl_compositor: WlCompositor,
    subcompositor: Option<WlSubcompositor>,
    viewporter: Option<WpViewporter>,
    /// the surface under the window that carries `Host::layer`
    under: Option<Under>,
    /// the surface under the window that carries `Host::foreign`
    foreign: ForeignLayer,
    /// what another window is made of
    compositor_state: CompositorState,
    xdg_shell: XdgShell,
    layer_shell: Option<LayerShell>,
    fractional_manager: Option<WpFractionalScaleManagerV1>,
    app_id: String,
    dialogs: Vec<Dialog>,
    pointer_on_dialog: Option<u32>,
    keys_on_dialog: Option<u32>,
}

/// A shared-memory buffer the window showed before, kept to be drawn into again once the compositor lets go of it.
/// It already holds an older frame, so only what changed since then is copied in, instead of the whole window every
/// frame into a fresh buffer (which also had the kernel hand out new pages each time).
struct Kept {
    buffer: Buffer,
    w: usize,
    h: usize,
    /// the parts of the window this buffer is behind on (x0, y0, x1, y1); empty: it is up to date
    stale: Vec<[i32; 4]>,
}

/// Buffers kept at most: one on screen, one being drawn, and one more for a compositor that holds on to the last two.
const KEPT_BUFFERS: usize = 3;

/// The subsurface below the window, with the graphics card drawing into it.
struct Under {
    // dropped first: the card's surface must go before the wl_surface it was made for
    #[cfg(feature = "gpu")]
    gpu: Option<crate::layer::GpuLayer>,
    surface: wl_surface::WlSurface,
    subsurface: WlSubsurface,
    viewport: Option<WpViewport>,
    shown: bool,
}

impl Drop for Under {
    fn drop(&mut self) {
        #[cfg(feature = "gpu")]
        drop(self.gpu.take());
        self.subsurface.destroy();
        if let Some(v) = self.viewport.take() {
            v.destroy();
        }
        self.surface.destroy();
    }
}

impl<A: App + 'static> Runtime<A> {
    /// Name the pointer shape to the compositor when it changed (or the pointer just came in).
    fn cursor_ops(&mut self) {
        let want = self.host.cursor.unwrap_or(self.state.cursor);
        // (over the dialog the pointer is the dialog's to name)
        if self.pointer_on_dialog.is_some() || self.shown_cursor == Some(want) || self.enter_serial == 0 {
            return;
        }
        let Some(dev) = &self.shape_device else { return };
        dev.set_shape(self.enter_serial, shape_of(want));
        self.shown_cursor = Some(want);
    }

    /// Do what the program asked of the window during the frame.
    fn window_ops(&mut self) {
        let (drag, resize) = (std::mem::take(&mut self.host.drag), self.host.resize.take());
        if let Some(seat) = self.seat.clone() {
            if drag {
                self.window.move_(&seat, self.serial);
            } else if let Some(edge) = resize {
                self.window.resize(&seat, self.serial, edge.raw());
            }
        }
        if std::mem::take(&mut self.host.minimize) {
            self.window.set_minimized();
        }
        if std::mem::take(&mut self.host.toggle_maximize) {
            if self.host.maximized {
                self.window.unset_maximized();
            } else {
                self.window.set_maximized();
            }
        }
    }

    /// A drag out of the window, as the program asked during the frame.
    fn drag_ops(&mut self) {
        let Some(d) = self.host.start_drag.take() else { return };
        if self.data_device.is_none() {
            return;
        }
        let mimes: Vec<String> = d.offers.iter().map(|o| o.0.clone()).collect();
        let source = self.data_device_manager.create_drag_and_drop_source(&self.qh, mimes, DndAction::Copy);
        let icon = d.icon.and_then(|ic| self.drag_icon_surface(ic));
        let Some(dd) = &self.data_device else { return };
        source.start_drag(dd, self.window.wl_surface(), icon.as_ref().map(|i| &i.0), self.serial);
        self.drag_source = Some(source);
        self.drag_offers = d.offers;
        self.drag_icon = icon;
        self.host.dragging = true;
    }

    /// A surface showing `ic`, placed so that its hot point is under the pointer.
    fn drag_icon_surface(&mut self, ic: DragIcon) -> Option<(wl_surface::WlSurface, SlotPool)> {
        let (w, h) = (ic.w as i32, ic.h as i32);
        if w <= 0 || h <= 0 || ic.rgba.len() != (w * h * 4) as usize {
            return None;
        }
        let mut pool = SlotPool::new((w * h * 4) as usize, &self.shm).ok()?;
        let (buffer, canvas) = pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888).ok()?;
        // premultiplied BGRA, as the desktop reads ARGB8888
        for (o, p) in canvas.chunks_exact_mut(4).zip(ic.rgba.chunks_exact(4)) {
            let a = p[3] as u32;
            let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            o.copy_from_slice(&[pm(p[2]), pm(p[1]), pm(p[0]), p[3]]);
        }
        let surface = self.wl_compositor.create_surface(&self.qh, ());
        surface.set_buffer_scale(ic.scale.max(1));
        // the top-left corner starts at the pointer: the picture is moved so that its hot point is there instead
        if wayland_client::Proxy::version(&surface) >= 5 {
            surface.offset(-ic.hot[0], -ic.hot[1]);
            surface.attach(Some(buffer.wl_buffer()), 0, 0);
        } else {
            surface.attach(Some(buffer.wl_buffer()), -ic.hot[0], -ic.hot[1]);
        }
        surface.damage_buffer(0, 0, w, h);
        surface.commit();
        Some((surface, pool))
    }

    /// The drag out of the window is over (dropped or cancelled).
    fn drag_ended(&mut self) {
        self.drag_source = None;
        self.drag_offers.clear();
        if let Some((surface, _)) = self.drag_icon.take() {
            surface.destroy();
        }
        self.host.dragging = false;
        self.dirty = true;
    }

    /// The clipboard, as the program asked during the frame.
    fn clipboard_ops(&mut self) {
        if let Some(text) = self.host.copy.take() {
            if let Some(dd) = &self.data_device {
                let source = self.data_device_manager.create_copy_paste_source(&self.qh, COPY_MIMES);
                source.set_selection(dd, self.input_serial);
                self.clip_text = text;
                self.clip_png.clear();
                self.copy_source = Some(source);
            }
        }
        if let Some(png) = self.host.copy_image.take() {
            if let Some(dd) = &self.data_device {
                let source = self.data_device_manager.create_copy_paste_source(&self.qh, ["image/png"]);
                source.set_selection(dd, self.input_serial);
                self.clip_text.clear();
                self.clip_png = png;
                self.copy_source = Some(source);
            }
        }
        if std::mem::take(&mut self.host.paste) {
            if self.copy_source.is_some() {
                // our own selection: no round trip through the compositor (a picture is no text to paste)
                if self.clip_png.is_empty() {
                    let text = self.clip_text.clone();
                    self.paste_out.send(text);
                }
            } else if let Some(dd) = &self.data_device {
                if let Some(offer) = dd.data().selection_offer() {
                    if let Some(mime) = offer.with_mime_types(|m| COPY_MIMES.iter().find(|c| m.iter().any(|x| x == *c)).map(|s| s.to_string())) {
                        if let Ok(mut pipe) = offer.receive(mime) {
                            let out = self.paste_out.clone();
                            std::thread::spawn(move || {
                                let mut buf = Vec::new();
                                if pipe.read_to_end(&mut buf).is_ok() {
                                    out.send(String::from_utf8_lossy(&buf).into_owned());
                                }
                            });
                        }
                    }
                }
            }
        }
    }

    /// The shell changed its look (or its language): follow it.
    fn follow_look(&mut self) {
        let stamp = Appearance::stamp();
        if stamp != self.look_stamp {
            self.look_stamp = stamp;
            let look = Appearance::load();
            crate::i18n::set_language(&look.language);
            if look != self.host.appearance {
                self.host.appearance = look;
                self.frame.invalidate();
                self.schedule();
                self.schedule_dialogs();
            }
        }
    }

    /// A window that is not shown gets no frames from the compositor, and `tick` runs with the frames: what other
    /// threads bring would lie unread until it is shown again.
    fn tick_covered(&mut self) {
        if !self.frame_pending || self.frame_sent.elapsed() < std::time::Duration::from_millis(250) {
            return;
        }
        self.host.covered = true;
        self.app.tick(&mut self.host);
        self.dirty |= std::mem::take(&mut self.host.redraw);
        if let Some(t) = self.host.title.take() {
            self.window.set_title(t);
        }
    }

    fn schedule(&mut self) {
        self.dirty = true;
        if self.configured && !self.frame_pending {
            self.draw();
        }
    }

    /// Device pixels per logical pixel: the desktop's exact scale when it gave one, else the whole one.
    fn fscale(&self) -> f32 {
        match (&self.viewport, self.frac) {
            (Some(_), Some(f)) => f.max(0.5),
            _ => self.scale as f32,
        }
    }

    /// Open the surface under the window and the card behind it.
    #[cfg(feature = "gpu")]
    fn open_under(&self) -> Result<Under, String> {
        use std::ffi::c_void;
        use std::ptr::NonNull;
        let sub = self.subcompositor.as_ref().ok_or("the desktop has no wl_subcompositor")?;
        let parent = self.window.wl_surface();
        let surface = self.wl_compositor.create_surface(&self.qh, ());
        let subsurface = sub.get_subsurface(&surface, parent, &self.qh, ());
        // the card presents when it likes; the window's controls do not wait for it, nor it for them
        subsurface.set_desync();
        subsurface.place_below(parent);
        // the controls above take the pointer: the picture takes none
        let none = self.wl_compositor.create_region(&self.qh, ());
        surface.set_input_region(Some(&none));
        none.destroy();
        let viewport = self.viewporter.as_ref().map(|v| v.get_viewport(&surface, &self.qh, ()));
        // the stacking order is applied with the window's next commit
        self.window.commit();
        let display = NonNull::new(self.conn.backend().display_ptr() as *mut c_void).ok_or("no wl_display")?;
        let handle = NonNull::new(wayland_client::Proxy::id(&surface).as_ptr() as *mut c_void).ok_or("no wl_surface")?;
        let gpu = crate::layer::GpuLayer::new(display, handle);
        let gpu = match gpu {
            Ok(g) => g,
            Err(e) => {
                // the objects made so far go with this
                drop(Under { gpu: None, surface, subsurface, viewport, shown: false });
                return Err(e);
            }
        };
        Ok(Under { gpu: Some(gpu), surface, subsurface, viewport, shown: false })
    }

    /// Show (or hide) the program's picture layer for a window of `w` x `h` device pixels. True when the layer is on screen:
    /// the window's own pixels must then leave it see-through.
    #[cfg(feature = "gpu")]
    fn place_layer(&mut self, layer: Option<Layer>, w: usize, h: usize, fs: f32, glass: &[GlassRect]) -> bool {
        let Some(l) = layer else {
            if let Some(u) = self.under.as_mut().filter(|u| u.shown) {
                u.surface.attach(None, 0, 0);
                u.surface.commit();
                u.shown = false;
                if let Some(g) = &mut u.gpu {
                    g.forget();
                }
            }
            return false;
        };
        if self.under.is_none() {
            match self.open_under() {
                Ok(u) => self.under = Some(u),
                Err(e) => {
                    eprintln!("chebrium: no picture on the card ({e}); drawing it on the processor");
                    self.host.gpu_layer = false;
                    return false;
                }
            }
        }
        let (scale, frac) = (self.scale, self.frac);
        let (width, height) = (self.width as i32, self.height as i32);
        let Some(u) = self.under.as_mut() else { return false };
        match (&u.viewport, frac) {
            (Some(v), Some(_)) => {
                u.surface.set_buffer_scale(1);
                v.set_destination(width, height);
            }
            _ => u.surface.set_buffer_scale(scale),
        }
        let Some(gpu) = u.gpu.as_mut() else { return false };
        let size = [w as u32, h as u32];
        let result = match &l {
            Layer::Still(p) => gpu.render(size, fs, p, glass),
            Layer::Live(p) => gpu.render_live(size, fs, p, glass),
            Layer::Scene(p) => gpu.render_scene(size, fs, p, glass),
        };
        match result {
            Ok(()) => {
                u.shown = true;
                true
            }
            Err(e) => {
                eprintln!("chebrium: the card could not draw the picture ({e}); drawing it on the processor");
                self.host.gpu_layer = false;
                self.under = None;
                false
            }
        }
    }

    #[cfg(not(feature = "gpu"))]
    fn place_layer(&mut self, _: Option<Layer>, _: usize, _: usize, _: f32, _: &[GlassRect]) -> bool {
        false
    }

    /// Show the program's foreign picture. True when the window must paint no background of its own.
    fn place_foreign(&mut self, wanted: Option<Foreign>) -> bool {
        if wanted.is_some() && self.foreign.surfaces.is_none() {
            let Some(sub) = self.subcompositor.as_ref() else { return false };
            let parent = self.window.wl_surface();
            let surface = self.wl_compositor.create_surface(&self.qh, ());
            let subsurface = sub.get_subsurface(&surface, parent, &self.qh, ());
            subsurface.set_desync();
            subsurface.place_below(parent);
            // the controls above take the pointer: the picture takes none
            let none = self.wl_compositor.create_region(&self.qh, ());
            surface.set_input_region(Some(&none));
            none.destroy();
            let viewport = self.viewporter.as_ref().map(|v| v.get_viewport(&surface, &self.qh, ()));
            self.foreign.surfaces = Some(Surfaces { surface, subsurface, viewport });
            self.window.commit();
        }
        let active = wanted.is_some();
        let news = self.foreign.show(wanted, self.frac.is_some(), self.scale, &self.qh);
        self.tell_foreign(news);
        active
    }

    fn dmabuf_known(&mut self) {
        self.host.dmabuf = self.subcompositor.is_some() && !self.foreign.formats.is_empty();
        self.host.dmabuf_formats = std::sync::Arc::new(self.foreign.formats.clone());
        self.schedule();
    }

    fn tell_foreign(&mut self, news: News) {
        if news.commit_window {
            self.window.commit();
        }
        for id in news.released {
            self.app.foreign_released(id);
        }
        if !news.failed.is_empty() {
            for id in news.failed {
                self.app.foreign_failed(id);
            }
            self.schedule();
        }
    }

    fn draw(&mut self) {
        // the corners may have changed with the look
        self.sync_shadow();
        self.dirty = false;
        self.host.covered = false;
        let s = self.scale;
        let fs = self.fscale();
        let (w, h) = ((self.width as f32 * fs).round() as usize, (self.height as f32 * fs).round() as usize);
        self.frame.resize(w, h);
        for text in self.paste_in.drain() {
            // a field being edited takes the pasted text; otherwise the program does
            if !self.state.insert_text(&text) {
                self.app.clipboard(text, &mut self.host);
            }
        }
        for (files, text, at) in self.drop_in.drain() {
            let over = std::mem::replace(&mut self.host.drag_over, at);
            self.app.dropped(files, text, &mut self.host);
            self.host.drag_over = over;
        }
        if let Some(client) = &mut self.menu {
            for id in client.take() {
                self.app.menu_action(id, &mut self.host);
            }
            client.set(&self.app.menus());
            self.host.menu_bar = client.available() && self.host.appearance.menubar;
        }
        self.app.tick(&mut self.host);
        crate::canvas::set_corner_smoothing(self.host.appearance.corners);
        crate::style::set_danger(self.host.appearance.danger);
        {
            let l = &self.host.appearance;
            crate::canvas::set_glass_look(crate::canvas::GlassLook { look: l.glass_look, tint: l.glass_tint, border: l.glass_border, dark: l.dark, drop: l.glass_drop });
        }
        let (bg, mut bg_a) = self.app.background(&self.host.appearance);
        let t_build = std::time::Instant::now();
        let dt = self.state.begin_frame();
        let style = self.app.style(&self.host.appearance);
        self.host.scale = fs;
        // the widgets draw into a recording; nothing is painted yet
        let mut recorder = Recorder::new(&mut self.gfx, fs);
        let mut ui = Ui::new(&mut recorder, &mut self.state, style, dt);
        // a menu of the header bar is over everything: the program draws under it, deaf to the pointer
        let held = crate::chrome::strip_begin(&mut ui, &mut self.host);
        // asked for anew each frame
        self.host.cursor = None;
        self.app.draw(&mut ui, [self.width as f32, self.height as f32], &mut self.host);
        if let Some(id) = crate::chrome::strip_end(&mut ui, &mut self.host, held, [self.width as f32, self.height as f32]) {
            self.app.menu_action(id, &mut self.host);
        }
        let seen = ui.edit_seen;
        let mut cmds = recorder.cmds;
        // a picture on the card goes under the window: its own pixels are left see-through for it
        let (still, live) = (self.host.layer.take(), self.host.live.take());
        #[cfg(feature = "gpu")]
        let still = self.host.scene.take().map(Layer::Scene).or(still.map(Layer::Still));
        #[cfg(not(feature = "gpu"))]
        let still = still.map(Layer::Still);
        let layer = live.map(Layer::Live).or(still);
        let wanted = layer.is_some();
        // glass over that picture is made by the card (the picture is not on the processor's canvas to blur and bend)
        let dest = layer.as_ref().map(|l| match l {
            Layer::Still(p) => p.dest,
            Layer::Live(p) => p.dest,
            #[cfg(feature = "gpu")]
            Layer::Scene(p) => p.dest,
        });
        let over = |r: &[f32; 4]| dest.is_some_and(|d| r[0] < d[0] + d[2] && r[0] + r[2] > d[0] && r[1] < d[1] + d[3] && r[1] + r[3] > d[1]);
        let look = &self.host.appearance;
        let glass: Vec<GlassRect> = cmds
            .iter()
            .filter_map(|c| match c {
                Cmd::Glass { r, radius, strength, dark, menu, .. } if over(r) => {
                    // the theme's tint is for the theme's own light or dark; the other one is the liquid default
                    let tint = if *dark == look.dark { look.glass_tint } else if *dark { [0.08, 0.08, 0.09, 0.55] } else { [1.0, 1.0, 1.0, 0.12] };
                    let mut g = crate::canvas::GlassLook { look: look.glass_look, tint, border: look.glass_border, dark: *dark, drop: look.glass_drop };
                    if *menu {
                        g = crate::canvas::menu_look(g, *dark);
                    }
                    Some(GlassRect { r: *r, radius: *radius, strength: *strength, dark: *dark, look: g.look, tint: g.tint, border: g.border, drop: g.drop })
                }
                _ => None,
            })
            .collect();
        if self.place_layer(layer, w, h, fs, &glass) {
            bg_a = 0.0;
            // only the shadow of those panels is painted here: their middle stays see-through for the card's glass
            for c in cmds.iter_mut() {
                if let Cmd::Glass { r, radius, strength, shadow, .. } = *c {
                    if over(&r) {
                        *c = Cmd::GlassShadow { r, radius, strength: if shadow { strength } else { 0.0 } };
                    }
                }
            }
        } else if wanted {
            // the card cannot do it: draw the frame again, the program puts the picture in itself now
            return self.draw();
        }
        let foreign = self.host.foreign.take();
        if self.place_foreign(foreign) {
            bg_a = 0.0;
        }
        self.window_ops();
        if let Some(m) = self.host.set_min_size.take() {
            if !self.host.fixed {
                self.window.set_min_size(Some(m));
            }
        }
        if let Some(sz) = self.host.set_size.take() {
            if self.host.fixed {
                // a window of one size: it is the new size that is the only one
                self.window.set_min_size(Some(sz));
                self.window.set_max_size(Some(sz));
            }
            if sz != (self.width, self.height) {
                self.width = sz.0;
                self.height = sz.1;
                self.dirty = true;
            }
        }
        self.clipboard_ops();
        self.drag_ops();
        self.cursor_ops();
        self.state.end_frame(seen);
        self.sync_dialogs();
        // moving things need another frame; the frame callback below delivers it
        let more = self.state.animating() || std::mem::take(&mut self.host.redraw);
        if more {
            self.dirty = true;
        }
        if let Some(t) = self.host.title.take() {
            self.window.set_title(t);
        }
        match self.host.fullscreen.take() {
            Some(true) => self.window.set_fullscreen(None),
            Some(false) => self.window.unset_fullscreen(),
            None => {}
        }
        let surface = self.window.wl_surface().clone();
        let build_ms = t_build.elapsed().as_secs_f64() * 1000.0;
        // the frame is painted straight into a window buffer: one the compositor has let go of, brought up to date
        let t_update = std::time::Instant::now();
        let (pool, buffers) = (&mut self.pool, &mut self.buffers);
        let mut chosen = None;
        let (chosen_out, mut copy_ms) = (&mut chosen, 0.0);
        let copy_out = &mut copy_ms;
        let damage = self.frame.update_into(cmds, &mut self.gfx, (bg, bg_a), fs, move |damage: &[[i32; 4]]| {
            let t = std::time::Instant::now();
            let i = ready_buffer(pool, buffers, w, h, damage)?;
            *chosen_out = Some(i);
            *copy_out = t.elapsed().as_secs_f64() * 1000.0;
            buffers[i].buffer.canvas(pool)
        });
        if self.perf.on {
            self.perf.build += build_ms;
            self.perf.update += t_update.elapsed().as_secs_f64() * 1000.0 - copy_ms;
        }
        let (Some(damage), Some(i)) = (damage, chosen) else {
            if self.perf.on {
                self.perf.skipped += 1;
                self.perf.report();
            }
            if !self.frame.is_valid() {
                // no buffer could be had: the frame was forgotten and is drawn again, in full
                self.dirty = true;
            }
            // nothing on screen changed: no buffer is sent, but an animation still needs its next callback
            if more || self.dirty {
                surface.frame(&self.qh, surface.clone());
                self.window.commit();
                {
                    self.frame_pending = true;
                    self.frame_sent = std::time::Instant::now();
                }
            }
            return;
        };
        // every other buffer is now behind on the changed boxes; the one painted goes to the end of the list, so the
        // list runs from the one unused the longest to the one on screen
        for (k, kept) in self.buffers.iter_mut().enumerate() {
            if k != i {
                kept.stale.extend_from_slice(&damage);
                if kept.stale.len() > 8 {
                    // many small parts: one box around them is copied instead
                    let all = kept.stale.iter().fold(kept.stale[0], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
                    kept.stale = vec![all];
                }
            }
        }
        // under another desktop nobody rounds the window: its corners are cut here (only where this frame painted, so a
        // pixel is never cut twice)
        if self.client_frame && self.host.appearance.foreign && !self.squared {
            let radius = self.host.appearance.radius.clamp(0.0, 40.0) * fs;
            if let Some(px) = self.buffers[i].buffer.canvas(&mut self.pool) {
                round_corners(px, w, h, radius, &damage);
                let (tone, alpha) = edge_line(self.host.appearance.dark);
                outline(px, w, h, radius, fs.max(1.0), tone, alpha, &damage);
            }
        }
        let kept = self.buffers.remove(i);
        self.buffers.push(kept);
        let buffer = &self.buffers.last().expect("just pushed").buffer;
        if self.perf.on {
            self.perf.frames += 1;
            self.perf.copy += copy_ms;
            self.perf.pixels += damage.iter().map(|d| ((d[2] - d[0]).max(0) as u64) * ((d[3] - d[1]).max(0) as u64)).sum::<u64>();
            self.perf.report();
        }
        match (&self.viewport, self.frac) {
            // the buffer has the exact scale's pixels: the viewport says how big it is on the screen
            (Some(v), Some(_)) => {
                surface.set_buffer_scale(1);
                v.set_destination(self.width as i32, self.height as i32);
            }
            _ => surface.set_buffer_scale(s),
        }
        for d in &damage {
            surface.damage_buffer(d[0], d[1], d[2] - d[0], d[3] - d[1]);
        }
        surface.frame(&self.qh, surface.clone());
        if buffer.attach_to(&surface).is_ok() {
            self.window.commit();
            {
                    self.frame_pending = true;
                    self.frame_sent = std::time::Instant::now();
                }
        }
        self.want_trim();
    }

    /// Under another desktop a window with its own frame has a shadow while it floats. True when it was changed.
    fn sync_shadow(&mut self) -> bool {
        let Some(shadow) = &mut self.shadow else { return false };
        let wanted = self.client_frame && self.host.appearance.foreign && !self.squared;
        let radius = wanted.then(|| self.host.appearance.radius.clamp(0.0, 40.0).round() as usize);
        shadow.set(self.window.wl_surface(), radius, &self.shm, &self.qh)
    }

    /// Free memory goes back to the system a few seconds after the program last drew (what a decoder, an image load or
    /// a burst of frames left behind). A timer does it once and goes away, so an idle program is not woken for it.
    fn want_trim(&mut self) {
        self.trim_wanted = true;
        if self.trim_armed {
            return;
        }
        use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
        let armed = self.loop_handle.insert_source(Timer::from_duration(Duration::from_secs(5)), |_, _, rt: &mut Runtime<A>| {
            if std::mem::take(&mut rt.trim_wanted) {
                crate::mem::trim();
                // drawn again since the timer was set: look again later
                TimeoutAction::ToDuration(Duration::from_secs(5))
            } else {
                rt.trim_armed = false;
                TimeoutAction::Drop
            }
        });
        self.trim_armed = armed.is_ok();
    }

    fn on_key(&mut self, event: KeyEvent) {
        // an open menu of the header bar takes the arrows, Enter and Esc; the program does not see keys meanwhile
        if let Some(pop) = self.host.strip.pop.as_mut() {
            let key = match event.keysym {
                Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
                Keysym::Escape => Some(Key::Esc),
                Keysym::Up => Some(Key::Up),
                Keysym::Down => Some(Key::Down),
                Keysym::Left => Some(Key::Left),
                Keysym::Right => Some(Key::Right),
                _ => None,
            };
            if let Some(k) = key {
                pop.key(k);
            }
            self.schedule();
            return;
        }
        // a program that reads the keyboard itself gets the key as it is (not a key meant for its dialog)
        let serial = self.input_serial;
        if self.keys_on_dialog.is_none() && self.app.raw_key(&event, &self.mods, serial, &mut self.host) {
            self.schedule();
            return;
        }
        let mods = KeyMods { ctrl: self.mods.ctrl, alt: self.mods.alt, shift: self.mods.shift };
        let key = match event.keysym {
            Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
            Keysym::Escape => Some(Key::Esc),
            Keysym::BackSpace => Some(Key::Backspace),
            Keysym::Delete => Some(Key::Delete),
            Keysym::Up => Some(Key::Up),
            Keysym::Down => Some(Key::Down),
            Keysym::Left => Some(Key::Left),
            Keysym::Right => Some(Key::Right),
            Keysym::Home => Some(Key::Home),
            Keysym::End => Some(Key::End),
            Keysym::Page_Up => Some(Key::PageUp),
            Keysym::Page_Down => Some(Key::PageDown),
            Keysym::F2 => Some(Key::F2),
            Keysym::F5 => Some(Key::F5),
            // with Ctrl held the text is a control character; shortcuts want the plain letter
            // on another layout (Ukrainian, Russian...) the letter is not Latin: take the key's place on the keyboard instead,
            // so Ctrl+C/V/X/A/Z work the same on every layout
            _ if mods.ctrl => event.keysym.key_char().map(|c| c.to_ascii_lowercase()).map(|c| if c.is_ascii() { c } else { qwerty_letter(event.raw_code).unwrap_or(c) }).map(Key::Char),
            _ => event.utf8.as_deref().and_then(|t| t.chars().find(|c| !c.is_control())).map(Key::Char),
        };
        let Some(key) = key else { return };
        if let Some(id) = self.keys_on_dialog {
            self.dialog_key(id, key, mods);
            return;
        }
        if !self.state.key(key, mods) {
            self.app.key(key, mods, &mut self.host);
        }
        // Ctrl+C / X / V in a text field: the clipboard is the runtime's to reach
        if let Some(t) = self.state.clip_out.take() {
            self.host.copy = Some(t);
        }
        if std::mem::take(&mut self.state.want_paste) {
            self.host.paste = true;
        }
        self.schedule();
    }
}

/// The desktop's name for a pointer shape.
fn shape_of(c: crate::ui::Cursor) -> smithay_client_toolkit::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape {
    use crate::ui::Cursor;
    use smithay_client_toolkit::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
    match c {
        Cursor::Default => Shape::Default,
        Cursor::Text => Shape::Text,
        Cursor::Pointer => Shape::Pointer,
        Cursor::Grab => Shape::Grab,
        Cursor::Grabbing => Shape::Grabbing,
        Cursor::Move => Shape::Move,
        Cursor::ResizeH => Shape::EwResize,
        Cursor::ResizeV => Shape::NsResize,
        Cursor::ResizeNwse => Shape::NwseResize,
        Cursor::ResizeNesw => Shape::NeswResize,
        Cursor::NotAllowed => Shape::NotAllowed,
        Cursor::Wait => Shape::Wait,
        Cursor::Crosshair => Shape::Crosshair,
    }
}

/// A window buffer of `w` x `h` to paint the next frame into, holding the last frame's pixels everywhere outside
/// `damage` (the parts that are painted anew): its index in `buffers`. A buffer the compositor has let go of is reused and
/// gets only what it is behind on, copied from the buffer on screen (the last in the list); a new one is made when all
/// are still held. `None` when there is no memory for one, or nothing to bring it up to date from.
fn ready_buffer(pool: &mut SlotPool, buffers: &mut Vec<Kept>, w: usize, h: usize, damage: &[[i32; 4]]) -> Option<usize> {
    buffers.retain(|k| (k.w, k.h) == (w, h));
    let free = buffers.iter().position(|k| k.buffer.canvas(pool).is_some());
    let at = match free {
        Some(i) => i,
        None => {
            let buffer = match pool.create_buffer(w as i32, h as i32, (w * 4) as i32, wl_shm::Format::Argb8888) {
                Ok((b, _)) => b,
                Err(e) => {
                    eprintln!("chebrium: buffer: {e}");
                    return None;
                }
            };
            // all of them still held (a compositor that keeps buffers long): the oldest goes, destroyed once released;
            // never the one on screen, which the new one is filled from
            if buffers.len() >= KEPT_BUFFERS {
                buffers.remove(0);
            }
            buffers.push(Kept { buffer, w, h, stale: vec![[0, 0, w as i32, h as i32]] });
            buffers.len() - 1
        }
    };
    // what is painted anew needs no copy
    let inside = |a: [i32; 4], b: [i32; 4]| a[0] >= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] <= b[3];
    let mut stale = std::mem::take(&mut buffers[at].stale);
    stale.retain(|st| !damage.iter().any(|d| inside(*st, *d)));
    if stale.is_empty() {
        return Some(at);
    }
    let src = buffers.len() - 1;
    if src == at {
        // behind on something with nothing to copy it from: the caller paints everything
        buffers[at].stale = stale;
        return None;
    }
    let stride = w * 4;
    let len = h * stride;
    // the buffer on screen may still be read by the compositor; reading it here too is fine (only writing is not)
    let from = pool.raw_data_mut(&buffers[src].buffer.slot()).as_ptr();
    let to = buffers[at].buffer.canvas(pool)?;
    if to.len() < len {
        return None;
    }
    // SAFETY: the two buffers are different slots of the pool (`at != src`), so `from` (valid for `len` bytes: every
    // kept buffer is w x h with this stride) does not overlap `to`, and nothing writes the source meanwhile
    let from = unsafe { std::slice::from_raw_parts(from, len) };
    for st in stale {
        let (x0, x1) = (st[0].clamp(0, w as i32) as usize * 4, st[2].clamp(0, w as i32) as usize * 4);
        if x0 < x1 {
            for y in st[1].clamp(0, h as i32) as usize..st[3].clamp(0, h as i32) as usize {
                let row = y * stride;
                to[row + x0..row + x1].copy_from_slice(&from[row + x0..row + x1]);
            }
        }
    }
    Some(at)
}

/// The Latin letter printed on the key with this evdev code on a QWERTY keyboard.
fn qwerty_letter(code: u32) -> Option<char> {
    const ROWS: [(u32, &str); 3] = [(16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")];
    ROWS.iter().find_map(|(first, row)| code.checked_sub(*first).and_then(|i| row.chars().nth(i as usize)))
}

impl<A: App + 'static> CompositorHandler for Runtime<A> {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, new_factor: i32) {
        if let Some(id) = self.dialog_of(surface) {
            self.dialog_scale(id, new_factor);
        } else if new_factor != self.scale {
            self.scale = new_factor.max(1);
            self.schedule();
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, _: u32) {
        if let Some(id) = self.dialog_of(surface) {
            self.dialog_frame_done(id);
            return;
        }
        self.frame_pending = false;
        if self.dirty {
            self.draw();
        }
    }
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl<A: App + 'static> OutputHandler for Runtime<A> {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl<A: App + 'static> WindowHandler for Runtime<A> {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &Window) {
        if let Some(id) = self.dialog_of(window.wl_surface()) {
            self.dismiss_dialog(id);
            return;
        }
        self.host.quit = true;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &Window, configure: WindowConfigure, _: u32) {
        if let Some(id) = self.dialog_of(window.wl_surface()) {
            if id == u32::MAX {
                self.pip_sized(configure.new_size.0.map(|v| v.get()));
            }
            self.dialog_configured(id);
            return;
        }
        let (w, h) = (configure.new_size.0.map(|v| v.get()).unwrap_or(self.width), configure.new_size.1.map(|v| v.get()).unwrap_or(self.height));
        let changed = (w, h) != (self.width, self.height);
        self.width = w;
        self.height = h;
        self.host.maximized = configure.state.contains(WindowState::MAXIMIZED);
        let squared = configure.state.intersects(WindowState::MAXIMIZED | WindowState::FULLSCREEN | WindowState::TILED_LEFT | WindowState::TILED_RIGHT | WindowState::TILED_TOP | WindowState::TILED_BOTTOM);
        if squared != self.squared {
            self.squared = squared;
            self.frame.invalidate();
        }
        self.host.activated = configure.is_activated();
        let first = !self.configured;
        self.configured = true;
        // a shadow comes or goes with a commit; the first one goes out with the first frame
        if self.sync_shadow() && !first {
            self.window.commit();
        }
        if first || changed {
            self.schedule();
        }
    }
}

impl<A: App + 'static> SeatHandler for Runtime<A> {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if self.data_device.is_none() {
            self.data_device = Some(self.data_device_manager.get_data_device(qh, &seat));
        }
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let kb = self.seat_state.get_keyboard_with_repeat(qh, &seat, None, self.loop_handle.clone(), Box::new(|rt: &mut Runtime<A>, _kb, event| rt.on_key(event))).expect("keyboard");
            self.keyboard = Some(kb);
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            let ptr = self.seat_state.get_pointer(qh, &seat).expect("pointer");
            self.shape_device = self.shape_manager.as_ref().map(|m| m.get_shape_device(&ptr, qh));
            self.pointer = Some(ptr);
            self.seat = Some(seat.clone());
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard {
            if let Some(k) = self.keyboard.take() {
                k.release();
            }
        }
        if capability == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl<A: App + 'static> KeyboardHandler for Runtime<A> {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, surface: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {
        self.keys_on_dialog = self.dialog_of(surface);
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, serial: u32, event: KeyEvent) {
        self.input_serial = serial;
        self.on_key(event);
    }
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.app.raw_key_release(&event, &self.mods);
        self.schedule();
    }
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, modifiers: Modifiers, _: u32) {
        self.mods = modifiers;
        self.state.mods = KeyMods { ctrl: modifiers.ctrl, alt: modifiers.alt, shift: modifiers.shift };
        self.dialog_modifiers(self.state.mods);
    }
}

impl<A: App + 'static> PointerHandler for Runtime<A> {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        let (mut main, mut other) = (false, None);
        for ev in events {
            let p = [ev.position.0 as f32, ev.position.1 as f32];
            if let Some(id) = self.dialog_of(&ev.surface) {
                if let PointerEventKind::Enter { serial } = ev.kind {
                    self.enter_serial = serial;
                    self.pointer_on_dialog = Some(id);
                }
                if let PointerEventKind::Leave { .. } = ev.kind {
                    self.pointer_on_dialog = None;
                }
                if let PointerEventKind::Press { serial, .. } = ev.kind {
                    self.serial = serial;
                    self.input_serial = serial;
                }
                self.dialog_pointer(id, &ev.kind, p);
                other = Some(id);
                continue;
            }
            if &ev.surface != self.window.wl_surface() {
                continue;
            }
            main = true;
            if let PointerEventKind::Enter { serial } = ev.kind {
                self.enter_serial = serial;
                // a new enter forgets the shape: it has to be named again
                self.shown_cursor = None;
            }
            if let PointerEventKind::Press { serial, .. } = ev.kind {
                self.serial = serial;
                self.input_serial = serial;
            }
            // a program that reads the pointer itself gets every event first
            let kind = match ev.kind {
                PointerEventKind::Enter { .. } => PointerKind::Enter,
                PointerEventKind::Leave { .. } => PointerKind::Leave,
                PointerEventKind::Motion { .. } => PointerKind::Motion,
                PointerEventKind::Press { button, serial, .. } => PointerKind::Press { button, serial },
                PointerEventKind::Release { button, .. } => PointerKind::Release { button },
                PointerEventKind::Axis { horizontal, vertical, .. } => PointerKind::Axis {
                    dx: horizontal.absolute as f32,
                    dy: vertical.absolute as f32,
                    discrete_x: horizontal.discrete,
                    discrete_y: vertical.discrete,
                },
            };
            if self.app.raw_pointer(&PointerEvt { pos: p, kind }, &self.mods, &mut self.host) {
                continue;
            }
            match ev.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => self.state.pointer_move(p),
                PointerEventKind::Leave { .. } => self.state.pointer_move([-1000.0; 2]),
                PointerEventKind::Press { button, .. } if button == BTN_LEFT => self.state.pointer_down(p),
                PointerEventKind::Press { button, .. } if button == BTN_RIGHT => self.state.pointer_right_down(p),
                PointerEventKind::Release { button, .. } if button == BTN_LEFT => self.state.pointer_up(),
                PointerEventKind::Axis { vertical, .. } => {
                    let dy = if vertical.discrete != 0 { vertical.discrete as f32 * 40.0 } else { vertical.absolute as f32 };
                    self.state.pointer_scroll(dy);
                }
                _ => {}
            }
        }
        // a move or resize the press asked for goes out with this press's serial now, not at the next frame (which may be
        // far off while one is pending), when the pointer may be elsewhere and the serial is stale
        if main {
            self.window_ops();
            self.schedule();
            // what was changed here may show in the dialog
            self.schedule_dialogs();
        }
        if let Some(id) = other {
            self.schedule_dialog(id);
        }
    }
}

impl<A: App + 'static> DataDeviceHandler for Runtime<A> {
    // a drag came over the window: take files (or text) as a copy
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64, _: &wl_surface::WlSurface) {
        self.host.drag_over = Some([x as f32, y as f32]);
        self.schedule();
        let Some(offer) = self.data_device.as_ref().and_then(|dd| dd.data().drag_offer()) else { return };
        match drop_mime(&offer) {
            Some(mime) => {
                offer.set_actions(DndAction::Copy, DndAction::Copy);
                offer.accept_mime_type(offer.serial, Some(mime));
            }
            None => offer.accept_mime_type(offer.serial, None),
        }
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        self.host.drag_over = None;
        self.schedule();
    }
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        self.host.drag_over = Some([x as f32, y as f32]);
        self.schedule();
    }
    // the compositor also reports our own `set_selection` back here, so this cannot tell that someone else took the
    // clipboard (dropping the source then destroyed our own copy: a paste found nothing); `cancelled` says that
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let Some(offer) = self.data_device.as_ref().and_then(|dd| dd.data().drag_offer()) else { return };
        let Some(mime) = drop_mime(&offer) else { return };
        let Ok(mut pipe) = offer.receive(mime.clone()) else { return };
        let out = self.drop_out.clone();
        let at = self.host.drag_over;
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if pipe.read_to_end(&mut buf).is_ok() {
                let text = String::from_utf8_lossy(&buf).into_owned();
                if mime == "text/uri-list" {
                    out.send((text.lines().filter_map(file_from_uri).collect(), String::new(), at));
                } else {
                    out.send((Vec::new(), text, at));
                }
            }
            offer.finish();
        });
    }
}

/// What to ask a drag for: the files when it has them, else its text.
fn drop_mime(offer: &DragOffer) -> Option<String> {
    offer.with_mime_types(|m| {
        ["text/uri-list"].iter().chain(COPY_MIMES.iter()).find(|c| m.iter().any(|x| x == **c)).map(|s| s.to_string())
    })
}

/// The path in a `file://` line of a `text/uri-list` (percent escapes decoded).
fn file_from_uri(line: &str) -> Option<std::path::PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let rest = line.trim().strip_prefix("file://")?;
    let rest = &rest[rest.find('/')?..];
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    Some(std::path::PathBuf::from(std::ffi::OsString::from_vec(out)))
}

impl<A: App + 'static> DataOfferHandler for Runtime<A> {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

impl<A: App + 'static> DataSourceHandler for Runtime<A> {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}

    fn send_request(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource, mime: String, fd: WritePipe) {
        let mut f = std::fs::File::from(OwnedFd::from(fd));
        // what was dragged out: made on a thread, as it may still be in the works
        if self.drag_source.as_ref().is_some_and(|s| s.inner() == source) {
            if let Some((_, make)) = self.drag_offers.iter().find(|(m, _)| *m == mime) {
                let make = make.clone();
                std::thread::spawn(move || {
                    let _ = f.write_all(&make());
                });
            }
            return;
        }
        let _ = if mime == "image/png" { f.write_all(&self.clip_png) } else { f.write_all(self.clip_text.as_bytes()) };
    }

    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.copy_source.as_ref().is_some_and(|s| s.inner() == source) {
            self.copy_source = None;
        }
        if self.drag_source.as_ref().is_some_and(|s| s.inner() == source) {
            self.drag_ended();
        }
        source.destroy();
    }

    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.drag_source.as_ref().is_some_and(|s| s.inner() == source) {
            self.drag_ended();
        }
    }
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

impl<A: App + 'static> ShmHandler for Runtime<A> {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl<A: App + 'static> ProvidesRegistryState for Runtime<A> {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

delegate_compositor!(@<A: App + 'static> Runtime<A>);
delegate_dmabuf!(@<A: App + 'static> Runtime<A>);

impl<A: App + 'static> DmabufHandler for Runtime<A> {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.foreign.state
    }

    fn dmabuf_feedback(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ZwpLinuxDmabufFeedbackV1, feedback: DmabufFeedback) {
        let table = feedback.format_table();
        self.foreign.formats = feedback.tranches().iter().flat_map(|t| &t.formats).filter_map(|&i| table.get(i as usize)).map(|f| (f.format, f.modifier)).collect();
        self.dmabuf_known();
    }

    fn created(&mut self, _: &Connection, _: &QueueHandle<Self>, params: &ZwpLinuxBufferParamsV1, buffer: WlBuffer) {
        let (_, next) = self.foreign.made(params, Some(buffer));
        if let Some(f) = next {
            self.place_foreign(Some(f));
        }
    }

    fn failed(&mut self, _: &Connection, _: &QueueHandle<Self>, params: &ZwpLinuxBufferParamsV1) {
        if let (Some(id), _) = self.foreign.made(params, None) {
            self.tell_foreign(News { failed: vec![id], ..News::default() });
        }
    }

    fn released(&mut self, _: &Connection, _: &QueueHandle<Self>, buffer: &WlBuffer) {
        if let Some(id) = self.foreign.released(buffer) {
            self.app.foreign_released(id);
        }
    }
}
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore WpFractionalScaleManagerV1);
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore WpViewporter);
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore WpViewport);
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore WlSubcompositor);
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore WlSubsurface);
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore WlRegion);
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore wl_surface::WlSurface);
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore OrgKdeKwinShadowManager);
wayland_client::delegate_noop!(@<A: App + 'static> Runtime<A>: ignore OrgKdeKwinShadow);

impl<A: App + 'static> wayland_client::Dispatch<WpFractionalScaleV1, ()> for Runtime<A> {
    fn event(state: &mut Self, _: &WpFractionalScaleV1, event: wp_fractional_scale_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        // the scale the desktop wants, in 120ths
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            let s = scale as f32 / 120.0;
            if state.frac != Some(s) {
                state.frac = Some(s);
                state.schedule();
            }
        }
    }
}
delegate_output!(@<A: App + 'static> Runtime<A>);
delegate_shm!(@<A: App + 'static> Runtime<A>);
delegate_seat!(@<A: App + 'static> Runtime<A>);
delegate_data_device!(@<A: App + 'static> Runtime<A>);
delegate_keyboard!(@<A: App + 'static> Runtime<A>);
delegate_pointer!(@<A: App + 'static> Runtime<A>);
delegate_xdg_shell!(@<A: App + 'static> Runtime<A>);
delegate_xdg_window!(@<A: App + 'static> Runtime<A>);
smithay_client_toolkit::delegate_layer!(@<A: App + 'static> Runtime<A>);

impl<A: App + 'static> LayerShellHandler for Runtime<A> {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, over: &LayerSurface) {
        if let Some(id) = self.dialog_of(over.wl_surface()) {
            self.dismiss_dialog(id);
        }
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, over: &LayerSurface, _: LayerSurfaceConfigure, _: u32) {
        if let Some(id) = self.dialog_of(over.wl_surface()) {
            self.dialog_configured(id);
        }
    }
}
delegate_registry!(@<A: App + 'static> Runtime<A>);

/// Open the window and run until it is closed. Panics when there is no Wayland display.
pub fn run<A: App + 'static>(config: Config, app: A) {
    crate::mem::tame_allocator();
    let conn = Connection::connect_to_env().expect("no Wayland display (WAYLAND_DISPLAY)");
    let (globals, event_queue) = registry_queue_init(&conn).unwrap();
    let qh = event_queue.handle();
    let mut event_loop: EventLoop<Runtime<A>> = EventLoop::try_new().unwrap();
    let loop_handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue).insert(loop_handle.clone()).unwrap();

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let subcompositor = globals.bind::<WlSubcompositor, _, _>(&qh, 1..=1, ()).ok();
    let viewporter_global = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
    let xdg_shell = XdgShell::bind(&globals, &qh).expect("xdg_shell");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let data_device_manager = DataDeviceManagerState::bind(&globals, &qh).expect("wl_data_device_manager");
    let (paste_out, paste_in) = channel::<String>();
    let (drop_out, drop_in) = channel::<(Vec<std::path::PathBuf>, String, Option<[f32; 2]>)>();
    let surface = compositor.create_surface(&qh);
    // the compositor draws the frame, so the program only paints its content
    let decorations = match config.decorations {
        Decorations::Server => WindowDecorations::RequestServer,
        Decorations::Client => WindowDecorations::RequestClient,
        Decorations::None => WindowDecorations::None,
    };
    let window = xdg_shell.create_window(surface, decorations, &qh);
    // a desktop that speaks the fractional scale lets the program draw for exactly that
    let viewport = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok().map(|v| v.get_viewport(window.wl_surface(), &qh, ()));
    let fractional_manager = globals.bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ()).ok();
    let fractional = fractional_manager.as_ref().map(|m| m.get_fractional_scale(window.wl_surface(), &qh, ()));
    window.set_title(config.title.clone());
    window.set_app_id(config.app_id.clone());
    window.set_min_size(Some(config.min_size));
    if !config.resizable {
        window.set_min_size(Some(config.size));
        window.set_max_size(Some(config.size));
    }
    window.commit();

    let look = Appearance::load();
    crate::i18n::set_language(&look.language);
    let (width, height) = config.size;
    let pool = SlotPool::new((width * height * 4) as usize, &shm).expect("shm pool");
    let mut rt = Runtime {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        shm,
        pool,
        window,
        qh: qh.clone(),
        loop_handle: loop_handle.clone(),
        width,
        height,
        scale: 1,
        frac: None,
        viewport,
        _fractional: fractional,
        configured: false,
        dirty: false,
        frame_pending: false,
        frame_sent: std::time::Instant::now(),
        keyboard: None,
        pointer: None,
        shape_manager: smithay_client_toolkit::seat::pointer::cursor_shape::CursorShapeManager::bind(&globals, &qh).ok(),
        shape_device: None,
        enter_serial: 0,
        shown_cursor: None,
        mods: Modifiers::default(),
        state: State::default(),
        gfx: Gfx::new(),
        frame: Frame::default(),
        host: Host { appearance: look, fixed: !config.resizable, gpu_layer: cfg!(feature = "gpu") && subcompositor.is_some(), ..Host::default() },
        app,
        seat: None,
        serial: 0,
        look_stamp: Appearance::stamp(),
        client_frame: config.decorations == Decorations::Client,
        squared: false,
        shadow: globals.bind::<OrgKdeKwinShadowManager, _, _>(&qh, 1..=2, ()).ok().map(WindowShadow::new),
        data_device_manager,
        data_device: None,
        copy_source: None,
        drag_source: None,
        drag_offers: Vec::new(),
        drag_icon: None,
        clip_text: String::new(),
        clip_png: Vec::new(),
        input_serial: 0,
        paste_out,
        paste_in,
        drop_out,
        drop_in,
        perf: Perf { on: std::env::var_os("CHEBRIUM_PERF").is_some(), ..Default::default() },
        buffers: Vec::new(),
        trim_wanted: false,
        trim_armed: false,
        look_watched: false,
        menu: None,
        conn,
        wl_compositor: compositor.wl_compositor().clone(),
        subcompositor,
        viewporter: viewporter_global,
        under: None,
        foreign: ForeignLayer::new(DmabufState::new(&globals, &qh)),
        compositor_state: compositor,
        xdg_shell,
        layer_shell: LayerShell::bind(&globals, &qh).ok(),
        fractional_manager,
        app_id: config.app_id.clone(),
        dialogs: Vec::new(),
        pointer_on_dialog: None,
        keys_on_dialog: None,
    };
    // what the compositor takes: said by itself before version 4, asked for from then on
    let _feedback = match rt.foreign.state.version() {
        Some(v) if v >= 4 => rt.foreign.state.get_default_feedback(&qh).ok(),
        _ => None,
    };
    let (ping, source) = smithay_client_toolkit::reexports::calloop::ping::make_ping().expect("wake-up channel");
    loop_handle
        .insert_source(source, |_, _, rt: &mut Runtime<A>| {
            rt.schedule();
            rt.tick_covered();
            // what another thread brought may show in a dialog too
            rt.schedule_dialogs();
        })
        .expect("wake-up source");
    rt.paste_in.connect(Waker(ping.clone()));
    rt.drop_in.connect(Waker(ping.clone()));
    if !rt.app.menus().is_empty() {
        let waker = Waker(ping.clone());
        rt.menu = crate::appmenu::Client::connect(&config.app_id, move || waker.wake());
    }
    rt.app.start(Waker(ping));
    rt.look_watched = watch_look(&loop_handle);
    while !rt.host.quit {
        if !rt.host.dmabuf && !rt.foreign.state.modifiers().is_empty() && rt.subcompositor.is_some() {
            rt.foreign.formats = rt.foreign.state.modifiers().iter().map(|f| (f.format, f.modifier)).collect();
            rt.dmabuf_known();
        }
        // with the appearance file watched, an idle program sleeps until something happens; otherwise it looks at the
        // file four times a second
        let timeout = if rt.look_watched { None } else { Some(Duration::from_millis(250)) };
        if event_loop.dispatch(timeout, &mut rt).is_err() {
            break;
        }
        if !rt.look_watched {
            rt.follow_look();
        }
    }
}

/// Watch the folder of the shell's appearance file with inotify, so a new look (or language) is followed the moment
/// it is written instead of by asking the file four times a second. False when it cannot be watched (no folder yet).
fn watch_look<A: App + 'static>(handle: &LoopHandle<'static, Runtime<A>>) -> bool {
    use smithay_client_toolkit::reexports::calloop::generic::Generic;
    use smithay_client_toolkit::reexports::calloop::{Interest, Mode, PostAction};
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    let path = Appearance::path();
    let Some(dir) = path.parent() else { return false };
    let Ok(cdir) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else { return false };
    // SAFETY: plain system calls; the descriptor is owned right away and closed on every failure path
    let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if fd < 0 {
        return false;
    }
    // SAFETY: `fd` was just opened and nothing else owns it
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    // the file may be rewritten in place or replaced by a rename: both, and its creation, are seen on the folder
    let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB;
    // SAFETY: a valid descriptor and a NUL-terminated path
    if unsafe { libc::inotify_add_watch(fd.as_raw_fd(), cdir.as_ptr(), mask) } < 0 {
        return false;
    }
    let source = Generic::new(fd, Interest::READ, Mode::Level);
    handle
        .insert_source(source, |_, fd, rt: &mut Runtime<A>| {
            // drain the events: what changed does not matter, the file's stamp is compared
            let mut buf = [0u8; 4096];
            // SAFETY: reading into a buffer of the given length
            while unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
            rt.follow_look();
            Ok(PostAction::Continue)
        })
        .is_ok()
}

#[cfg(test)]
mod layout_tests {
    use super::qwerty_letter;
    #[test]
    fn shortcut_keys_by_place() {
        assert_eq!(qwerty_letter(47), Some('v'));
        assert_eq!(qwerty_letter(46), Some('c'));
        assert_eq!(qwerty_letter(45), Some('x'));
        assert_eq!(qwerty_letter(30), Some('a'));
        assert_eq!(qwerty_letter(44), Some('z'));
        assert_eq!(qwerty_letter(21), Some('y'));
        assert_eq!(qwerty_letter(1), None);
        assert_eq!(qwerty_letter(51), None);
    }
}

/// Make the corners of a premultiplied BGRA picture `w` x `h` see-through outside a rounded rectangle of `radius` px
/// (smooth edge), only inside the `damage` boxes (x0, y0, x1, y1).
pub(crate) fn round_corners(px: &mut [u8], w: usize, h: usize, radius: f32, damage: &[[i32; 4]]) {
    if radius < 1.0 || w == 0 || h == 0 {
        return;
    }
    let ri = (radius.ceil() as usize).min(w / 2).min(h / 2) as i32;
    let (wi, hi) = (w as i32, h as i32);
    // each corner: its square and the centre of its arc
    let corners = [([0, 0], [radius, radius]), ([wi - ri, 0], [w as f32 - radius, radius]), ([0, hi - ri], [radius, h as f32 - radius]), ([wi - ri, hi - ri], [w as f32 - radius, h as f32 - radius])];
    for (at, c) in corners {
        let sq = [at[0], at[1], at[0] + ri, at[1] + ri];
        for d in damage {
            let (x0, y0, x1, y1) = (sq[0].max(d[0]).max(0), sq[1].max(d[1]).max(0), sq[2].min(d[2]).min(wi), sq[3].min(d[3]).min(hi));
            for y in y0..y1 {
                for x in x0..x1 {
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    // only the part beyond the arc's centre (towards the corner) is cut
                    let dx = if c[0] < w as f32 / 2.0 { (c[0] - fx).max(0.0) } else { (fx - c[0]).max(0.0) };
                    let dy = if c[1] < h as f32 / 2.0 { (c[1] - fy).max(0.0) } else { (fy - c[1]).max(0.0) };
                    let cover = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
                    if cover < 1.0 {
                        let i = (y as usize * w + x as usize) * 4;
                        for b in &mut px[i..i + 4] {
                            *b = (*b as f32 * cover).round() as u8;
                        }
                    }
                }
            }
        }
    }
}

/// The tone and strength of a window's edge line: dark on a light desktop, light on a dark one.
pub(crate) fn edge_line(dark: bool) -> (u8, f32) {
    if dark { (255, 0.14) } else { (0, 0.18) }
}

/// A fine line round the inside of a window's edge, so it stands out from what is behind it: grey `tone` at `alpha`,
/// `width` pixels, along the same arcs as `round_corners`. Like it, only what this frame painted is touched, once.
pub(crate) fn outline(px: &mut [u8], w: usize, h: usize, radius: f32, width: f32, tone: u8, alpha: f32, damage: &[[i32; 4]]) {
    if w == 0 || h == 0 {
        return;
    }
    let (wi, hi) = (w as i32, h as i32);
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let radius = radius.clamp(0.0, hw.min(hh));
    // how far in from a side the line can be, a corner's arc included
    let reach = (radius.max(width) + 1.0).ceil() as i32;
    for (k, d) in damage.iter().enumerate() {
        for y in d[1].max(0)..d[3].min(hi) {
            let near = y < reach || y >= hi - reach;
            let (x0, x1) = (d[0].max(0), d[2].min(wi));
            // the whole row near the top and bottom, else only its two ends
            let spans = if near { [(x0, x1), (0, 0)] } else { [(x0, x1.min(reach)), (x0.max(wi - reach).max(reach), x1)] };
            for (from, to) in spans {
                for x in from..to {
                    if damage[..k].iter().any(|e| x >= e[0] && x < e[2] && y >= e[1] && y < e[3]) {
                        continue;
                    }
                    // signed distance to the window's rounded edge (negative inside)
                    let q = [(x as f32 + 0.5 - hw).abs() - hw + radius, (y as f32 + 0.5 - hh).abs() - hh + radius];
                    let dist = q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0) - radius;
                    let a = alpha * ((0.5 - dist).clamp(0.0, 1.0) - (0.5 - dist - width).clamp(0.0, 1.0));
                    if a <= 0.0 {
                        continue;
                    }
                    let i = (y as usize * w + x as usize) * 4;
                    for c in 0..3 {
                        px[i + c] = (tone as f32 * a + px[i + c] as f32 * (1.0 - a) + 0.5) as u8;
                    }
                    px[i + 3] = (255.0 * a + px[i + 3] as f32 * (1.0 - a) + 0.5) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod corner_tests {
    #[test]
    fn the_outline_goes_round_the_edge_once() {
        let (w, h) = (40usize, 30usize);
        let mut px = vec![0u8; w * h * 4];
        let all = [[0, 0, w as i32, h as i32], [0, 0, 20, 20]];
        super::outline(&mut px, w, h, 8.0, 1.0, 0, 0.5, &all);
        let a = |x: usize, y: usize| px[(y * w + x) * 4 + 3];
        // every side, the same strength even where two damaged boxes lie over each other
        assert_eq!([a(0, 15), a(39, 15), a(20, 0), a(20, 29), a(0, 12)], [128; 5]);
        assert_eq!([a(1, 15), a(20, 15), a(0, 0)], [0; 3]);
    }

    #[test]
    fn corners_are_cut_once_and_the_middle_is_kept() {
        let (w, h) = (40usize, 30usize);
        let mut px = vec![255u8; w * h * 4];
        let all = [[0, 0, w as i32, h as i32]];
        super::round_corners(&mut px, w, h, 8.0, &all);
        assert_eq!(px[3], 0, "the very corner is clear");
        assert_eq!(px[((15 * w) + 20) * 4 + 3], 255, "the middle stays");
        let edge = px[((h - 1) * w + w - 1) * 4 + 3];
        assert_eq!(edge, 0);
        // a frame that painted only the middle leaves the corners as they were
        let before = px.clone();
        super::round_corners(&mut px, w, h, 8.0, &[[10, 10, 20, 20]]);
        assert_eq!(px, before);
    }
}
