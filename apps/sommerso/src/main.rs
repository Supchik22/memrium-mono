//! Sommerso: a picture and icon editor that began as an icon composer. An icon of your applications (a Papirus one, say) is opened as a stack of layers on a
//! plate. Every layer and group has its colour, opacity and blend mode, its glass (shadow, frosting, bending,
//! translucency, edge light) and its place; the plate has a shape and colours; and there is a look for a dark theme and a
//! single-colour one. Documents are saved in the `.memicon` format (`memrium_core::icondoc`); "Build icon theme" writes them as
//! an icon theme that every program can use. Drawing is `memrium_core::iconrender`.
//!
//!   sommerso [icon-name | file]            a document, a picture or an Apple `.icon` folder opens as a document of its own
//!   sommerso --export <in> <out> [pixels]    writes a picture without a window
//!   sommerso --convert <folder> <to>         old documents in the new format, with a report of how alike they look

mod convert;
mod crop;
mod documents;
mod drawing;
mod editing;
mod files;
mod inspector;
mod menus;
mod picker;
mod preview;
mod rows;
mod sidebar;
mod stage;
mod vector;
mod view;
#[cfg(test)]
mod tests;

use memrium_core::adjust::{histogram, Adjust, Histogram};
use files::{Export, Format, Home};
use inspector::*;
use preview::*;
use stage::*;

use memrium_core::iconrender::{Part, Stop};
use chebrium::app::{self, App, Config, Decorations, DialogSpec, Host, KeyEvent, Keysym, Modifiers, PointerEvt, PointerKind};
use chebrium::appmenu::{Item, Menu};
use chebrium::chrome;
use chebrium::design;
use chebrium::draw::Align;
use chebrium::filedialog::{Asked, FileDialog};
use chebrium::form::Form;
use chebrium::input::{Key, KeyMods};
use chebrium::picture::Pic;
use chebrium::popmenu::{self, PopMenu};
use chebrium::ui::{inside, Cursor, Ui};
use chebrium::widgets::{self, fit};
use memrium_core::apps::{self, IconIndex};
use memrium_core::colour::{hsv_to_rgb, parse_hex, rgb_to_hsv, to_hex};
use memrium_core::icondoc::{Canvas, IconContext, self, Patchable, Appearance, Background, Base, Blend, Drop, FillKind, Blobs, Glass, GlassMode, Gradient, IconDoc, Kind, Props, ShadowKind, Shape};
use memrium_core::iconrender::{self, import_svg, load_tune, GlassTune, Renderer, SvgOp, GLASS_PRESETS};
use memrium_core::solid::{self, Form as Shape3, Material, Solid};
use memrium_core::wallpapers;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, Sender},
    Arc,
};

const DOCS: &[&str] = &["*.sommerso", "*.memicon"];
const EXPORT_DIALOG: u32 = 1;
const EXPORT_SIZE: (u32, u32) = (440, 270);
const LEFT_W: f32 = 270.0;
const RIGHT_W: f32 = 370.0;
/// the row along the top: the menus, the name of the document and what is done with it
const TOP_H: f32 = 52.0;
const ROW_H: f32 = 30.0;
/// size of the picture of the icon in the middle
const BIG: u32 = 320;
const SOURCE_THEME: &str = "Papirus";
/// The photo the stage starts on.
const PREFERRED_WALLPAPER: &str = "Scarlet Tree";

/// What the answer of a file dialog is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Open,
    Place,
    SaveAs,
    Export,
}

struct Entry {
    name: String,
    icon: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sel {
    Background,
    Node(u32),
}

#[derive(Clone, Copy, PartialEq)]
enum PickTarget {
    BgTop,
    BgBottom,
    LayerFill,
    GradFrom,
    GradTo,
    GradBlob(usize),
    IconTint,
    SolidColour,
    /// the colour of object `i` held in the picked 3D object
    HeldColour(usize),
    Vec(vector::Target),
}

/// The colour picker popup: a square for saturation and value, a hue bar, a hex field and an eyedropper.
struct Picker {
    target: PickTarget,
    hsv: [f32; 3],
    hex: String,
    /// what is being dragged: 1 the square, 2 the hue bar
    drag: u8,
    /// the next click on the picture takes its colour
    eyedrop: bool,
    /// where on the window the swatch that opened it was
    anchor_y: f32,
    /// opened in this very frame: the click that opened it must not close it again
    fresh: bool,
    /// the hex field has the keyboard, and its whole text is selected (typing replaces it)
    focus: bool,
    selected: bool,
    /// the colour the document was last given: opening the picker changes nothing until the colour does
    applied: [f32; 3],
}

/// The icon drawn by the worker thread.
struct Job {
    version: u64,
    look: Appearance,
    doc: IconDoc,
    flat: bool,
    n: u32,
    /// physical pixels per logical pixel, for the small copies
    px: f32,
    tune: GlassTune,
    backdrop: Option<Arc<image::RgbaImage>>,
    /// the grid: what is behind each of the six looks
    behind: Vec<Arc<image::RgbaImage>>,
    /// the tinted look is drawn in the colour of the icon
    by_icon: bool,
    /// all six looks at the size of the overview, not the one look being edited
    grid: bool,
    /// 3D objects drawn roughly: something is being dragged
    draft: bool,
    /// the small copies under the icon are wanted (not in the vector editor, which shows none)
    small: bool,
    /// only this part of a picture that has parts (then `n` and what is behind mean nothing)
    part: Option<Part>,
}

enum Done {
    One { version: u64, look: Appearance, part: Option<Part>, img: image::RgbaImage, big: Arc<Pic>, small: Vec<(u32, image::RgbaImage)> },
    Grid { version: u64, imgs: Vec<(GridLook, image::RgbaImage)> },
    /// the colours of a picture counted
    Counted { version: u64, look: Appearance, bins: Arc<Histogram> },
}

/// the sizes of the small copies under the icon on the stage, in logical pixels
const SMALL: [u32; 7] = [128, 96, 64, 48, 32, 24, 16];

/// The overview shows the looks in this order: the light ones above, the dark ones below.
/// A look in the overview: the look, and whether the tinted one takes the colour of the icon (not the shell's accent).
type GridLook = (Appearance, bool);

/// One of the looks side by side, drawn.
type GridPic = (GridLook, Arc<Pic>);

/// What a list of icons was searched for: the text, the list (0 or 1), whether all of it is read, how long it is, and the
/// names of the saved documents.
type FoundFor = (String, usize, bool, usize, Vec<String>);
const GRID_ORDER: [GridLook; 7] = [(Appearance::Default, false), (Appearance::ClearLight, false), (Appearance::TintedLight, false), (Appearance::TintedLight, true), (Appearance::Dark, false), (Appearance::ClearDark, false), (Appearance::TintedDark, false)];

/// the size of an icon in the overview
const GRID_N: u32 = 180;
/// the icons of the strip of looks along the bottom of the stage, and the height it takes with its labels
const STRIP_N: f32 = 64.0;
const STRIP_H: f32 = STRIP_N + 30.0;

/// The room beside a picture on the stage that the toolbox takes, and above it the looks and the hint.
const STAGE_SIDE: f32 = 76.0;
const STAGE_TOP: f32 = 96.0;

/// The picture of the icon on the stage and its smaller copies.
struct Shown {
    version: u64,
    look: Appearance,
    img: image::RgbaImage,
    big: Arc<Pic>,
    small: Vec<(u32, Arc<Pic>)>,
    /// the part that was asked for, and the part of the square (its side is 1) this is
    part: Option<Part>,
    covers: [f32; 4],
}

enum Msg {
    Progress(usize, usize),
    Done(Result<iconrender::Built, String>),
}

struct Build {
    rx: Receiver<Msg>,
    cancel: Arc<AtomicBool>,
    done: usize,
    total: usize,
}

/// The spray of water: how wide it is (a part of the icon), how large its drops are and how many a second. `on` while it
/// is in hand.
#[derive(Clone, Copy)]
struct Spray {
    on: bool,
    wide: f32,
    size: f32,
    flow: f32,
    seed: u32,
    /// drops due that are not whole yet, and where the pointer was a frame ago
    due: f32,
    last: Option<[f32; 2]>,
}

impl Default for Spray {
    fn default() -> Spray {
        Spray { on: false, wide: 0.16, size: 0.45, flow: 0.4, seed: 0x9e37_79b9, due: 0.0, last: None }
    }
}

impl Spray {
    fn next(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }
}

/// Moving or scaling the selected layer on the icon.
struct CanvasDrag {
    id: u32,
    scale: bool,
    /// where the pointer was when it began, and the layer's settings then
    from: [f32; 2],
    props: Props,
    /// the other picked layers, which move and scale along
    others: Vec<(u32, Props)>,
    /// a 3D object is turned, not moved: how it was turned when the drag began (turn, tilt)
    turn: Option<[f32; 2]>,
}

/// A layer being dragged in the list.
struct Drag {
    id: u32,
    from: [f32; 2],
    /// the pointer has moved far enough for it to be a drag and not a click
    active: bool,
}

struct Row {
    id: u32,
    depth: usize,
    name: String,
    group: bool,
    open: bool,
    shown: bool,
    /// a 3D object that holds others: it folds as a group does
    holds: bool,
    /// a row of an object held in the 3D object of layer `id`: which one
    inner: Option<usize>,
}

struct Composer {
    entries: Vec<Entry>,
    query: String,
    /// 0 the layers of the icon, 1 the applications to pick from
    left_tab: usize,
    /// the Icons tab lists 0 the installed applications, 1 every icon of the pack
    icon_set: usize,
    /// every icon of the pack, listed on first use
    all: Option<(Vec<Entry>, IconIndex)>,
    /// the name of a new icon is being asked for
    naming: bool,
    /// the PNG of an icon with no vector picture, shown faintly under the drawing to trace
    stencil: Option<Arc<Pic>>,
    new_name: String,
    list_scroll: f32,
    tree_scroll: f32,
    insp_scroll: f32,
    index: IconIndex,
    sources: HashMap<String, Option<Arc<Pic>>>,
    /// the whole list of the icon's linked names is shown
    links_all: bool,
    doc: Option<IconDoc>,
    sel: Option<Sel>,
    /// further layers picked with Shift or Ctrl, besides the one in `sel`
    also: Vec<u32>,
    collapsed: HashSet<u32>,
    look: Appearance,
    /// the tinted (light) look is drawn in the colour of each icon
    by_icon: bool,
    backdrop: usize,
    /// where the documents that are not of the icon library are saved, by their names (see `Home`)
    homes: HashMap<String, Home>,
    /// a file dialog that is open, and what its answer is for
    asked: Option<(Asked, Ask)>,
    /// the Export window is open; what is chosen in it
    exporting: bool,
    /// the room the stage has for a picture that is no icon
    room: [f32; 2],
    /// the frame of the picture is being chosen
    crop: Option<crop::Crop>,
    export: Export,
    /// what the thread that writes the pictures says when it is done
    exported: Option<Receiver<String>>,
    undo: Vec<IconDoc>,
    redo: Vec<IconDoc>,
    /// the document as it was when the pointer went down: what Undo goes back to if the press changed something
    pending: Option<IconDoc>,
    /// a 3D object is being turned or changed by a drag: it is drawn roughly until the pointer is up
    drafting: bool,
    /// an object held in a 3D object is picked (the layer, which one): its own settings are shown, not the layer's
    inner: Option<(u32, usize)>,
    /// a model being read from a file the user chose
    model_rx: Option<Receiver<Result<(String, Solid), String>>>,
    /// draws on this thread: layer pictures for the list, hit tests, outlines
    drawer: Renderer,
    /// gives up the careful picture being drawn, when the object is taken again
    stop: Stop,
    jobs: Option<Sender<Job>>,
    results: Option<Receiver<Done>>,
    /// grows with every change of the document
    version: u64,
    sent: Option<(u64, Appearance, bool, Option<Part>)>,
    shown: Option<Shown>,
    /// the histogram, and of what it is
    counted: Option<(u64, Appearance, Arc<Histogram>)>,
    outline: Option<(u32, u64, Appearance, Option<Part>, Arc<Pic>)>,
    thumbs: HashMap<u32, (u64, Arc<Pic>)>,
    picker: Option<Picker>,
    /// the blob of a gradient the inspector edits
    blob_sel: usize,
    big_rect: [f32; 4],
    rows: Vec<(u32, [f32; 4])>,
    drag: Option<Drag>,
    /// 0 the icon being edited, 1 all six looks side by side
    view: usize,
    grid: Option<(u64, Vec<GridPic>)>,
    grid_sent: Option<u64>,
    /// the flat version is shown: very plain glass
    flat: bool,
    /// the global strength of all glass
    tune: GlassTune,
    /// the wallpapers to try the icon on: the list, the one shown and its picture
    walls: Vec<(String, std::path::PathBuf)>,
    wall: usize,
    wall_pic: Option<(usize, Arc<Pic>, f32)>,
    wall_img: Option<Arc<image::RgbaImage>>,
    /// the part of the wallpaper the stage shows, its corners round: for which wallpaper and which stage
    wall_stage: Option<((usize, [i32; 4]), Arc<Pic>)>,
    /// where the stage is
    stage: [f32; 4],
    /// the note last shown over the stage, and since when
    noted: Option<(String, std::time::Instant)>,
    /// the whole window
    win: [f32; 4],
    dial_drag: bool,
    grid_behind: Option<Vec<Arc<image::RgbaImage>>>,
    grid_key: Option<(usize, [i32; 4], [i32; 4])>,
    /// where the backdrop of the icon was cut from: the wallpaper, the icon's place and the stage
    backdrop_key: Option<(usize, [i32; 4], [i32; 4])>,
    behind: Option<Arc<image::RgbaImage>>,
    /// the window with the glass sliders: shown, where its top left is, and where it was grabbed
    glass_panel: bool,
    glass_pos: [f32; 2],
    glass_scroll: f32,
    glass_height: f32,
    glass_grab: Option<[f32; 2]>,
    /// the `.icon` folders of Apple's Icon Composer found on the Desktop and in Downloads
    apple_icons: Vec<std::path::PathBuf>,
    /// how big the icon is on the stage (1 is `BIG` pixels)
    zoom: f32,
    /// where a picture is moved to, and the part of it that is drawn
    at: view::View,
    /// a drawing tool was in hand in the last frame
    inking: bool,
    /// the picture is bigger than its room: it lies under the controls of the stage
    over: bool,
    /// every change is written into the icon theme at once, and the shell shows it
    live: bool,
    live_busy: Arc<AtomicBool>,
    live_pending: bool,
    /// the icon was saved: written into the theme once nothing has changed for a moment
    live_due: Option<std::time::Instant>,
    /// a change of the glass (it concerns every icon) is written into the theme by itself too
    live_glass: bool,
    live_all_due: Option<std::time::Instant>,
    /// "Reset all icons" was pressed once and waits for a second press
    confirm_reset_all: bool,
    /// the rows of the list of icons, and the search, the list and the saved documents they were found for
    found: Option<(FoundFor, Vec<usize>)>,
    grid_rects: Vec<(GridLook, [f32; 4])>,
    /// physical pixels per logical pixel of the screen
    px_scale: f32,
    cdrag: Option<CanvasDrag>,
    spray: Spray,
    /// the box round the selection on the icon, relative to the icon's top left
    sel_box: Option<[f32; 4]>,
    /// ... as parts of the square, and of which layer, version and look it is
    boxed: Option<((u32, u64, Appearance), Option<[f32; 4]>)>,
    save_due: bool,
    /// `MEMRIUM_ICONS_SPIN` (see `spin`): since when, the frames and the pictures of the icon in them
    spinning: Option<(std::time::Instant, u32, u32)>,
    spun: u64,
    /// the vector editor: its tool is on the stage's toolbox, and it edits the SVG of one layer
    vec: vector::Editor,
    vec_layer: Option<u32>,
    /// the context menu of the canvas (right click): where it is and what is in it
    vec_menu: Option<PopMenu>,
    build: Option<Build>,
    note: String,
    waker: Option<Arc<app::Waker>>,
}

/// The colour of the window under everything.
fn page_color(ui: &Ui<'_>) -> [f32; 3] {
    design::Tonal::new(ui.accent, ui.dark).surface
}

/// ... and of what lies on it: panels, menus, wells.
fn card_color(ui: &Ui<'_>) -> [f32; 3] {
    design::Tonal::new(ui.accent, ui.dark).container
}

fn hash_of(parts: &[&dyn Fn(&mut std::collections::hash_map::DefaultHasher)]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in parts {
        p(&mut h);
    }
    h.finish()
}

impl Composer {
    fn new(first: Option<String>) -> Composer {
        let mut entries: Vec<Entry> = Vec::new();
        for a in apps::scan() {
            if a.icon.is_empty() || a.icon.starts_with('/') || entries.iter().any(|e| e.icon == a.icon) {
                continue;
            }
            entries.push(Entry { name: a.name, icon: a.icon });
        }
        entries.sort_by_key(|e| e.name.to_lowercase());
        let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default());
        let apple_icons = memrium_core::appleicon::find_icons(&[home.join("Desktop"), home.join("Downloads")]);
        let opened_file = first.as_deref().map(std::path::Path::new).filter(|p| p.is_absolute() || p.components().count() > 1 || files::is_document(p) || files::Format::of(p).is_some() || p.exists()).map(|p| p.to_path_buf());
        let first = first.filter(|_| opened_file.is_none()).or_else(|| icondoc::saved_names().into_iter().next()).or_else(|| entries.first().map(|e| e.icon.clone()));
        let mut c = Composer {
            entries,
            query: String::new(),
            left_tab: 0,
            icon_set: 0,
            all: None,
            naming: false,
            stencil: None,
            new_name: String::new(),
            list_scroll: 0.0,
            tree_scroll: 0.0,
            insp_scroll: 0.0,
            index: IconIndex::build_pack(SOURCE_THEME),
            sources: HashMap::new(),
            links_all: false,
            doc: None,
            sel: None,
            also: Vec::new(),
            collapsed: HashSet::new(),
            look: Appearance::Default,
            by_icon: false,
            backdrop: 0,
            homes: HashMap::new(),
            asked: None,
            exporting: false,
            crop: None,
            room: [320.0; 2],
            export: Export::default(),
            exported: None,
            undo: Vec::new(),
            redo: Vec::new(),
            pending: None,
            drafting: false,
            inner: None,
            model_rx: None,
            drawer: Renderer::new(),
            stop: Stop::default(),
            jobs: None,
            results: None,
            version: 0,
            sent: None,
            shown: None,
            counted: None,
            outline: None,
            thumbs: HashMap::new(),
            picker: None,
            blob_sel: 0,
            big_rect: [0.0; 4],
            rows: Vec::new(),
            drag: None,
            view: 0,
            grid: None,
            grid_sent: None,
            flat: false,
            tune: load_tune(),
            walls: Vec::new(),
            wall: 0,
            wall_pic: None,
            zoom: 1.0,
            at: Default::default(),
            inking: false,
            over: false,
            apple_icons,
            glass_panel: false,
            glass_pos: [-1.0, 70.0],
            glass_scroll: 0.0,
            glass_height: 700.0,
            glass_grab: None,
            live: true,
            live_busy: Arc::new(AtomicBool::new(false)),
            live_pending: false,
            live_due: None,
            live_glass: false,
            live_all_due: None,
            confirm_reset_all: false,
            found: None,
            wall_img: None,
            wall_stage: None,
            stage: [0.0; 4],
            noted: None,
            win: [0.0; 4],
            dial_drag: false,
            grid_behind: None,
            grid_key: None,
            backdrop_key: None,
            behind: None,
            grid_rects: Vec::new(),
            px_scale: 1.0,
            cdrag: None,
            spray: Spray::default(),
            sel_box: None,
            boxed: None,
            save_due: false,
            spinning: std::env::var_os("MEMRIUM_ICONS_SPIN").map(|_| (std::time::Instant::now(), 0, 0)),
            spun: 0,
            vec: vector::Editor::new(),
            vec_layer: None,
            vec_menu: None,
            build: None,
            note: String::new(),
            waker: None,
        };
        if let Some(name) = first {
            c.open(&name);
        }
        if let Some(p) = opened_file {
            c.open_file(&p);
        }
        c
    }

    // --------------------------------------------------------------------------------------------------- files

    // ------------------------------------------------------------------------------------------------ the document

    // ------------------------------------------------------------------------------------------ the vector editor

    // ------------------------------------------------------------------------------------------------ drawing the icon

    // ------------------------------------------------------------------------------------------------ the left panel

    // ------------------------------------------------------------------------------------------------ more to do with an icon

    // ------------------------------------------------------------------------------------------------ the middle

    // ------------------------------------------------------------------------------------------------ the inspector

    // ------------------------------------------------------------------------------------------------ the colour picker

    // ------------------------------------------------------------------------------------------------ the bottom bar
}

impl App for Composer {
    fn menus(&self) -> Vec<Menu> {
        self.bar_menus()
    }

    fn menu_action(&mut self, id: u32, host: &mut Host) {
        self.bar_action(id, host);
    }

    fn start(&mut self, waker: app::Waker) {
        let waker = Arc::new(waker);
        // the icon is drawn on a thread of its own, so that a slider never waits for it
        let (job_tx, job_rx) = channel::<Job>();
        let (done_tx, done_rx) = channel::<Done>();
        let wake = waker.clone();
        let stop = self.stop.clone();
        std::thread::spawn(move || {
            let mut renderer = Renderer::new();
            // (the preview's careful pictures are given up when the object is taken again)
            renderer.stop = Some(stop.clone());
            // (one picture at a time, waited for: its passes take all the cores)
            renderer.all_cores = true;
            // the pictures drawn while an object turns are as careful as the time allows: on the processor about 30 a
            // second, on the dedicated card 60 (see `Rough`). On the processor, when there is time to spare first at full size, then with all the bounces and
            // a jittered ray, then with all the rays (the final picture); when they come too slow, fewer rays first, then
            // smaller (shown stretched to the stage: soft while it turns, sharp once it is let go)
            let mut rough_scale = 1.0f32;
            let mut rough_samples = 0u32;
            let mut rough_card = false;
            // (the time of the rough pictures, an average of the last few: one slow picture, the processor busy with
            // something else for a moment, does not make the next ones rough)
            let mut rough_ms = 0.0f32;
            let mut rough_seen = 0u32;
            // (the last rough picture was as careful as the final one: once let go, there is nothing more to draw)
            let mut rough_full = false;
            // requests that arrived while the six looks were being drawn
            let mut carry: Vec<Job> = Vec::new();
            // the picture whose colours were counted last (moved about it has the same ones)
            let mut counted = None;
            loop {
                let first = if carry.is_empty() {
                    match job_rx.recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    }
                } else {
                    carry.remove(0)
                };
                // only the newest request of each kind is worth drawing
                let (mut one, mut grid) = (None, None);
                for job in std::iter::once(first).chain(carry.drain(..)).chain(job_rx.try_iter()) {
                    if job.grid {
                        grid = Some(job);
                    } else {
                        one = Some(job);
                    }
                }
                if let Some(job) = one {
                    renderer.flat = job.flat;
                    renderer.tune = job.tune;
                    renderer.tint = iconrender::tint();
                    renderer.backdrop = job.backdrop;
                    renderer.tint_by_icon = job.by_icon;
                    renderer.draft = job.draft;
                    if let Some(img) = job.part.and_then(|p| renderer.render_part(&job.doc, job.look, p)) {
                        if done_tx.send(Done::One { version: job.version, look: job.look, part: job.part, big: pic_of(&img), img, small: Vec::new() }).is_err() {
                            break;
                        }
                        wake.wake();
                    } else {
                    let begun = stop.count();
                    // a careful picture of 3D objects takes a while: a quick one (a ray a pixel) is shown first
                    let traced = job.doc.layers().iter().any(|l| matches!(&l.kind, Kind::Layer(l) if Solid::is(&l.svg)));
                    if !job.draft && traced && !rough_full {
                        renderer.quick = true;
                        let img = renderer.render(&job.doc, job.look, job.n);
                        renderer.quick = false;
                        if stop.count() != begun {
                            continue;
                        }
                        if done_tx.send(Done::One { version: job.version, look: job.look, part: None, big: pic_of(&img), img, small: Vec::new() }).is_err() {
                            break;
                        }
                        wake.wake();
                        // (a newer picture asked for: this one is out of date already)
                        if let Ok(next) = job_rx.try_recv() {
                            let newer = !next.grid;
                            carry.push(next);
                            if newer {
                                continue;
                            }
                        }
                    }
                    let n = if job.draft { ((job.n as f32 * rough_scale) as u32).clamp(job.n.min(160), job.n) } else { job.n };
                    // (the card begins with a ray a pixel, see `next_rough`)
                    if renderer.engine().traces_on_card() && !rough_card {
                        (rough_card, rough_samples) = (true, rough_samples.max(1));
                    }
                    renderer.draft_samples = rough_samples;
                    let since = std::time::Instant::now();
                    let img = renderer.render(&job.doc, job.look, n);
                    if job.draft {
                        let card = renderer.engine().traces_on_card();
                        // (the rest of the 16 ms of a frame goes to showing it)
                        let aim: f32 = if card { 11.5 } else { 30.0 };
                        let this = since.elapsed().as_secs_f32() * 1000.0;
                        // (on the card the first two of a new size are slower: what lies under the object is drawn again)
                        let fresh = if card { 3 } else { 1 };
                        rough_ms = if rough_seen < fresh { this } else { rough_ms * 0.6 + this * 0.4 };
                        rough_seen += 1;
                        let ms = rough_ms;
                        let full = Renderer::full_samples(job.n as usize);
                        // (a stage made bigger has fewer rays at the most)
                        rough_samples = rough_samples.min(full);
                        let before = (rough_samples, rough_scale);
                        rough_full = n == job.n && rough_samples >= full;
                        // (how much longer the next step takes, measured: much of a picture is not the rays)
                        let grows = |s: u32| [1.4, 1.5, 1.8].get(s as usize).copied().unwrap_or(2.0);
                        if std::env::var_os("MEMRIUM_ICONS_DRAFT_LOG").is_some() {
                            eprintln!("[icons] turning: {n} of {} px, {} rays a side, {this:.0} ms (on average {ms:.0})", job.n, rough_samples);
                        }
                        if card {
                            (rough_samples, rough_scale) = next_rough(ms, aim, rough_samples, rough_scale, full, grows(rough_samples));
                        } else if ms > aim * 1.25 && rough_samples > 0 {
                            rough_samples -= 1;
                        } else if rough_samples == 0 && (rough_scale < 1.0 || ms > aim) {
                            // (the time goes with the pixels, the square of the side; changed slowly)
                            let want = rough_scale * (aim / ms.max(1.0)).sqrt();
                            rough_scale = (rough_scale * 0.5 + want * 0.5).clamp(0.3, 1.0);
                        } else if rough_samples < full && ms * grows(rough_samples) < aim * 0.95 {
                            rough_samples += 1;
                        }
                        // (each way of drawing is judged by two pictures of its own at least)
                        // (and on the card many more before it is drawn better: going back and forth shows)
                        let better = rough_samples > before.0 || rough_scale > before.1;
                        if rough_seen < if !card { 2 } else if better { 20 } else { 5 } {
                            (rough_samples, rough_scale) = before;
                        } else if (rough_samples, rough_scale) != before {
                            rough_seen = 0;
                        }
                    } else {
                        rough_full = false;
                    }
                    renderer.draft = false;
                    // the small copies are not on the wallpaper, so they are drawn without it
                    renderer.backdrop = None;
                    let small = if job.small && stop.count() == begun { small_copies(&mut renderer, &job.doc, job.look, job.px) } else { Vec::new() };
                    // (given up half done: the object is being turned again, its rough pictures are on the way)
                    if !job.draft && stop.count() != begun {
                        continue;
                    }
                    if done_tx.send(Done::One { version: job.version, look: job.look, part: None, big: pic_of(&img), img, small }).is_err() {
                        break;
                    }
                    wake.wake();
                    }
                    let what = (job.version, job.look, job.by_icon);
                    if job.doc.context == IconContext::Picture && !job.draft && counted != Some(what) {
                        counted = Some(what);
                        renderer.backdrop = None;
                        let bins = preview::counted(&mut renderer, &job.doc, job.look);
                        if done_tx.send(Done::Counted { version: job.version, look: job.look, bins }).is_err() {
                            break;
                        }
                        wake.wake();
                    }
                }
                if let Some(job) = grid {
                    renderer.flat = job.flat;
                    renderer.tune = job.tune;
                    renderer.tint = iconrender::tint();
                    let mut imgs = Vec::new();
                    let mut stale = false;
                    let begun = stop.count();
                    for (k, l) in GRID_ORDER.iter().enumerate() {
                        // a newer request is waiting: the icon on the stage comes first, these looks are out of date anyway
                        if let Ok(next) = job_rx.try_recv() {
                            carry.push(next);
                            stale = true;
                            break;
                        }
                        renderer.backdrop = job.behind.get(k).cloned();
                        renderer.tint_by_icon = l.1;
                        imgs.push((*l, renderer.render(&job.doc, l.0, GRID_N)));
                        if stop.count() != begun {
                            stale = true;
                            break;
                        }
                    }
                    if stale {
                        continue;
                    }
                    if done_tx.send(Done::Grid { version: job.version, imgs }).is_err() {
                        break;
                    }
                    wake.wake();
                }
            }
        });
        self.jobs = Some(job_tx);
        self.results = Some(done_rx);
        self.waker = Some(waker);
    }

    /// The picker takes the keyboard while it is open: typing in its hex field, Ctrl+C / Ctrl+V / Ctrl+A, Enter and Esc.
    /// Without it Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) go through the history.
    fn raw_key(&mut self, event: &KeyEvent, mods: &Modifiers, _serial: u32, host: &mut Host) -> bool {
        if self.confirm_reset_all {
            if event.keysym == Keysym::Escape {
                self.confirm_reset_all = false;
            }
            return true;
        }
        if let Some(c) = self.crop.filter(|c| !c.typing) {
            match event.keysym {
                Keysym::Escape if c.drag.is_some() => self.crop = Some(crop::Crop { drag: None, frame: c.drag.map_or(c.frame, |d| d.2), ..c }),
                Keysym::Escape => self.end_crop(false),
                Keysym::Return | Keysym::KP_Enter => self.end_crop(true),
                _ => return false,
            }
            host.redraw = true;
            return true;
        }
        if self.vec_menu.is_none() && self.spraying().is_some() && event.keysym == Keysym::Escape {
            self.spray.on = false;
            return true;
        }
        if let Some(menu) = self.vec_menu.as_mut() {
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
                menu.key(k);
            }
            host.redraw = true;
            return true;
        }
        if self.glass_panel && event.keysym == Keysym::Escape {
            self.glass_panel = false;
            host.redraw = true;
            return true;
        }
        // the space bar is the hand that moves the picture, while it is down
        if event.keysym == Keysym::space && !mods.ctrl && !self.at.typing && self.picker.is_none() && self.overflows() {
            self.at.space = true;
            host.redraw = true;
            return true;
        }
        // the shortcut letters are the keys, whatever the layout is (Ctrl+Z is the same key on a Ukrainian layout)
        let letter = match event.raw_code {
            44 => Some('z'),
            21 => Some('y'),
            46 => Some('c'),
            47 => Some('v'),
            30 => Some('a'),
            45 => Some('x'),
            24 => Some('o'),
            31 => Some('s'),
            25 => Some('p'),
            18 => Some('e'),
            _ => event.keysym.key_char().map(|c| c.to_ascii_lowercase()),
        };
        if mods.ctrl {
            let zoom = match event.raw_code {
                13 | 78 => Some(30),
                12 | 74 => Some(31),
                11 | 82 => Some(32),
                2 | 79 if self.is_picture() => Some(36),
                _ => None,
            };
            if let Some(id) = zoom {
                self.bar_action(id, host);
                host.redraw = true;
                return true;
            }
            let id = match (letter, mods.shift) {
                (Some('o'), false) => Some(5),
                // (a file is saved as it is worked on: what is left to choose is where)
                (Some('s'), true) => Some(6),
                (Some('s'), false) if self.home() == Home::Draft => Some(6),
                (Some('p'), true) => Some(7),
                (Some('e'), false) => Some(1),
                _ => None,
            };
            if let Some(id) = id {
                self.bar_action(id, host);
                return true;
            }
        }
        let Some(pk) = self.picker.as_mut() else {
            if self.drawing() && !(mods.ctrl && matches!(letter, Some('z') | Some('y'))) {
                let before = self.doc.clone();
                let used = self.vec.key(event.keysym, letter, mods);
                self.vec_clipboard(host);
                if self.vec.dirty {
                    if let Some(d) = before {
                        self.undo.push(d);
                        self.redo.clear();
                    }
                    self.vec_flush();
                }
                host.redraw = true;
                return used;
            }
            // the arrow keys nudge the selected layer
            if let (false, Some(Sel::Node(id))) = (mods.ctrl, self.sel) {
                let step = if mods.shift { 0.02 } else { 0.004 };
                let (dx, dy) = match event.keysym {
                    Keysym::Left => (-step, 0.0),
                    Keysym::Right => (step, 0.0),
                    Keysym::Up => (0.0, -step),
                    Keysym::Down => (0.0, step),
                    _ => (0.0, 0.0),
                };
                if dx != 0.0 || dy != 0.0 {
                    // each nudge is a step of history
                    if let Some(d) = self.doc.clone() {
                        self.undo.push(d);
                        self.redo.clear();
                    }
                    for id in std::iter::once(id).chain(self.also.clone()) {
                        if let Some(mut p) = self.props_of(id) {
                            p.offset = [p.offset[0] + dx, p.offset[1] + dy];
                            self.set_props(id, p);
                        }
                    }
                    return true;
                }
            }
            if mods.ctrl {
                match letter {
                    Some('z') if mods.shift => self.redo_step(),
                    Some('z') => self.undo_step(),
                    Some('y') => self.redo_step(),
                    _ => return false,
                }
                return true;
            }
            return false;
        };
        if mods.ctrl {
            match letter {
                Some('c') | Some('x') => {
                    host.copy = Some(to_hex(hsv_to_rgb(pk.hsv)));
                    return true;
                }
                Some('v') => {
                    host.paste = true;
                    return true;
                }
                Some('a') if pk.focus => {
                    pk.selected = true;
                    return true;
                }
                _ => return pk.focus,
            }
        }
        let edited = match event.keysym {
            Keysym::Escape => {
                if pk.focus {
                    pk.focus = false;
                } else {
                    self.picker = None;
                }
                return true;
            }
            _ if !pk.focus => return false,
            Keysym::Return | Keysym::KP_Enter => {
                pk.focus = false;
                return true;
            }
            Keysym::BackSpace | Keysym::Delete => {
                if pk.selected {
                    pk.hex.clear();
                } else if event.keysym == Keysym::BackSpace {
                    pk.hex.pop();
                }
                pk.selected = false;
                true
            }
            _ => {
                let typed: String = event.utf8.as_deref().unwrap_or("").chars().filter(|c| c.is_ascii_hexdigit() || *c == '#').collect();
                if typed.is_empty() {
                    return true;
                }
                if pk.selected {
                    pk.hex.clear();
                    pk.selected = false;
                }
                for c in typed.chars() {
                    let room = if pk.hex.starts_with('#') { 7 } else { 6 };
                    if pk.hex.len() < room && (c != '#' || pk.hex.is_empty()) {
                        pk.hex.push(c);
                    }
                }
                true
            }
        };
        if edited {
            // the colour follows what is typed as soon as it is a whole code
            if let Some(c) = parse_hex(&pk.hex) {
                pk.hsv = rgb_to_hsv(c);
                self.apply_picker();
            }
        }
        true
    }

    fn raw_key_release(&mut self, event: &KeyEvent, _mods: &Modifiers) {
        if event.keysym == Keysym::space {
            self.at.space = false;
        }
    }

    fn raw_pointer(&mut self, event: &PointerEvt, _mods: &Modifiers, host: &mut Host) -> bool {
        if self.vec_menu.is_none() && !self.confirm_reset_all && self.hand_pointer(event) {
            host.redraw = true;
            return true;
        }
        if !self.drawing() {
            return false;
        }
        // the right button (BTN_RIGHT) opens the menu of the canvas
        if let PointerKind::Press { button: 273, .. } = event.kind {
            if self.vec_menu.is_some() {
                self.vec_menu = None;
                host.redraw = true;
                return true;
            }
            if self.picker.is_none() && self.vec.contains(event.pos) {
                let items = self.vec.context_items(event.pos);
                self.vec_menu = Some(PopMenu::new(event.pos, items));
                host.redraw = true;
                return true;
            }
        }
        false
    }

    /// The text that Ctrl+V (or the paste button) brought: a colour code goes into the picker.
    fn clipboard(&mut self, text: String, host: &mut Host) {
        if self.drawing() && self.picker.is_none() {
            let before = self.doc.clone();
            if self.vec.paste_svg(&text) || self.vec.paste_internal() {
                if let Some(d) = before {
                    self.undo.push(d);
                    self.redo.clear();
                }
                self.vec_flush();
                host.redraw = true;
                return;
            }
        }
        let Some(c) = memrium_core::svgedit::parse_colour(text.split_whitespace().next().unwrap_or("")).or_else(|| parse_hex(text.trim())) else { return };
        if let Some(pk) = self.picker.as_mut() {
            pk.hsv = rgb_to_hsv(c);
            pk.hex = to_hex(c);
            pk.selected = false;
        }
        self.apply_picker();
    }

    fn dropped(&mut self, files: Vec<std::path::PathBuf>, _text: String, host: &mut Host) {
        for f in files {
            // a document is opened, a picture goes into the one that is open
            if files::is_document(&f) || memrium_core::appleicon::is_icon_dir(&f) {
                self.open_file(&f);
            } else {
                self.place_file(&f);
            }
        }
        host.redraw = true;
    }

    fn dialogs(&mut self) -> Vec<DialogSpec> {
        if self.exporting { vec![DialogSpec::new(EXPORT_DIALOG, "Export", EXPORT_SIZE)] } else { Vec::new() }
    }

    fn dialog_closed(&mut self, _id: u32) {
        self.exporting = false;
    }

    fn draw_dialog(&mut self, _id: u32, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        ui.fill([0.0, 0.0, w, h], 0.0, page_color(ui), 1.0);
        let ink = ui.ink;
        ui.text(24.0, 40.0, "Export", 18.0, true, ink, 0.95, Align::Left);
        let e = &mut self.export;
        let mut at = e.format as usize;
        if ui.segmented([24.0, 60.0, w - 48.0, 30.0], &Format::ALL.map(Format::label), &mut at) {
            e.format = Format::ALL[at];
        }
        ui.text(24.0, 112.0, e.format.about(), 12.5, false, ink, 0.6, Align::Left);
        ui.text(24.0, 150.0, "Size", 13.0, false, ink, 0.85, Align::Left);
        if e.format.has_sizes() {
            ui.text(w - 24.0, 150.0, "all, in one file", 13.0, false, ink, 0.5, Align::Right);
        } else {
            let mut at = files::SIZES.iter().position(|s| *s == e.size).unwrap_or(4);
            // (a picture's own size too, when it is none of those)
            let own = self.doc.as_ref().map(files::own_size).filter(|s| !files::SIZES.contains(s));
            let names: Vec<String> = files::SIZES.iter().chain(&own).map(u32::to_string).collect();
            if own == Some(e.size) {
                at = names.len() - 1;
            }
            if ui.segmented([84.0, 131.0, w - 108.0, 28.0], &names.iter().map(String::as_str).collect::<Vec<_>>(), &mut at) {
                e.size = files::SIZES.iter().chain(&own).copied().nth(at).unwrap_or(1024);
            }
        }
        ui.text(24.0, 192.0, "Every look, a file each", 13.0, false, ink, 0.85, Align::Left);
        ui.toggle(w - 24.0 - 46.0, 175.0, &mut e.all_looks);
        let bw = (w - 58.0) / 2.0;
        if ui.button([24.0, h - 52.0, bw, 32.0], "Cancel", false) {
            host.quit = true;
        }
        if ui.button([34.0 + bw, h - 52.0, bw, 32.0], "Export…", true) {
            self.ask_export();
        }
    }

    fn tick(&mut self, host: &mut Host) {
        self.poll_files();
        if let Some(t) = self.live_due {
            if self.drafting {
                self.live_due = Some(std::time::Instant::now());
            } else if t.elapsed() >= std::time::Duration::from_millis(1500) {
                self.live_due = None;
                self.live_write(false);
            }
            host.redraw = true;
        }
        if self.live_pending && !self.live_busy.load(Ordering::Acquire) {
            self.live_write(false);
        }
        if self.live_all_due.is_some_and(|t| t.elapsed() >= std::time::Duration::from_millis(700)) && !self.live_busy.load(Ordering::Acquire) {
            self.live_all_due = None;
            self.live_write(true);
        }
        if self.live_all_due.is_some() {
            host.redraw = true;
        }
        let mut finished = None;
        if let Some(job) = &mut self.build {
            while let Ok(m) = job.rx.try_recv() {
                match m {
                    Msg::Progress(d, t) => {
                        job.done = d;
                        job.total = t;
                    }
                    Msg::Done(r) => finished = Some(r),
                }
            }
            host.redraw = true;
        }
        if let Some(r) = finished {
            self.build = None;
            self.note = match r {
                Ok(b) if !b.failed.is_empty() => {
                    let names: Vec<&str> = b.failed.iter().take(4).map(|f| f.0.as_str()).collect();
                    let more = if b.failed.len() > names.len() { format!(" and {} more", b.failed.len() - names.len()) } else { String::new() };
                    format!("Built, but {} could not be drawn: {}{more}. Their old pictures stay.", b.failed.len(), names.join(", "))
                }
                Ok(b) if !b.changed() => format!("Nothing has changed: all {} pictures are up to date.", b.pictures()),
                Ok(b) => format!("Done: {} pictures drawn, {} were up to date, in {}. Choose Memrium-Icons in Settings → Icons, with shape and plate set to None.", b.drawn, b.kept, iconrender::theme_dir().display()),
                Err(e) if e == "cancelled" => "Cancelled".into(),
                Err(e) => format!("Could not build the theme: {e}"),
            };
        }
        // a picture is on its way: look again when it has arrived
        let waiting = self.sent.is_some_and(|(v, l, _, p)| self.shown.as_ref().is_none_or(|s| s.version != v || s.look != l || s.part != p))
            || self.grid_sent.is_some_and(|v| self.grid.as_ref().is_none_or(|g| g.0 != v));
        if waiting && self.results.is_some() {
            host.redraw = true;
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        if (host.scale - self.px_scale).abs() > 1e-3 && host.scale >= 1.0 {
            self.px_scale = host.scale;
            self.backdrop_key = None;
            self.version += 1;
            self.sent = None;
        }
        // (the settings shown of the clear looks are those of the style chosen here)
        iconrender::set_clear_style(self.tune.clear_style());
        // the tinted looks follow the accent of the theme
        if iconrender::tint() != ui.accent {
            iconrender::set_tint(ui.accent);
            self.drawer.tint = ui.accent;
            self.version += 1;
            self.thumbs.clear();
            self.outline = None;
            self.live_all_due = Some(std::time::Instant::now());
        }
        chrome::resize_borders(ui, host, size);
        let [w, h] = size;
        self.win = [0.0, 0.0, w, h];
        // (a question is being asked: what is under it hears nothing)
        let deaf = self.confirm_reset_all.then(|| ui.hold_input());
        if self.backdrop == 3 {
            self.ensure_wall();
        }
        // the sheet right of the sidebar, a shade deeper under the settings
        let (sheet, solid) = design::paper(ui);
        ui.fill([LEFT_W, 0.0, w - LEFT_W, h], 0.0, sheet, solid);
        ui.fill([w - RIGHT_W, 0.0, RIGHT_W, h], 0.0, ui.ink, if ui.dark { 0.0 } else { 0.035 });
        ui.fill([w - RIGHT_W, TOP_H, 1.0, h - TOP_H], 0.0, ui.ink, 0.08);
        self.spin(host);
        self.poll();
        // the document as it was when this press began, for Undo
        if ui.click {
            self.pending = self.doc.clone();
        }
        // while the picker is open (or the eyedropper is on), what is under it takes no clicks
        let panel = self.picker_rect(size);
        let (mouse, click, scroll) = (ui.mouse, ui.click, ui.scroll);
        // an open menu takes the clicks: what is under it waits
        let held = self.vec_menu.is_some().then(|| popmenu::shield(ui));
        let menu_modal = held.is_some();
        let glass_rect = self.glass_panel.then(|| self.glass_rect(self.win));
        let over_glass = glass_rect.is_some_and(|g| inside(mouse, g)) || self.glass_grab.is_some();
        let over_picker = panel.is_some_and(|p| inside(mouse, p)) || menu_modal || over_glass;
        let pick_mode = self.picker.as_ref().is_some_and(|p| p.eyedrop);
        let block = |ui: &mut Ui<'_>, on: bool| {
            if on {
                ui.mouse = [-1000.0; 2];
                ui.click = false;
                ui.scroll = 0.0;
            } else {
                ui.mouse = mouse;
                ui.click = click;
                ui.scroll = scroll;
            }
        };
        block(ui, over_picker || pick_mode);
        // (the frame is chosen first: the layers wait)
        block(ui, over_picker || pick_mode || self.crop.is_some());
        self.draw_left(ui, [8.0, 8.0, LEFT_W - 16.0, h - 16.0]);
        block(ui, over_picker || pick_mode);
        {
            // the settings of the layer, or of the shapes drawn in it: one panel, two tabs
            let right = [w - RIGHT_W, TOP_H, RIGHT_W, h - TOP_H];
            let layer_picked = matches!(self.sel, Some(Sel::Node(id)) if self.doc.as_ref().and_then(|d| d.find(id)).is_some_and(|n| matches!(n.kind, Kind::Layer(_))));
            let tabs = (layer_picked || self.drawing()) && self.crop.is_none();
            let below = if tabs { [right[0], right[1] + 44.0, right[2], right[3] - 44.0] } else { right };
            if self.crop.is_some() {
                self.draw_crop_page(ui, below);
            } else if self.drawing() {
                self.draw_vec_inspector(ui, below);
            } else {
                self.draw_inspector(ui, below);
            }
            if tabs {
                let mut tab = usize::from(self.drawing());
                if ui.segmented([right[0] + 20.0, right[1] + 10.0, right[2] - 40.0, 28.0], &["Layer", "Shapes"], &mut tab) {
                    if tab == 1 {
                        self.start_drawing(vector::Tool::Select);
                    } else {
                        self.vec.set_tool(vector::Tool::Layer);
                    }
                }
            }
        }
        block(ui, over_picker);
        self.draw_stage(ui, [LEFT_W, TOP_H, w - LEFT_W - RIGHT_W, h - TOP_H]);
        block(ui, over_picker || pick_mode);
        let used = self.draw_header(ui, [LEFT_W, 0.0, w - LEFT_W, TOP_H], host);
        self.draw_note(ui, host);
        block(ui, false);
        if self.glass_panel {
            self.draw_glass_panel(ui);
        }
        if let Some(panel) = self.picker_rect(size) {
            self.draw_picker(ui, panel, host);
        }
        // the window's own buttons, and the bare part of the top row that carries it about
        chrome::integrated(ui, host, size, TOP_H, used || over_picker || pick_mode);
        if let Some(held) = held {
            self.draw_vec_menu(ui, held, size, host);
        }
        // a press that changed the document is one step of history
        if !ui.held && self.spinning.is_none() {
            // the drag is over: the 3D objects are drawn properly
            if self.drafting {
                self.drafting = false;
                self.version += 1;
            }
            if let Some(before) = self.pending.take() {
                if self.doc.as_ref().is_some_and(|d| *d != before) {
                    self.undo.push(before);
                    if self.undo.len() > 100 {
                        self.undo.remove(0);
                    }
                    self.redo.clear();
                }
            }
            // saved once the pointer is up, so that dragging a slider writes the file once
            self.flush();
        }
        if let Some(d) = deaf {
            ui.release_input(d);
            let message = format!("The {} documents of the icon library are deleted, and the theme made of them. This cannot be undone.", icondoc::saved_names().len());
            match design::confirm(ui, self.win, "Reset all icons?", &message, "Reset all") {
                Some(true) => self.reset_all(),
                Some(false) => self.confirm_reset_all = false,
                None => {}
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match args.first().map(String::as_str) {
        Some("--export") => Some(files::export_command(&args[1..])),
        Some("--convert") => Some(convert::command(&args[1..])),
        _ => None,
    };
    if let Some(done) = command {
        if let Err(e) = done {
            eprintln!("sommerso: {e}");
            std::process::exit(1);
        }
        return;
    }
    let first = std::env::args().nth(1);
    // `--draw`: straight into the vector editor, on a new drawing
    let draw_only = first.as_deref() == Some("--draw");
    let mut composer = Composer::new(if draw_only { None } else { first });
    if draw_only {
        composer.start_drawing(vector::Tool::Rect);
    }
    // the photo behind everything, as the glass is seen best over a picture
    composer.backdrop = 3;
    if std::env::var_os("MEMRIUM_ICONS_DEMO").is_some() {
        composer.sel = None;
        composer.start_drawing(vector::Tool::Select);
        composer.vec.demo();
        composer.vec_flush();
    }
    app::run(Config::new("Sommerso", "sommerso").size(1280, 760).min_size(1240, 600).decorations(Decorations::Client), composer);
}
