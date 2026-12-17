//! The Settings window, drawn by the shell (immediate mode): templates, accent, glass, wallpaper,
//! layout, window style and icons. Every control edits the live `Theme`; the caller applies and saves it.

use chebrium::design::TabPill;
use chebrium::spring::Spring;
use crate::files::Key;
use crate::renderer::{Align, Label, Panel, PanelDraw};
use chebrium::form::Form;
use chebrium::style::Style;
use chebrium::layout::{self, Node};
use chebrium::ui::{State, Ui};
use crate::widget::{self, BarConfig, BarShape, BarSurface, OptKind, WidgetSpec};
use crate::theme::{self, GlassMode, MenubarKind, DecoKind, Edge, IconShape, Layout, Plate, Theme, TileMode, WallKind, WallpaperSpec};

/// Size of the Settings window's client area.
pub const WIN_W: f32 = 900.0;
pub const WIN_H: f32 = 760.0;
pub const SIDEBAR: f32 = 84.0;
/// Height of the top row that holds the window buttons when the shell draws Settings without a title bar.
pub const TOOLBAR_H: f32 = 48.0;
/// The strip along the top of the page that moves the window in that look (the page scrolls under it).
const PAGE_BAR: f32 = 30.0;

#[path = "settings_general.rs"]
mod general;
#[path = "settings_more.rs"]
mod more;
#[path = "settings_phone.rs"]
mod phone;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    General,
    Themes,
    Displays,
    Appearance,
    Glass,
    Panels,
    Wallpaper,
    Layout,
    Windows,
    Animations,
    Keys,
    Mouse,
    Touchpad,
    Cursor,
    Icons,
    About,
    Notifications,
    Osd,
    DateTime,
    Sound,
    Network,
    Power,
    Programs,
    Privacy,
    Phone,
    Controls,
    Tiling,
    MenuBar,
    Desktop,
}

const PAGES: [(Page, &str, &str); 29] = [
    (Page::General, "General", "settings"),
    (Page::Themes, "Templates", "layers"),
    (Page::Displays, "Displays", "monitor"),
    (Page::Appearance, "Appearance", "layout-grid"),
    (Page::Glass, "Glass", "droplet"),
    (Page::Panels, "Panels", "panel-top"),
    (Page::Wallpaper, "Wallpaper", "image"),
    (Page::Layout, "Dock", "layout-panel-left"),
    (Page::Windows, "Windows", "app-window"),
    (Page::Animations, "Animations", "audio-waveform"),
    (Page::Keys, "Keyboard", "keyboard"),
    (Page::Mouse, "Mouse", "mouse-pointer"),
    (Page::Touchpad, "Touchpad", "tablet"),
    (Page::Cursor, "Cursor", "move"),
    (Page::Icons, "Icons", "shapes"),
    (Page::About, "About", "info"),
    (Page::Notifications, "Notifications", "bell"),
    (Page::Osd, "Indicator", "volume-2"),
    (Page::DateTime, "Date & Time", "clock"),
    (Page::Sound, "Sound", "volume-2"),
    (Page::Network, "Network", "wifi"),
    (Page::Power, "Power & Battery", "battery-full"),
    (Page::Programs, "Programs", "app-window"),
    (Page::Privacy, "Privacy", "shield-check"),
    (Page::Phone, "Phone", "smartphone"),
    (Page::Controls, "Controls", "sliders-horizontal"),
    (Page::Tiling, "Tiling", "layout-grid"),
    (Page::MenuBar, "Menu Bar", "panel-top"),
    (Page::Desktop, "Desktop", "monitor"),
];

/// A row of the sidebar: its name, the page whose icon it wears, and the pages behind it with their names on the tabs.
struct Entry {
    name: &'static str,
    face: Page,
    tabs: &'static [(Page, &'static str)],
}

const fn entry(name: &'static str, face: Page, tabs: &'static [(Page, &'static str)]) -> Entry {
    Entry { name, face, tabs }
}

/// The sidebar: what belongs together is one row with tabs.
const SIDE: &[(&str, &[Entry])] = &[
    ("LOOK", &[
        entry("Appearance", Page::Appearance, &[(Page::Themes, "Templates"), (Page::Appearance, "Colours"), (Page::Controls, "Controls"), (Page::Glass, "Glass"), (Page::Icons, "Icons"), (Page::Programs, "Programs")]),
        entry("Desktop", Page::Wallpaper, &[(Page::Wallpaper, "Wallpaper"), (Page::Desktop, "Desktop")]),
    ]),
    ("DESKTOP", &[
        entry("Dock & Panels", Page::Panels, &[(Page::Layout, "Dock"), (Page::MenuBar, "Menu Bar"), (Page::Panels, "Panels")]),
        entry("Windows", Page::Windows, &[(Page::Windows, "Windows"), (Page::Tiling, "Tiling"), (Page::Animations, "Animations")]),
        entry("Notifications", Page::Notifications, &[(Page::Notifications, "Notifications"), (Page::Osd, "Indicator")]),
    ]),
    ("DEVICES", &[
        entry("Displays", Page::Displays, &[(Page::Displays, "Displays")]),
        entry("Sound", Page::Sound, &[(Page::Sound, "Sound")]),
        entry("Network", Page::Network, &[(Page::Network, "Network")]),
        entry("Power & Battery", Page::Power, &[(Page::Power, "Power & Battery")]),
        entry("Keyboard & Mouse", Page::Mouse, &[(Page::Keys, "Keyboard"), (Page::Mouse, "Mouse"), (Page::Touchpad, "Touchpad"), (Page::Cursor, "Cursor")]),
        entry("Phone", Page::Phone, &[(Page::Phone, "Phone")]),
    ]),
    ("SYSTEM", &[
        entry("Privacy", Page::Privacy, &[(Page::Privacy, "Privacy")]),
        entry("Date & Time", Page::DateTime, &[(Page::DateTime, "Date & Time")]),
        entry("General", Page::General, &[(Page::General, "General"), (Page::About, "About")]),
    ]),
];

/// The sign of a page on its tab.
fn tab_icon(page: Page) -> &'static str {
    match page {
        Page::Appearance => "palette",
        _ => PAGES.iter().find(|e| e.0 == page).map_or("settings", |e| e.2),
    }
}

fn entry_of(page: Page) -> Option<&'static Entry> {
    SIDE.iter().flat_map(|c| c.1).find(|e| e.tabs.iter().any(|t| t.0 == page))
}

/// The name a page goes by: on its tab.
fn page_label(page: Page) -> &'static str {
    entry_of(page).and_then(|e| e.tabs.iter().find(|t| t.0 == page)).map_or("", |t| t.1)
}

/// Pages that have to do with what is on `page`, offered as links under it (not the ones on its own tabs).
fn related(page: Page) -> &'static [Page] {
    use Page::*;
    match page {
        Themes => &[Wallpaper, Layout],
        MenuBar => &[Panels, DateTime],
        Desktop => &[Icons, Layout],
        Appearance => &[Wallpaper],
        Controls => &[Animations, Windows],
        Glass => &[Animations, Power],
        Icons => &[Wallpaper],
        Programs => &[Windows],
        Layout => &[Desktop, Tiling],
        Panels => &[Tiling, DateTime],
        Windows => &[Controls, Keys],
        Tiling => &[Keys, Panels],
        Animations => &[Glass, Power],
        Notifications => &[Sound, Privacy, Phone],
        Osd => &[Sound, Keys],
        Displays => &[Power, Wallpaper],
        Sound => &[Notifications, Osd],
        Network => &[Phone, Privacy],
        Power => &[Displays, Animations],
        Keys => &[Tiling],
        Mouse | Touchpad => &[Windows],
        Cursor => &[Appearance, Icons],
        Phone => &[Notifications, Network],
        Privacy => &[Notifications, Network],
        DateTime => &[MenuBar, Panels],
        General => &[Keys, Privacy],
        About | Wallpaper => &[],
    }
}

/// A page's icon in our icon pack: the icon System Settings has for the same thing, or the nearest for the shell's own
/// pages. Without the pack the sidebar draws the glyph of `PAGES`.
fn page_icon(page: Page) -> &'static str {
    match page {
        Page::Themes => "preferences-desktop-theme-global",
        Page::Appearance => "preferences-desktop-color",
        Page::Glass => "lighttable",
        Page::Wallpaper => "preferences-desktop-wallpaper",
        Page::Icons => "preferences-desktop-icons",
        Page::Programs => "preferences-desktop-theme-applications",
        Page::Layout => "preferences-desktop-virtual",
        Page::Panels => "preferences-desktop-plasma-theme",
        Page::Notifications => "preferences-desktop-notification-bell",
        Page::Osd => "preferences-desktop",
        Page::DateTime => "preferences-system-time",
        Page::Windows => "preferences-system-windows",
        Page::Animations => "preferences-desktop-animations",
        Page::Displays => "preferences-desktop-display",
        Page::Sound => "preferences-desktop-sound",
        Page::Network => "preferences-system-network",
        Page::Power => "preferences-system-power",
        Page::Mouse => "preferences-desktop-mouse",
        Page::Touchpad => "preferences-desktop-touchpad",
        Page::Cursor => "preferences-desktop-cursors",
        Page::Keys => "preferences-desktop-keyboard",
        Page::Privacy => "preferences-security",
        Page::Phone => "phone",
        Page::General => "applications-system",
        Page::About => "ktip",
        Page::Controls => "preferences-desktop-theme",
        Page::Tiling => "preferences-desktop-virtual",
        Page::MenuBar => "preferences-desktop-plasma-theme",
        Page::Desktop => "preferences-desktop-virtual",
    }
}

/// The colour a settings page has when the accent is several: blue for the look of things, and its own for the rest.
fn page_tone(page: Page) -> chebrium::style::Tone {
    use chebrium::style::Tone::*;
    match page {
        Page::Themes => Special,
        Page::Appearance => Primary,
        Page::Glass => Info,
        Page::Wallpaper => Success,
        Page::Icons => Warning,
        Page::Layout => Indigo,
        Page::Panels => Primary,
        Page::Windows => Primary,
        Page::Animations => Pink,
        Page::Notifications => Danger,
        Page::Osd => Info,
        Page::DateTime => Warning,
        Page::Sound => Pink,
        Page::Network => Primary,
        Page::Power => Success,
        Page::Programs => Indigo,
        Page::Privacy => Success,
        Page::Phone => Info,
        Page::General => Grey,
        Page::Displays => Info,
        Page::Mouse => Grey,
        Page::Touchpad => Grey,
        Page::Cursor => Grey,
        Page::Keys => Grey,
        Page::About => Grey,
        Page::Controls => Primary,
        Page::Tiling => Indigo,
        Page::MenuBar => Primary,
        Page::Desktop => Indigo,
    }
}

/// A wallpaper choice shown in the grid.
pub struct WallItem {
    pub name: String,
    pub spec: WallpaperSpec,
    /// thumbnail in the app-icon atlas (images)
    pub cell: Option<u32>,
    /// preview colours for live wallpapers
    pub colors: Option<([f32; 3], [f32; 3])>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    /// delete the index of search by meaning (Privacy)
    ForgetSearchIndex,
    /// some theme field changed
    ThemeChanged,
    /// switch to a built-in or user template (by id); drops per-field overrides
    Preset(String),
    Wallpaper(WallpaperSpec),
    /// the shell's language was chosen ("auto" or a code)
    SetLanguage(String),
    /// keep the current look as a template with this name
    SaveTemplate(String),
    /// take a theme file (path) into the templates
    ImportTemplate(String),
    /// set the screens up again with the display preferences
    ApplyDisplays,
    /// a command for the machine (volume, Wi-Fi, power profile)
    Sys(crate::sysctl::Cmd),
    /// show a notification, to see how they look
    TestNotification,
    /// show the volume indicator, to see how it looks
    TestOsd,
    /// play a gesture's reaction on the desktop without the camera ("like", "dislike", "peace")
    TestGesture(&'static str),
    Close,
}

pub struct SettingsCtx<'a> {
    pub screen: [f32; 2],
    pub theme: &'a mut Theme,
    pub presets: &'a [(String, String)],
    /// id of the template the theme is based on
    pub preset_id: &'a str,
    pub walls: &'a [WallItem],
    /// the language setting ("auto" or a code)
    pub language: &'a str,
    /// an accent colour taken from the wallpaper, once it is loaded
    pub wall_accent: Option<[f32; 3]>,
    /// everything in the config that is not the theme (shortcuts, idle times, screenshots); a changed copy is saved
    pub cfg: &'a mut crate::theme::Config,
    /// the connected monitors (empty when the shell runs inside a window)
    pub monitors: &'a [crate::display::MonitorInfo],
    /// the client area (the window can be maximised)
    pub size: [f32; 2],
    /// a few applications' icons in the app-icon atlas (cell, name), for the Icons page's preview
    pub icons: &'a [(u32, String)],
    /// the machine's state: volume, Wi-Fi, battery, power profile
    pub sys: &'a crate::sysctl::SysInfo,
    /// the cell of an installed program's icon in the app-icon atlas, by app id, once it is loaded
    pub app_icon: &'a dyn Fn(&str) -> Option<u32>,
    /// the app ids whose icons a page showed without having them: the shell loads them for the next frame
    pub want_icons: &'a mut Vec<String>,
    /// the names of the icons of the icon pack in use (for a widget's icon picker); empty until the index is built
    pub icon_names: &'a [String],
    /// what the gesture service says about the camera ("" while it is off)
    pub camera_status: &'a str,
    /// how far search by meaning got ("Indexing 120 of 900 new files"), for the Privacy page
    pub search_status: &'a str,
}

pub struct Settings {
    pub open: bool,
    page: Page,
    /// pointer, drag, text editing and animations (Chebrium)
    ui: State,
    /// first visible row of the wallpaper grid
    wall_row: usize,
    /// the sidebar's search text, and how far its list is scrolled
    query: String,
    side_scroll: Spring,
    /// the sidebar's selection highlight (top edge in list coordinates, so it moves with the list) and, per page, how
    /// selected / hovered its row is (0..1)
    side_hl: Option<Spring>,
    side_t: Vec<[f32; 2]>,
    side_max: f32,
    side_drag: Option<f32>,
    /// the pointer is over the sidebar (the wheel scrolls it instead of the page)
    over_side: bool,
    /// how far the page is scrolled (it glides), and the most it can be
    scroll: Spring,
    max_scroll: f32,
    /// the scroll bar's thumb is being dragged: where in the thumb it was taken
    sb_drag: Option<f32>,
    /// Glass page: 0 = windows & menus, then one entry per glass panel
    glass_target: usize,
    /// the backdrop of the Glass page's sample (`GLASS_BACKS`)
    glass_back: usize,
    panels: PanelsState,
    /// the tabs over the page
    tabs: TabPill,
    /// the search is open in place of a page
    searching: bool,
    /// the search has just been opened: its field takes the typing
    search_fresh: u8,
    /// the name of the rail item under the pointer, and the height it is at
    side_hint: Option<(f32, String)>,
    /// the custom accent colour editor is open
    accent_open: bool,
    /// what the last "take from the GTK theme" found
    gtk_note: String,
    anim_page: Option<Page>,
    /// where the rail's highlight is (it glides to the chosen item) and whether it is still on its way
    rail: chebrium::glide::Highlight,
    rail_moving: bool,
    /// Displays page: the monitor being edited
    display_sel: usize,
    /// Themes page: the name to save under and the file to import
    share: (String, String),
    /// the accent colour as hue / saturation / value while it is being edited (a grey has no hue to remember)
    accent_hsv: Option<[f32; 3]>,
    /// Programs page: the rules per program (`app-rules.toml`) and the name being typed for a new one
    rules: crate::apprules::Rules,
    programs: more::ProgramsState,
    /// Phone page: the choices about the phone's programs
    phone: crate::phonerules::Page,
    /// glass samples of the Glass page: they must be drawn in the shell layer, above the window, to refract the
    /// backdrop the page paints. (panels, labels)
    pub preview_shell: (Vec<Panel>, Vec<Label>),
    /// The window has no title bar of its own: the room the window buttons take at the left and at the right of its
    /// top row (set by the shell before `draw`). None = a separate title bar.
    pub chrome: Option<[f32; 2]>,
    /// the page tabs are in the title row, beside the window buttons
    title_tabs: bool,
    /// the window's corner radius in that look (its content follows the rounded shape)
    pub corner: f32,
    /// the bare strips along the top that move the window in that look (see `drag_at`)
    drag: Vec<[f32; 4]>,
}

/// What the Panels page has selected.
#[derive(Default)]
struct PanelsState {
    panel: usize,
    /// the panel whose deleting waits for a yes
    ask_delete: Option<usize>,
    /// (zone, index) of the selected widget
    sel: Option<(usize, usize)>,
    /// zone the add-widget picker is open for
    add_zone: Option<usize>,
    /// (zone, index) of the widget the icon picker is open for, the page it is on and what it is filtered by
    pick: Option<(usize, usize)>,
    pick_page: usize,
    pick_q: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { open: false, page: Page::Appearance, ui: State::default(), wall_row: 0, query: String::new(), side_scroll: Spring::new(0.0, 420.0, 1.0), side_hl: None, side_t: Vec::new(), side_max: 0.0, side_drag: None, over_side: false, scroll: Spring::new(0.0, 420.0, 1.0), max_scroll: 0.0, sb_drag: None, glass_target: 0, glass_back: 0, panels: PanelsState::default(), tabs: TabPill::default(), searching: false, search_fresh: 0, side_hint: None, accent_hsv: None, accent_open: false, gtk_note: String::new(), anim_page: None, rail: Default::default(), rail_moving: false, display_sel: 0, share: Default::default(), rules: crate::apprules::Rules::load(), programs: Default::default(), phone: Default::default(), preview_shell: (Vec::new(), Vec::new()), chrome: None, title_tabs: false, corner: 0.0, drag: Vec::new() }
    }
}

impl Settings {
    pub fn visible(&self) -> bool {
        self.open
    }

    /// Index of a page by its name ("glass", "panels", ...).
    /// The pointer shape the last frame's controls asked for (a text beam over a field, a hand over a button).
    pub fn cursor_hint(&self) -> chebrium::ui::Cursor {
        self.ui.cursor
    }

    pub fn page_by_name(name: &str) -> Option<usize> {
        PAGES.iter().position(|(_, n, _)| n.eq_ignore_ascii_case(name))
    }

    /// Open on the Panels page with this widget of this panel selected (Architect mode's "All Settings").
    pub fn open_panel(&mut self, bar: usize, zone: usize, index: usize) {
        self.page = Page::Panels;
        self.panels.panel = bar;
        self.panels.sel = Some((zone, index));
        self.scroll.x = 0.0;
        self.scroll.v = 0.0;
        self.scroll.target = 0.0;
    }

    /// Jump to a page by index (debug / deep links).
    pub fn set_page(&mut self, i: usize) {
        self.page = PAGES[i.min(PAGES.len() - 1)].0;
        if self.page == Page::Phone {
            self.phone = crate::phonerules::Page::load();
        }
    }

    pub fn open(&mut self) {
        self.open = true;
        // the file may have been edited by hand since
        self.rules = crate::apprules::Rules::load();
        self.phone = crate::phonerules::Page::load();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.ui.pointer_up();
    }

    pub fn set_mouse(&mut self, p: [f32; 2]) {
        self.ui.pointer_move(p);
    }

    /// A press at `p` lands on a bare strip along the top of a window without a title bar: it moves the window, as the
    /// title bar would.
    pub fn drag_at(&self, p: [f32; 2]) -> bool {
        self.open && self.chrome.is_some() && !self.on_title_tabs(p) && self.drag.iter().any(|r| p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3])
    }

    /// Whether `p` is on the page tabs standing in the title row.
    pub fn on_title_tabs(&self, p: [f32; 2]) -> bool {
        let r = self.tabs.rect;
        self.title_tabs && p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
    }

    /// A press inside the content area (the compositor has already handled the window chrome).
    pub fn mouse_down(&mut self, p: [f32; 2]) {
        self.ui.pointer_down(p);
    }

    pub fn mouse_up(&mut self) {
        self.ui.pointer_up();
    }

    /// A key press while a text field is being edited. True when it was used.
    pub fn key(&mut self, k: Key, ctrl: bool, alt: bool) -> bool {
        if self.panels.ask_delete.is_some() && matches!(k, Key::Esc) {
            self.panels.ask_delete = None;
            return true;
        }
        self.ui.key(k, chebrium::input::KeyMods { ctrl, alt, shift: false })
    }

    /// Mouse wheel over the content: page through the wallpaper rows.
    pub fn scroll(&mut self, dy: f64) {
        if self.over_side {
            self.side_scroll.target = (self.side_scroll.target + dy as f32 * 2.5).clamp(0.0, self.side_max);
            return;
        }
        if self.page != Page::Wallpaper {
            self.scroll.target = (self.scroll.target + dy as f32 * 2.5).clamp(0.0, self.max_scroll);
            return;
        }
        if self.page == Page::Wallpaper {
            if dy > 0.0 {
                self.wall_row += 1;
            } else if dy < 0.0 && self.wall_row > 0 {
                self.wall_row -= 1;
            }
        }
    }

    /// Draw the content for a client area whose top-left is `origin` (world coordinates).
    pub fn draw(&mut self, ctx: &mut SettingsCtx, origin: [f32; 2]) -> (Vec<Panel>, Vec<Label>, Vec<SettingsAction>) {
        // the touchpad test reads the pad only while it is on screen
        crate::touchpad::WANTED.store(self.page == Page::Touchpad, std::sync::atomic::Ordering::Relaxed);
        let mut p = Vec::new();
        let mut l = Vec::new();
        let mut actions = Vec::new();
        if !self.open {
            self.ui.click = false;
            return (p, l, actions);
        }
        let (x, y) = (origin[0], origin[1]);
        let (win_w, win_h) = (ctx.size[0].max(WIN_W * 0.7), ctx.size[1].max(WIN_H * 0.7));

        let dark = ctx.theme.dark;
        let ink = chebrium::design::ink(ctx.theme.accent, dark);
        let accent = ctx.theme.accent;
        // client background: frosted glass, calmer and more opaque than panels so text stays readable
        // (without a title bar the content is the whole window, so it follows the window's rounded corners)
        let corner = if self.chrome.is_some() { self.corner } else { 0.0 };
        let mut bg = ctx.theme.glass.panel(x + win_w / 2.0, y + win_h / 2.0, win_w, win_h, corner);
        bg.fx[0] = bg.fx[0].max(18.0);
        bg.extra[0] = 0.0;
        bg.params[3] = 0.0;
        let op = ctx.theme.window.client_opacity;
        bg.tint = if dark { [0.129, 0.129, 0.129, (op - 0.06).max(0.0)] } else { [0.97, 0.98, 1.0, (op - 0.02).max(0.0)] };
        bg.color2 = [0.0; 4];
        p.push(bg);
        // the page itself is opaque; only the sidebar lets the glass show through
        let page = if dark { [0.12, 0.12, 0.12] } else { [0.97, 0.98, 1.0] };
        let (pw, ph) = (win_w - SIDEBAR, win_h);
        p.push(window_fill([x + SIDEBAR, y, pw, ph], [x, y, win_w, win_h], corner, page, 1.0));

        let mut painter = PanelDraw::new(&mut p, &mut l);
        self.draw_body(&mut painter, ctx, origin, &mut actions);
        (p, l, actions)
    }

    /// Is something of the window still gliding? (A program drawing only when asked wants one more frame while it is.)
    pub fn animating(&mut self) -> bool {
        self.ui.animating() | self.rail_moving | self.tabs.moving() | std::mem::take(&mut self.programs.redraw) | std::mem::take(&mut self.phone.redraw)
    }

    /// The window's content painted with any `Draw` (the Settings program uses this): the rail, the tabs and the page.
    /// What the pages ask for goes into `actions`; the shell's own glass previews are left out.
    pub fn draw_in(&mut self, painter: &mut dyn chebrium::draw::Draw, ctx: &mut SettingsCtx, origin: [f32; 2], actions: &mut Vec<SettingsAction>) {
        crate::touchpad::WANTED.store(self.page == Page::Touchpad, std::sync::atomic::Ordering::Relaxed);
        self.open = true;
        self.draw_body(painter, ctx, origin, actions);
    }

    /// The content of the window, painted with `painter` (the shell's panels, or any other `Draw`); `origin` is the
    /// client area's top-left. Returns nothing: what the pages ask for goes into `actions`.
    fn draw_body(&mut self, painter: &mut dyn chebrium::draw::Draw, ctx: &mut SettingsCtx, origin: [f32; 2], out: &mut Vec<SettingsAction>) {
        let mut actions: Vec<SettingsAction> = Vec::new();
        self.preview_shell = (Vec::new(), Vec::new());
        let mut shell_p: Vec<Panel> = Vec::new();
        let mut shell_l: Vec<Label> = Vec::new();
        let mut glass_prev: Option<(theme::GlassStyle, f32)> = None;
        let mut icon_prev: Option<[f32; 4]> = None;
        let (x, y) = (origin[0], origin[1]);
        let (win_w, win_h) = (ctx.size[0].max(WIN_W * 0.7), ctx.size[1].max(WIN_H * 0.7));
        let dark = ctx.theme.dark;
        let ink = chebrium::design::ink(ctx.theme.accent, dark);
        let accent = ctx.theme.accent;
        chebrium::style::set_danger(ctx.theme.ui.danger);
        let corner = if self.chrome.is_some() { self.corner } else { 0.0 };
        let (pw, ph) = (win_w - SIDEBAR, win_h);
        let _ = (corner, pw, ph);
        // animations run on real time; a page that has just opened shows its controls where they belong at once
        let dt = self.ui.begin_frame();
        if self.anim_page != Some(self.page) {
            self.ui.anims.clear();
            self.anim_page = Some(self.page);
        }
        let mut ui = Ui::new(painter, &mut self.ui, Style::new(dark, accent).with_controls(ctx.theme.ui.controls.to_chebrium()), dt);

        // while a question is on screen, what lies under it does not feel the pointer
        let asked = self.panels.ask_delete.is_some();
        let held = asked.then(|| ui.hold_input());

        // sidebar
        // search: pages whose name or settings match
        // (without a title bar the window buttons sit above it, over the sidebar, as in System Settings)
        let unified = self.chrome.is_some();
        let sf_y = if unified { y + TOOLBAR_H + 2.0 } else { y + 12.0 };
        self.drag.clear();
        if unified {
            let trail = self.chrome.map_or(0.0, |c| c[1]);
            self.drag.push([x, y, SIDEBAR, sf_y - y - 2.0]);
            self.drag.push([x + SIDEBAR, y, (win_w - SIDEBAR - trail).max(0.0), PAGE_BAR]);
        }
        // the sidebar is a rail: a pill of glass with one sign for each place (and a magnifier for the search), floating
        // a little off the window's edge; a name shows beside the sign under the pointer
        let list_top = sf_y + 6.0;
        let list_bot = y + win_h - 12.0;
        self.over_side = ui.mouse[0] >= x && ui.mouse[0] < x + SIDEBAR;
        self.side_scroll.update(dt);
        let side_mark = ui.d.mark();
        // the pages' icons come from our pack whatever pack the programs have: in the look chosen for it, with their plates painted in
        let pack = if ctx.theme.icons.is_own() { ctx.theme.icons.theme_name(dark) } else { theme::OWN_ICON_THEME.to_string() };
        const ITEM: f32 = 38.0;
        const GAP: f32 = 9.0;
        let count: usize = 1 + SIDE.iter().map(|c| c.1.len()).sum::<usize>();
        let rail_h = 16.0 + count as f32 * ITEM + SIDE.len() as f32 * GAP;
        let (rx, rw) = (x + 14.0, SIDEBAR - 28.0);
        let top = list_top - self.side_scroll.x;
        // (the same bed as the tabs' pill: the accent's tonal container)
        ui.bed([rx, top, rw, rail_h], rw / 2.0);
        // (the search first, then each group, set apart by a little room)
        let mut items: Vec<(Option<&'static Entry>, f32)> = vec![(None, 0.0)];
        for (_, entries) in SIDE {
            for (i, e) in entries.iter().enumerate() {
                items.push((Some(e), if i == 0 { GAP } else { 0.0 }));
            }
        }
        let mut cy = top + 8.0;
        let mut hint: Option<(f32, &'static str)> = None;
        // the highlight is one pill that glides to the chosen item (found first, drawn under the icons)
        let mut want_y: Option<f32> = None;
        {
            let mut cy2 = top + 8.0;
            for (entry, gap) in &items {
                cy2 += gap;
                let mid = cy2 + ITEM / 2.0;
                cy2 += ITEM;
                let sel = match entry {
                    None => self.searching,
                    Some(e) => !self.searching && e.tabs.iter().any(|t| t.0 == self.page),
                };
                if sel {
                    want_y = Some(mid);
                }
            }
        }
        // (its own state: opening a page wipes the ui's glides)
        self.rail_moving = self.rail.follow(want_y.map(|wy| [rx + rw / 2.0 - 19.0, wy - 19.0, 38.0, 38.0]), dt, f32::MAX);
        if let Some((r, a)) = self.rail.rect() {
            if a > 0.9 {
                ui.plate(r, 19.0, true, false);
            } else {
                let round = ui.corner(19.0);
                ui.fill(r, round, accent, a);
            }
        }
        for (entry, gap) in items {
            cy += gap;
            let c = [rx + rw / 2.0, cy + ITEM / 2.0];
            let r = [c[0] - 20.0, c[1] - 19.0, 40.0, 38.0];
            cy += ITEM;
            let visible = r[1] >= list_top - 4.0 && r[1] + r[3] <= list_bot + 4.0;
            let hover = visible && ui.hit(r);
            let selected = match entry {
                None => self.searching,
                Some(e) => !self.searching && e.tabs.iter().any(|t| t.0 == self.page),
            };
            if !selected && hover {
                ui.fill([c[0] - 19.0, c[1] - 19.0, 38.0, 38.0], ui.corner(19.0), ink, 0.08);
            }
            match entry {
                None => ui.glyph(c[0], c[1], 18.0, "search", if selected { ui.on_plate() } else { ink }, if selected { 1.0 } else { 0.7 }),
                Some(e) => {
                    let id = format!("page:{pack}:{}", page_icon(e.face));
                    match (ctx.app_icon)(&id) {
                        // (it brings its own plate)
                        Some(cell) => ui.d.image([c[0] - 14.0, c[1] - 14.0, 28.0, 28.0], 0.0, cell),
                        None => {
                            ctx.want_icons.push(id);
                            let icon = PAGES.iter().find(|p| p.0 == e.face).map_or("settings", |p| p.2);
                            ui.glyph(c[0], c[1], 17.0, icon, if selected { ui.on_plate() } else { ink }, if selected { 1.0 } else { 0.7 });
                        }
                    }
                }
            }
            if hover {
                hint = Some((c[1], entry.map_or("Search", |e| e.name)));
                ui.want_cursor(chebrium::ui::Cursor::Pointer);
                if ui.click {
                    match entry {
                        None => {
                            self.searching = !self.searching;
                            // (the field takes the typing a frame later: this click would end it at once)
                            self.search_fresh = if self.searching { 2 } else { 0 };
                        }
                        Some(e) => {
                            self.searching = false;
                            if !selected {
                                self.page = e.tabs[0].0;
                                if self.page == Page::Phone {
                                    // the daemon adds programs as they first send something
                                    self.phone = crate::phonerules::Page::load();
                                }
                                self.scroll.x = 0.0;
                                self.scroll.v = 0.0;
                                self.scroll.target = 0.0;
                            }
                        }
                    }
                }
            }
        }
        self.side_hint = hint.map(|(y, n)| (y, n.to_string()));
        let list_bottom = ui.d.cull(side_mark, list_top - 4.0, list_bot);
        self.side_max = (list_bottom + self.side_scroll.x - list_bot).max(0.0);
        if self.side_scroll.target > self.side_max {
            self.side_scroll.target = self.side_max;
        }
        if self.side_max > 1.0 {
            let track = [x + SIDEBAR - 7.0, list_top, 4.0, list_bot - list_top];
            let frac = (list_bot - list_top) / (list_bot - list_top + self.side_max);
            let th = (track[3] * frac).max(30.0);
            let ty = track[1] + (track[3] - th) * (self.side_scroll.x / self.side_max).clamp(0.0, 1.0);
            let hot = ui.hit([track[0] - 6.0, track[1], track[2] + 10.0, track[3]]);
            if ui.click && hot {
                self.side_drag = Some(if ui.hit([track[0], ty, track[2], th]) { ui.mouse[1] - ty } else { th / 2.0 });
            }
            if !ui.held {
                self.side_drag = None;
            }
            if let Some(off) = self.side_drag {
                let t = ((ui.mouse[1] - off - track[1]) / (track[3] - th).max(1.0)).clamp(0.0, 1.0);
                self.side_scroll.target = t * self.side_max;
                self.side_scroll.x = self.side_scroll.target;
                self.side_scroll.v = 0.0;
            }
            ui.fill([track[0], ty, track[2], th], 2.5, ink, if self.side_drag.is_some() { 0.5 } else if hot { 0.38 } else { 0.24 });
        }
        // divider between the sidebar and the page
        ui.fill([x + SIDEBAR, y + 20.0, 1.0, win_h - 40.0], 0.5, ink, 0.10);

        // the page keeps a readable width: a wide window has empty space on both sides of it
        let avail = win_w - SIDEBAR - 56.0;
        let cw = avail.min(780.0);
        let cx0 = x + SIDEBAR + 28.0 + (avail - cw) / 2.0;
        let scrolls = self.page != Page::Wallpaper;
        self.scroll.update(dt);
        let sy = if scrolls { self.scroll.x } else { 0.0 };
        // (without a title bar the page scrolls under a bare strip that moves the window)
        let (view_top, view_bot) = (if unified { y + PAGE_BAR } else { y }, y + win_h - 4.0);
        let mark = ui.d.mark();
        // (room above the page: a maximized window starts right under the menu bar)
        const PAGE_TOP: f32 = 18.0;
        // a row with several pages has their tabs pinned at the top, and the page starts under them
        let tabs = entry_of(self.page).map(|e| e.tabs).filter(|t| t.len() > 1 && !self.searching);
        let tabs_h = if tabs.is_some() { TabPill::HEIGHT + 10.0 } else { 0.0 };
        // (with no title bar of its own the window takes the tabs into its title row, level with its buttons)
        let in_title = unified && tabs.is_some();
        self.title_tabs = in_title;
        let tabs_y = if in_title { y + (TOOLBAR_H - TabPill::HEIGHT) / 2.0 } else { y + PAGE_TOP + if unified { 8.0 } else { 0.0 } };
        let py = y - sy + if in_title { TOOLBAR_H - 10.0 } else { PAGE_TOP + tabs_h + if unified { 8.0 } else { 0.0 } };
        // the Glass page keeps its title and its sample at the top; only the controls under them scroll
        let rest = if in_title { y + TOOLBAR_H - 10.0 } else { tabs_y + tabs_h };
        let sample = [cx0, rest + 40.0, cw, ((view_bot - view_top) * 0.32).clamp(160.0, 240.0)];
        let page_top = if self.page == Page::Glass { sample[1] + sample[3] + 10.0 } else if in_title { y + TOOLBAR_H } else if tabs.is_some() { tabs_y + TabPill::HEIGHT + 4.0 } else { view_top };
        // what is scrolled under the tabs takes no clicks
        let click = ui.click;
        ui.click = click && (tabs.is_none() || ui.mouse[1] >= page_top);
        let mut search_pick: Option<Page> = None;
        if self.searching {
            let mut q = std::mem::take(&mut self.query);
            if self.search_fresh > 0 {
                // (the frame of the click is already this one)
                self.search_fresh -= 1;
                if self.search_fresh == 0 {
                    ui.begin_edit("settings-search", &q);
                }
            }
            ui.text(cx0, py + 26.0, "Search", 22.0, true, ink, 0.97, Align::Left);
            let sf = [cx0, py + 44.0, cw, 36.0];
            ui.search_field(sf, "settings-search", &mut q, "Type the name of a setting");
            // (what is being typed counts as it is typed, not only once the field is left)
            if let Some(live) = ui.edit_text("settings-search") {
                q = live.to_string();
            }
            self.query = q;
            let needle = self.query.trim().to_lowercase();
            let pack = if ctx.theme.icons.is_own() { ctx.theme.icons.theme_name(dark) } else { theme::OWN_ICON_THEME.to_string() };
            let mut yy = py + 96.0;
            if !needle.is_empty() {
                let mut any = false;
                let finder = chebrium::find::Finder::new(&needle);
                for (pg, name, _) in PAGES.iter().filter(|(pg, name, _)| name.to_lowercase().contains(&needle) || crate::i18n::tr(name).to_lowercase().contains(&needle) || page_keywords(*pg).contains(&needle) || finder.matches(&format!("{} {}", crate::i18n::tr(name), page_keywords(*pg)))) {
                    let Some(e) = entry_of(*pg) else { continue };
                    any = true;
                    let r = [cx0, yy, cw, 46.0];
                    let hov = ui.hit(r) && r[1] >= view_top - 4.0;
                    if hov {
                        ui.fill(r, ui.corner(12.0), ink, 0.07);
                        ui.want_cursor(chebrium::ui::Cursor::Pointer);
                    }
                    let id = format!("page:{pack}:{}", page_icon(e.face));
                    match (ctx.app_icon)(&id) {
                        Some(cell) => ui.d.image([r[0] + 12.0, r[1] + 9.0, 28.0, 28.0], 0.0, cell),
                        None => ctx.want_icons.push(id),
                    }
                    ui.text(r[0] + 54.0, r[1] + 20.0, page_label(*pg), 13.5, true, ink, 0.95, Align::Left);
                    ui.text(r[0] + 54.0, r[1] + 37.0, e.name, 11.5, false, ink, 0.5, Align::Left);
                    if ui.click && hov {
                        search_pick = Some(*pg);
                    }
                    yy += 50.0;
                }
                if !any {
                    ui.text(cx0, yy + 20.0, "No matches", 12.5, false, ink, 0.5, Align::Left);
                }
            }
        } else {
        match self.page {
            Page::General => general::page_general(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions),
            Page::Themes => general::page_themes(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions, &mut self.share),
            Page::Appearance => general::page_appearance(&mut ui, ctx, cx0, py - 26.0, cw, &mut self.accent_hsv, &mut self.accent_open),
            Page::Displays => general::page_displays(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions, &mut self.display_sel),
            Page::Keys => general::page_keys(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Notifications => more::page_notifications(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions),
            Page::Osd => more::page_osd(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions),
            Page::DateTime => more::page_datetime(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Sound => more::page_sound(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions),
            Page::Network => more::page_network(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions),
            Page::Power => more::page_power(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions),
            Page::Privacy => more::page_privacy(&mut ui, ctx, cx0, py - 26.0, cw, &mut actions),
            Page::Programs => more::page_programs(&mut ui, ctx, cx0, py - 26.0, cw, &mut self.rules, &mut self.programs),
            Page::Phone => phone::page_phone(&mut ui, ctx, cx0, py - 26.0, cw, &mut self.phone),
            Page::Mouse => general::page_mouse(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Touchpad => general::page_touchpad(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Cursor => general::page_cursor(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Glass => {
                // rows scrolled under the pinned sample take no clicks
                ui.click = click && ui.mouse[1] >= page_top;
                glass_prev = Some(page_glass(&mut ui, ctx, cx0, page_top - 72.0 - sy, cw, &mut self.glass_target));
            }
            Page::Panels => page_panels(&mut ui, ctx, cx0, py - 26.0, cw, &mut self.panels),
            Page::Wallpaper => {
                let rows = (ctx.walls.len() + 3) / 4;
                self.wall_row = self.wall_row.min(rows.saturating_sub(4));
                page_wallpaper(&mut ui, ctx, cx0, py - 26.0, cw, self.wall_row, &mut actions)
            }
            Page::Layout => page_dock(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::MenuBar => page_menubar(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Desktop => page_desktop(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Windows => page_windows(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Animations => page_animations(&mut ui, ctx, cx0, py - 26.0, cw),
            Page::Icons => icon_prev = Some(page_icons(&mut ui, ctx, cx0, py - 26.0, cw)),
            Page::About => page_about(&mut ui, cx0, py - 26.0),
            Page::Controls => general::page_controls(&mut ui, ctx, cx0, py - 26.0, cw, &mut self.gtk_note),
            Page::Tiling => page_tiling(&mut ui, ctx, cx0, py - 26.0, cw),
        }
        }
        ui.click = click;
        let mut go: Option<Page> = None;
        if let Some(pg) = search_pick {
            go = Some(pg);
            self.searching = false;
        }
        let mut sample_bottom = glass_prev.as_ref().map_or(f32::MIN, |(_, end)| *end);
        if let Some(r) = icon_prev {
            let from = (shell_p.len(), shell_l.len());
            icon_preview(&mut ui, ctx, r, &mut shell_p, &mut shell_l);
            sample_bottom = sample_bottom.max(r[1] + r[3]);
            cut_shell(&mut shell_p, &mut shell_l, from, [x + SIDEBAR, view_top, win_w - SIDEBAR, view_bot - view_top]);
        }
        if scrolls {
            let mut bottom = ui.d.cull(mark, page_top, view_bot).max(sample_bottom);
            // links to what else has to do with this page, after all of it
            let links = if self.searching { &[][..] } else { related(self.page) };
            if !links.is_empty() {
                let ly = bottom + 30.0;
                if ly - 14.0 >= page_top && ly + 8.0 <= view_bot {
                    ui.text(cx0, ly, "See also", 12.0, false, ink, 0.5, Align::Left);
                    let mut lx = cx0 + ui.measure("See also", 12.0, false) + 14.0;
                    for &to in links {
                        let label = page_label(to);
                        let w = ui.measure(label, 12.5, false);
                        let hit = [lx - 4.0, ly - 14.0, w + 8.0, 22.0];
                        let hov = ui.hit(hit);
                        ui.text(lx, ly, label, 12.5, false, accent, 1.0, Align::Left);
                        if hov {
                            ui.fill([lx, ly + 3.5, w, 1.0], 0.0, accent, 1.0);
                            ui.want_cursor(chebrium::ui::Cursor::Pointer);
                            if ui.click {
                                go = Some(to);
                            }
                        }
                        lx += w + 20.0;
                    }
                }
                bottom = ly + 8.0;
            }
            // (drawn after the cut, so it stays whole above the scrolled controls)
            if let Some((style, _)) = &glass_prev {
                ui.text(cx0, rest + 26.0, "Glass", 22.0, true, ink, 0.97, Align::Left);
                ui.segmented([cx0 + cw - 320.0, rest + 6.0, 320.0, 28.0], &GLASS_BACKS, &mut self.glass_back);
                glass_preview(&mut ui, sample, style, ctx.theme.dark, self.glass_back, &mut shell_p, &mut shell_l);
            }
            // how far the page could still go: what hangs below the window now, plus a margin
            self.max_scroll = (bottom + 24.0 - view_bot).max(0.0) + self.scroll.x;
            if self.scroll.target > self.max_scroll {
                self.scroll.target = self.max_scroll;
            }
            if self.max_scroll > 1.0 {
                // the scroll bar: a thumb along the right edge of the window, dragged or clicked
                let track = [x + win_w - 14.0, page_top + 4.0, 8.0, view_bot - page_top - 8.0];
                let frac = (view_bot - page_top) / (view_bot - page_top + self.max_scroll);
                let th = (track[3] * frac).max(36.0);
                let ty = track[1] + (track[3] - th) * (self.scroll.x / self.max_scroll).clamp(0.0, 1.0);
                let thumb = [track[0], ty, track[2], th];
                let hot = ui.hit([track[0] - 6.0, track[1], track[2] + 12.0, track[3]]);
                if ui.click && hot {
                    self.sb_drag = Some(if ui.hit(thumb) { ui.mouse[1] - ty } else { th / 2.0 });
                }
                if !ui.held {
                    self.sb_drag = None;
                }
                if let Some(off) = self.sb_drag {
                    let t = ((ui.mouse[1] - off - track[1]) / (track[3] - th).max(1.0)).clamp(0.0, 1.0);
                    self.scroll.target = t * self.max_scroll;
                    self.scroll.x = self.scroll.target;
                    self.scroll.v = 0.0;
                }
                ui.fill(track, 4.0, ink, if hot { 0.08 } else { 0.0 });
                ui.fill(thumb, 4.0, ink, if self.sb_drag.is_some() { 0.55 } else if hot { 0.42 } else { 0.28 });
            }
        } else {
            self.max_scroll = 0.0;
        }
        // (after the page is cut to what is under them: drawn before, the cut would take them away)
        if let Some(tabs) = tabs {
            let signs: Vec<(&str, &str)> = tabs.iter().map(|t| (tab_icon(t.0), t.1)).collect();
            let open = tabs.iter().position(|t| t.0 == self.page).unwrap_or(0);
            if let Some(i) = self.tabs.draw(&mut ui, [cx0, tabs_y, cw, TabPill::HEIGHT], &signs, open) {
                go = Some(tabs[i].0);
            }
        }
        if let Some((hy, name)) = self.side_hint.clone() {
            chebrium::design::tooltip(&mut ui, [x + SIDEBAR - 12.0, hy], chebrium::design::Side::Right, &name);
        }
        if let Some(h) = held {
            ui.release_input(h);
        }
        if let Some(i) = self.panels.ask_delete {
            // (asked in this very frame: the click that asked is not an answer)
            ui.click &= asked;
            let area = [x, y, win_w, win_h];
            let answer = match ctx.theme.bars.get(i) {
                Some(bar) => chebrium::design::confirm(&mut ui, area, "Delete the panel?", &format!("\u{201c}{}\u{201d} and the widgets on it will be removed. This cannot be undone.", bar.name), "Delete"),
                None => Some(false),
            };
            if let Some(yes) = answer {
                if yes {
                    ctx.theme.bars.remove(i);
                    self.panels.sel = None;
                    ui.changed = true;
                }
                self.panels.ask_delete = None;
            }
        }
        let edit_seen = ui.edit_seen;
        // (choosing a tab changes no setting)
        let changed = ui.changed && go.is_none();
        if changed {
            actions.push(SettingsAction::ThemeChanged);
        }
        self.ui.end_frame(edit_seen);
        if let Some(page) = go {
            self.page = page;
            if page == Page::Phone {
                self.phone = crate::phonerules::Page::load();
            }
            (self.scroll.x, self.scroll.v, self.scroll.target) = (0.0, 0.0, 0.0);
        }
        out.extend(actions);
        self.preview_shell = (shell_p, shell_l);
    }
}

/// Cut what a preview added to the shell layer (from `from` on) to `view`, so it slides under the page's edges like the
/// rest of the page instead of staying whole or vanishing.
fn cut_shell(sp: &mut Vec<Panel>, sl: &mut [Label], from: (usize, usize), view: [f32; 4]) {
    let mut new = sp.split_off(from.0);
    new.retain(|p| p.rect[1] + p.rect[3] > view[1] && p.rect[1] - p.rect[3] < view[1] + view[3]);
    sp.extend(new.into_iter().map(|p| p.cut_to(view)));
    for l in &mut sl[from.1..] {
        l.clip = Some(view);
    }
}

// ---------------------------------------------------------------------------- pages

/// A small live picture of the desktop the current settings produce (shown under the sidebar on every page).
fn theme_preview(ui: &mut Ui, r: [f32; 4], t: &Theme) {
    let (x, y, w, h) = (r[0], r[1], r[2], r[3]);
    let dark = t.dark;
    if dark {
        ui.grad(r, 9.0, [0.20, 0.26, 0.44], [0.05, 0.08, 0.18], 1.0);
    } else {
        ui.grad(r, 9.0, [0.62, 0.82, 0.98], [0.28, 0.52, 0.88], 1.0);
    }
    // a window with the chosen title bar
    let (wx, wy, ww, wh) = (x + w * 0.16, y + h * 0.28, w * 0.52, h * 0.40);
    let rad = (t.window.radius * 0.18).clamp(1.0, 5.0);
    let body = if dark { [0.189, 0.189, 0.189] } else { [0.97, 0.98, 1.0] };
    let bar = if dark { [0.258, 0.258, 0.258] } else { [0.86, 0.89, 0.95] };
    ui.fill([wx, wy, ww, wh], rad, body, 0.96);
    let tb = (t.window.titlebar * 0.14).clamp(5.0, 9.0);
    match t.window.decoration {
        DecoKind::Mac => {
            ui.fill([wx, wy, ww, tb], rad, bar, 0.95);
            for (i, c) in [[1.0, 0.37, 0.34], [1.0, 0.74, 0.18], [0.16, 0.78, 0.25]].iter().enumerate() {
                ui.fill([wx + 3.0 + i as f32 * 5.0, wy + tb / 2.0 - 1.5, 3.0, 3.0], 1.5, *c, 1.0);
            }
        }
        DecoKind::Win11 => {
            ui.fill([wx, wy, ww, tb], rad, bar, 0.95);
            for i in 0..3 {
                ui.fill([wx + ww - 17.0 + i as f32 * 5.5, wy + tb / 2.0 - 1.5, 3.0, 3.0], 0.5, if dark { [0.8; 3] } else { [0.3; 3] }, 0.8);
            }
        }
        DecoKind::Gnome => {
            ui.fill([wx, wy, ww, tb], rad, bar, 0.95);
            for i in 0..3 {
                ui.fill([wx + ww - 18.0 + i as f32 * 5.5 - 5.5, wy + tb / 2.0 - 1.8, 3.6, 3.6], 1.8, if dark { [0.85; 3] } else { [0.3; 3] }, 0.7);
            }
        }
        DecoKind::Aero => {
            ui.grad([wx - 1.0, wy - 1.0, ww + 2.0, tb + 2.0], rad, [0.55, 0.75, 0.96], [0.30, 0.52, 0.82], 0.95);
            ui.fill([wx + ww - 9.0, wy, 8.0, tb - 1.0], 1.5, [0.86, 0.28, 0.22], 1.0);
        }
        DecoKind::Minimal | DecoKind::Strip => {}
        DecoKind::Custom => {
            use theme::{BarMaterial, ButtonColors, ButtonSide};
            let fs = &t.window.frame;
            match fs.bar {
                BarMaterial::Body => {}
                BarMaterial::Tone => ui.fill([wx, wy, ww, tb], rad, bar, 0.95),
                BarMaterial::Accent => ui.fill([wx, wy, ww, tb], rad, t.accent, 0.95),
                BarMaterial::Glass => ui.grad([wx - 1.0, wy - 1.0, ww + 2.0, tb + 2.0], rad, [0.55, 0.75, 0.96], [0.30, 0.52, 0.82], 0.95),
            }
            let step = 5.0 + fs.gap * 0.2;
            for i in 0..3 {
                let bx = if fs.side == ButtonSide::Left { wx + 3.0 + i as f32 * step } else { wx + ww - 4.0 - i as f32 * step - 3.0 };
                let c = match (fs.colors, i) {
                    (ButtonColors::Traffic, 0) => [1.0, 0.37, 0.34],
                    (ButtonColors::Traffic, 1) => [1.0, 0.74, 0.18],
                    (ButtonColors::Traffic, _) => [0.16, 0.78, 0.25],
                    (ButtonColors::Accent, _) => t.accent,
                    (ButtonColors::CloseRed, 0) => [0.86, 0.30, 0.25],
                    _ => if dark { [0.8; 3] } else { [0.3; 3] },
                };
                ui.fill([bx, wy + tb / 2.0 - 1.5, 3.0, 3.0], if fs.shape == theme::ButtonShape::Circle { 1.5 } else { 0.5 }, c, 0.9);
            }
        }
    }
    // content: a selected row in the accent colour and a toggle
    ui.fill([wx + 4.0, wy + tb + 4.0, ww * 0.55, 4.0], 2.0, t.accent, 0.9);
    ui.fill([wx + 4.0, wy + tb + 11.0, ww * 0.38, 3.0], 1.5, if dark { [0.7; 3] } else { [0.5; 3] }, 0.5);
    ui.fill([wx + ww - 14.0, wy + tb + 5.0, 9.0, 5.0], 2.5, t.accent, 1.0);

    for bar in &t.bars {
        bar_preview(ui, r, t, bar);
    }
}

/// One panel of the theme as a tiny picture: its band (or floating pill) and a mark for each widget.
fn bar_preview(ui: &mut Ui, r: [f32; 4], t: &Theme, b: &BarConfig) {
    let (x, y, w, h) = (r[0], r[1], r[2], r[3]);
    let dark = t.dark;
    let glass = if dark { [0.13, 0.13, 0.13] } else { [1.0; 3] };
    let ink = if dark { [0.92; 3] } else { [0.15, 0.18, 0.25] };
    let top = b.edge == Edge::Top;
    // width of each widget's mark, in picture pixels
    // (a Dock in its taskbar style is the row of task buttons)
    let look = |sp: &WidgetSpec| -> String { if sp.kind == "dock" && (sp.num("button_w").unwrap_or(0.0) > 0.0 || sp.bool("labels") == Some(true)) { "tasks".into() } else { sp.kind.clone() } };
    let mark_w = |kind: &str| -> f32 {
        match kind {
            "start" => 11.0,
            "search-box" => 21.0,
            "tasks" => 36.0,
            "tray" => 20.0,
            "clock" => 16.0,
            "title" => 16.0,
            "app-menu" => 28.0,
            "dock" => 0.0,
            "spacer" | "divider" => 4.0,
            _ => 7.0,
        }
    };
    let zones = [&b.left, &b.center, &b.right];
    let zone_w = |z: usize| -> f32 { zones[z].iter().map(|s| mark_w(&look(s))).sum() };
    if b.shape == BarShape::Floating {
        // the Dock: a pill of app icons
        let n = 7.0;
        let s = (t.dock.icon_size / 64.0 * 9.0).clamp(6.0, 12.0);
        let dw = n * (s + 3.0) + 7.0;
        let py = if top { y + 4.0 } else { y + h - s - 9.0 };
        ui.fill([x + (w - dw) / 2.0, py, dw, s + 7.0], (t.dock.radius * 0.25).clamp(3.0, 9.0), glass, 0.45);
        for i in 0..7 {
            ui.fill([x + (w - dw) / 2.0 + 5.0 + i as f32 * (s + 3.0), py + 3.0, s, s], s * 0.25, [0.30 + 0.09 * i as f32, 0.62, 0.95 - 0.09 * i as f32], 0.95);
        }
        return;
    }
    // the band
    let height = b.height.unwrap_or(t.menubar.height);
    let bh = (height * 0.2).clamp(6.0, 13.0);
    let by = if top { y } else { y + h - bh };
    if b.surface == BarSurface::Glass {
        ui.fill([x, by, w, bh], b.radius * 0.2, glass, 0.82);
    } else {
        let mb = b.look.as_ref().unwrap_or(&t.menubar);
        if mb.bar {
            match mb.kind {
                MenubarKind::Glass => ui.fill([x, by, w, bh], 0.0, glass, 0.18 + mb.opacity * 0.8),
                MenubarKind::Solid => ui.fill([x, by, w, bh], 0.0, glass, mb.opacity.max(0.3)),
                MenubarKind::Fade => {
                    for i in 0..5 {
                        let f = 1.0 - i as f32 / 5.0;
                        ui.fill([x, by + i as f32 * bh * 0.5, w, bh * 0.5], 0.0, glass, (0.15 + mb.opacity * 0.7) * f * f);
                    }
                }
                MenubarKind::Clear => {}
            }
        }
    }
    // widget marks, zone by zone
    let starts = [x + 4.0, x + (w - zone_w(1)) / 2.0, x + w - 4.0 - zone_w(2)];
    let cy = by + bh / 2.0;
    for (z, specs) in zones.iter().enumerate() {
        let mut mx = starts[z];
        for sp in specs.iter() {
            let kw = mark_w(&look(sp));
            match look(sp).as_str() {
                "start" => {
                    if sp.str("style") == Some("orb") {
                        ui.fill([mx, cy - 4.0, 8.0, 8.0], 4.0, [0.25, 0.6, 1.0], 1.0);
                    } else {
                        ui.fill([mx, cy - 3.0, 6.0, 6.0], 1.0, t.accent, 1.0);
                    }
                }
                "search-box" => ui.fill([mx, cy - 3.0, 18.0, 6.0], 3.0, ink, 0.18),
                "tasks" => {
                    for i in 0..4 {
                        ui.fill([mx + i as f32 * 9.0, cy - 3.0, 6.0, 6.0], 1.5, [0.30 + 0.12 * i as f32, 0.6, 0.9 - 0.1 * i as f32], 0.95);
                    }
                }
                "tray" => {
                    for i in 0..3 {
                        ui.fill([mx + i as f32 * 6.0, cy - 1.5, 3.0, 3.0], 1.5, ink, 0.6);
                    }
                }
                "clock" => ui.fill([mx, cy - 1.0, 14.0, 2.0], 1.0, ink, 0.6),
                "title" | "app-menu" => ui.fill([mx, cy - 1.0, kw - 3.0, 2.0], 1.0, ink, 0.6),
                "spacer" | "divider" | "dock" => {}
                _ => ui.fill([mx + 1.0, cy - 1.5, 3.0, 3.0], 1.5, ink, 0.7),
            }
            mx += kw;
        }
    }
}

fn mini_preview(ui: &mut Ui, r: [f32; 4], preset: &str) {
    // sky background
    ui.grad(r, 8.0, [0.62, 0.82, 0.98], [0.30, 0.55, 0.88], 1.0);
    let (x, y, w, h) = (r[0], r[1], r[2], r[3]);
    // a little window
    ui.fill([x + w * 0.20, y + h * 0.22, w * 0.46, h * 0.40], 3.0, [1.0; 3], 0.92);
    ui.fill([x + w * 0.20, y + h * 0.22, w * 0.46, h * 0.08], 3.0, [0.8, 0.84, 0.92], 0.9);
    match preset {
        "windows11" => {
            ui.fill([x, y + h - 10.0, w, 10.0], 0.0, [0.96, 0.97, 0.99], 0.92);
            for i in 0..5 {
                ui.fill([x + w * 0.5 - 28.0 + i as f32 * 12.0, y + h - 8.0, 7.0, 6.0], 2.0, if i == 0 { [0.0, 0.47, 0.84] } else { [0.4, 0.45, 0.55] }, 0.9);
            }
        }
        "plasma" => {
            // a dark full-width panel: the menu button (lit), the desktops, tasks, the tray
            ui.fill([x, y + h - 10.0, w, 10.0], 0.0, [0.12, 0.14, 0.16], 0.96);
            ui.fill([x + 2.0, y + h - 9.0, 8.0, 8.0], 2.0, [0.24, 0.68, 0.91], 0.95);
            for i in 0..4 {
                ui.fill([x + 14.0 + i as f32 * 10.0, y + h - 8.0, 7.0, 6.0], 1.5, [0.8, 0.84, 0.9], if i == 1 { 0.9 } else { 0.5 });
            }
            ui.fill([x + w - 16.0, y + h - 8.0, 12.0, 6.0], 1.5, [0.8, 0.84, 0.9], 0.5);
        }
        "tiling" => {
            // one thin bar with the desktops, and the screen shared out among the windows
            ui.fill(r, 8.0, [0.10, 0.11, 0.14], 1.0);
            for i in 0..4 {
                ui.fill([x + 4.0 + i as f32 * 8.0, y + 3.0, 6.0, 5.0], 1.5, if i == 0 { [0.23, 0.55, 1.0] } else { [0.6, 0.65, 0.75] }, if i == 0 { 1.0 } else { 0.5 });
            }
            let (top, tall) = (y + 11.0, h - 15.0);
            let left = w * 0.5 - 6.0;
            ui.fill([x + 4.0, top, left, tall], 3.0, [0.23, 0.55, 1.0], 1.0);
            ui.fill([x + 5.0, top + 1.0, left - 2.0, tall - 2.0], 2.0, [0.19, 0.21, 0.26], 1.0);
            let (rx, rw) = (x + 8.0 + left, w - left - 12.0);
            ui.fill([rx, top, rw, tall / 2.0 - 2.0], 3.0, [0.19, 0.21, 0.26], 1.0);
            ui.fill([rx, top + tall / 2.0 + 2.0, rw, tall / 2.0 - 2.0], 3.0, [0.19, 0.21, 0.26], 1.0);
        }
        "unity" => {
            // the panel on top and the Launcher down the left side
            ui.fill([x, y, w, 7.0], 0.0, [0.17, 0.04, 0.12], 0.95);
            ui.fill([x, y + 7.0, 13.0, h - 7.0], 0.0, [0.20, 0.05, 0.15], 0.85);
            for i in 0..4 {
                ui.fill([x + 3.0, y + 11.0 + i as f32 * 10.0, 7.0, 7.0], 2.0, [0.91, 0.33 + 0.1 * i as f32, 0.13 + 0.15 * i as f32], 0.95);
            }
        }
        "windows7" => {
            ui.grad([x, y + h - 11.0, w, 11.0], 0.0, [0.45, 0.65, 0.92], [0.18, 0.36, 0.65], 0.95);
            ui.fill([x + 2.0, y + h - 10.0, 9.0, 9.0], 4.5, [0.25, 0.6, 1.0], 1.0);
            for i in 0..4 {
                ui.fill([x + 16.0 + i as f32 * 11.0, y + h - 9.0, 8.0, 7.0], 1.5, [1.0; 3], 0.55);
            }
        }
        _ => {
            ui.fill([x, y, w, 6.0], 0.0, [1.0; 3], 0.30);
            ui.fill([x + w * 0.5 - 30.0, y + h - 15.0, 60.0, 11.0], 5.5, [1.0; 3], 0.5);
            for i in 0..5 {
                ui.fill([x + w * 0.5 - 24.0 + i as f32 * 10.0, y + h - 14.0, 8.0, 8.0], 2.5, [0.3 + 0.1 * i as f32, 0.6, 0.95 - 0.1 * i as f32], 0.95);
            }
        }
    }
}

/// Pick any accent colour: hue, saturation and brightness sliders whose tracks show the result, a field for a hex code,
/// and (when the wallpaper has been looked at) a button that takes the colour from it.
fn accent_custom(ui: &mut Ui, ctx: &mut SettingsCtx, hsv: &mut Option<[f32; 3]>, x: f32, y: f32, cw: f32) {
    use theme::{from_hex, hsv_to_rgb, rgb_to_hsv, to_hex};
    // keep the hue of a grey, and follow the colour when a swatch or the wallpaper changed it from outside
    let mut cur = match *hsv {
        Some(h) if {
            let rgb = hsv_to_rgb(h[0], h[1], h[2]);
            (0..3).all(|i| (rgb[i] - ctx.theme.accent[i]).abs() < 0.004)
        } => h,
        _ => rgb_to_hsv(ctx.theme.accent),
    };
    ui.row(x, y, "Custom colour");
    // the colour now, and its hex code
    let now = hsv_to_rgb(cur[0], cur[1], cur[2]);
    ui.fill([x + 150.0, y - 13.0, 26.0, 26.0], 13.0, now, 1.0);
    let mut hex = to_hex(now);
    if ui.text_field([x + 186.0, y - 13.0, 104.0, 26.0], "accent-hex", &mut hex) {
        if let Some(c) = from_hex(&hex) {
            ctx.theme.accent = c;
            cur = rgb_to_hsv(c);
        }
    }
    {
        let r = [x + cw - 190.0 - 168.0, y - 12.0, 158.0, 24.0];
        ui.text(r[0], r[1] + 16.0, "Follow wallpaper", 12.0, false, ui.ink, 0.75, chebrium::draw::Align::Left);
        ui.toggle(r[0] + r[2] - 46.0, r[1], &mut ctx.theme.ui.accent_from_wall);
    }
    if let Some(w) = ctx.wall_accent {
        let r = [x + cw - 190.0, y - 14.0, 190.0, 28.0];
        ui.fill([r[0] + 6.0, r[1] + 5.0, 18.0, 18.0], 9.0, w, 1.0);
        if ui.button([r[0] + 30.0, r[1], r[2] - 30.0, r[3]], "From wallpaper", false) {
            ctx.theme.accent = w;
            cur = rgb_to_hsv(w);
            ui.changed = true;
        }
    }
    let track = |yy: f32| [x + 150.0, yy - 6.0, cw - 150.0 - 8.0, 12.0];
    let before = cur;
    ui.row(x, y + 40.0, "Hue");
    ui.gradient_slider(track(y + 40.0), &mut cur[0], &|t| hsv_to_rgb(t, 1.0, 1.0));
    ui.row(x, y + 74.0, "Saturation");
    let (h0, v0) = (cur[0], cur[2]);
    ui.gradient_slider(track(y + 74.0), &mut cur[1], &|t| hsv_to_rgb(h0, t, v0.max(0.5)));
    ui.row(x, y + 108.0, "Brightness");
    let (h1, s1) = (cur[0], cur[1]);
    ui.gradient_slider(track(y + 108.0), &mut cur[2], &|t| hsv_to_rgb(h1, s1, t));
    if cur != before {
        ctx.theme.accent = hsv_to_rgb(cur[0], cur[1], cur[2]);
    }
    *hsv = Some(cur);
}

/// The controls of the Glass page (its title and sample are pinned above them). Returns the style to show in the sample
/// and where the controls end.
fn page_glass(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, target: &mut usize) -> (theme::GlassStyle, f32) {
    // panels drawn as glass (taskbars) can have glass of their own, separate from windows and menus
    let glass_bars: Vec<usize> = ctx.theme.bars.iter().enumerate().filter(|(_, b)| b.surface == BarSurface::Glass).map(|(i, _)| i).collect();
    let mut dy = 0.0;
    if !glass_bars.is_empty() {
        let mut names = vec!["Windows & menus".to_string()];
        names.extend(glass_bars.iter().map(|&i| ctx.theme.bars[i].name.clone()));
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        ui.row(x, y + 86.0, "Edit");
        *target = (*target).min(names.len() - 1);
        ui.segmented([x + 150.0, y + 80.0, cw - 150.0, 30.0], &refs, target);
        dy = 44.0;
    } else {
        *target = 0;
    }
    // where the controls end
    let below = |g: &theme::GlassStyle, base: f32| match g.mode {
        GlassMode::Flat => base + 190.0,
        GlassMode::Paper | GlassMode::Wood | GlassMode::Clay => base + 310.0,
        GlassMode::Glass => base + 230.0,
        GlassMode::Liquid => base,
        GlassMode::Custom => base + 620.0,
    };
    if *target >= 1 {
        let bar = &mut ctx.theme.bars[glass_bars[*target - 1]];
        let mut same = bar.glass.is_none();
        ui.row(x, y + 86.0 + dy, "Same as windows");
        ui.toggle(x + cw - 44.0, y + 82.0 + dy, &mut same);
        if same != bar.glass.is_none() {
            bar.glass = if same { None } else { Some(ctx.theme.glass.clone()) };
        }
        dy += 40.0;
        match bar.glass.as_mut() {
            Some(g) => {
                let end = glass_editor(ui, g, x, y + dy, cw, false);
                (g.clone(), end.unwrap_or_else(|| below(g, y + dy)))
            }
            None => {
                ui.text(x, y + 86.0 + dy, "This panel uses the glass set for windows and menus.", 12.5, false, ui.ink, 0.6, Align::Left);
                (ctx.theme.glass.clone(), y + dy + 120.0)
            }
        }
    } else {
        let end = glass_editor(ui, &mut ctx.theme.glass, x, y + dy, cw, true);
        (ctx.theme.glass.clone(), end.unwrap_or_else(|| below(&ctx.theme.glass, y + dy)))
    }
}

/// The backdrops the Glass page's sample can stand on.
const GLASS_BACKS: [&str; 4] = ["Mixed", "Colours", "White", "Black"];

/// A live sample of glass: a backdrop painted into the window (`back` of `GLASS_BACKS`; Mixed has colours, white and
/// black side by side), and over it glass shapes in the style: tiles, a menu, a tooltip. The glass has to refract the
/// backdrop, so it goes into `sp` / `sl` (the shell layer, drawn over the window).
fn glass_preview(ui: &mut Ui, r: [f32; 4], g: &theme::GlassStyle, dark: bool, back: usize, sp: &mut Vec<Panel>, sl: &mut Vec<Label>) {
    const W: f32 = 640.0;
    const H: f32 = 220.0;
    let s = (r[2] / W).min(r[3] / H);
    let (ox, oy) = (r[0] + (r[2] - W * s) / 2.0, r[1] + (r[3] - H * s) / 2.0);
    let rc = |x: f32, y: f32, w: f32, h: f32| [ox + x * s, oy + y * s, w * s, h * s];
    let big = s >= 0.6;
    // backdrop: parts of it, each (from, width, kind: 1 colours, 2 white, 3 black)
    let third = W / 3.0;
    let parts: Vec<(f32, f32, usize)> = if back == 0 { vec![(0.0, third, 1), (third, third, 2), (2.0 * third, third, 3)] } else { vec![(0.0, W, back)] };
    let base = |kind: usize| match kind {
        2 => ([0.99, 0.99, 0.99], [0.95, 0.95, 0.96]),
        3 => ([0.05, 0.05, 0.06], [0.0, 0.0, 0.0]),
        _ => ([0.16, 0.30, 0.80], [0.52, 0.22, 0.66]),
    };
    let rad = 16.0 * s;
    for &(px, pw, kind) in &parts {
        let (top, low) = base(kind);
        let (first, last) = (px <= 0.0, px + pw >= W - 0.5);
        ui.grad(rc(px, 0.0, pw, H), if first || last { rad } else { 0.0 }, top, low, 1.0);
        // square off the side that meets another part
        if first && !last {
            ui.grad(rc(px + pw - 20.0, 0.0, 20.0, H), 0.0, top, low, 1.0);
        }
        if last && !first {
            ui.grad(rc(px, 0.0, 20.0, H), 0.0, top, low, 1.0);
        }
        // lines show how the glass bends
        let line = match kind {
            2 => ([0.0; 3], 0.16),
            3 => ([1.0; 3], 0.20),
            _ => ([1.0; 3], 0.35),
        };
        let inset = if first { 6.0 } else { 0.0 };
        for i in 0..9 {
            ui.fill(rc(px + inset, 20.0 + i as f32 * 22.0, pw - inset - if last { 6.0 } else { 0.0 }, 1.6), 0.8 * s, line.0, line.1);
        }
        if kind == 1 {
            let k = pw / W;
            for (cx, cy, d, c) in [(100.0, 56.0, 84.0, [1.0, 0.42, 0.58]), (560.0, 52.0, 64.0, [1.0, 0.86, 0.30]), (350.0, 150.0, 96.0, [0.20, 0.86, 0.96]), (580.0, 158.0, 62.0, [0.40, 0.90, 0.50]), (250.0, 36.0, 34.0, [1.0, 1.0, 1.0])] {
                let cx = px + if k < 1.0 { 40.0 + (cx - 100.0) * 0.27 } else { cx };
                ui.fill(rc(cx - d / 2.0, cy - d / 2.0, d, d), d * s / 2.0, c, 0.95);
            }
        }
        if big {
            let ink = if kind == 2 { [0.08, 0.09, 0.12] } else { [1.0; 3] };
            let sample = if pw < W { "Aa Bb 0123" } else { "Jelly Glass 0123 — Aa Bb Cc" };
            ui.text(ox + (px + pw / 2.0) * s, oy + 208.0 * s, sample, 15.0 * s, true, ink, 0.95, Align::Center);
        }
    }
    // glass on top
    let dark_tile = [0.50, 0.55, 0.66, 0.26];
    let tile = |x: f32, y: f32, w: f32, h: f32, radius: f32| {
        let c = rc(x, y, w, h);
        g.panel(c[0] + c[2] / 2.0, c[1] + c[3] / 2.0, c[2], c[3], radius * s).tinted(dark_tile).adaptive()
    };
    let glyph = |x: f32, y: f32, size: f32, icon: &str, a: f32| Panel::glyph(ox + x * s, oy + y * s, size * s, icon, [1.0; 3], a).auto_ink(dark_tile);
    let word = |t: &str, x: f32, y: f32, size: f32, bold: bool, a: f32| Label::new(t, ox + x * s, oy + y * s, size * s, bold, [1.0; 3], a, Align::Left).auto_ink(dark_tile);
    // a Wi-Fi style pill with its round badge
    sp.push(tile(24.0, 20.0, 196.0, 62.0, 31.0));
    let b = rc(32.0, 27.0, 48.0, 48.0);
    sp.push(g.panel(b[0] + b[2] / 2.0, b[1] + b[3] / 2.0, b[2], b[3], b[2] / 2.0).tinted([0.30, 0.35, 0.46, 0.40]).shadow(0.0, 0.0, 0.0).adaptive());
    sp.push(glyph(56.0, 51.0, 22.0, "wifi-off", 0.95));
    if big {
        sl.push(word("Wi-Fi", 96.0, 48.0, 13.0, true, 1.0));
        sl.push(word("Off", 96.0, 66.0, 11.0, false, 0.7));
    }
    // round buttons
    sp.push(tile(246.0, 16.0, 70.0, 70.0, 35.0));
    sp.push(glyph(281.0, 51.0, 26.0, "moon", 0.95));
    sp.push(tile(532.0, 92.0, 70.0, 70.0, 35.0));
    sp.push(glyph(567.0, 127.0, 26.0, "sun", 0.95));
    // a slider card
    sp.push(tile(24.0, 104.0, 296.0, 70.0, 24.0));
    let tr = rc(68.0, 144.0, 226.0, 5.0);
    sp.push(Panel::solid(tr[0] + tr[2] / 2.0, tr[1] + tr[3] / 2.0, tr[2], tr[3], tr[3] / 2.0, [1.0; 3], [1.0; 3]).alpha(0.28));
    sp.push(Panel::solid(tr[0] + tr[2] * 0.3, tr[1] + tr[3] / 2.0, tr[2] * 0.6, tr[3], tr[3] / 2.0, [1.0; 3], [1.0; 3]).alpha(0.95).auto_ink(dark_tile));
    sp.push(glyph(48.0, 146.5, 15.0, "sun", 0.9));
    if big {
        sl.push(word("Display", 48.0, 128.0, 12.5, true, 1.0));
    }
    // a menu, tinted as the shell tints its menus and cards
    let (tint, ink) = if dark { ([0.09, 0.09, 0.09, 0.84], [0.96, 0.97, 1.0]) } else { ([0.97, 0.98, 1.0, 0.82], [0.10, 0.12, 0.18]) };
    let m = rc(346.0, 18.0, 150.0, 156.0);
    let mut menu = g.panel(m[0] + m[2] / 2.0, m[1] + m[3] / 2.0, m[2], m[3], 14.0 * s).tinted(tint);
    menu.fx[0] = menu.fx[0].max(26.0);
    sp.push(menu);
    let hl = rc(352.0, 58.0, 138.0, 28.0);
    sp.push(Panel::solid(hl[0] + hl[2] / 2.0, hl[1] + hl[3] / 2.0, hl[2], hl[3], 8.0 * s, ui.accent, ui.accent).flat());
    for (i, (icon, name)) in [("folder", "Open"), ("copy", "Copy"), ("pencil", "Rename"), ("trash-2", "Delete")].into_iter().enumerate() {
        let y = 42.0 + i as f32 * 30.0;
        let c = if i == 1 { [1.0; 3] } else { ink };
        sp.push(Panel::glyph(ox + 368.0 * s, oy + y * s, 14.0 * s, icon, c, 0.9));
        if big {
            sl.push(Label::new(name, ox + 384.0 * s, oy + (y + 4.5) * s, 12.5 * s, false, c, 0.95, Align::Left));
        }
    }
    // a tooltip, as the panels show them
    let t = rc(512.0, 38.0, 112.0, 28.0);
    let mut tip = g.panel(t[0] + t[2] / 2.0, t[1] + t[3] / 2.0, t[2], t[3], t[3] / 2.0).tinted([0.07, 0.10, 0.18, 0.66]).shadow(0.18, 14.0, 5.0);
    tip.fx[0] = tip.fx[0].max(18.0);
    sp.push(tip);
    if big {
        sl.push(Label::new("Brightness", t[0] + t[2] / 2.0, t[1] + t[3] / 2.0 + 4.5 * s, 12.5 * s, false, [1.0; 3], 0.95, Align::Center));
    }
}

/// The controls of one glass style; `global`: it is the shell's own (windows and menus). Returns where the controls end
/// when that is not fixed by the mode.
fn glass_editor(ui: &mut Ui, g: &mut theme::GlassStyle, x: f32, y: f32, cw: f32, global: bool) -> Option<f32> {
    let mut f = Form::new(x, y + 86.0, cw, 54.0);
    let mut mode = g.mode;
    if f.pick(ui, "Mode", &mut mode, &[(GlassMode::Flat, "Flat"), (GlassMode::Glass, "Glass"), (GlassMode::Liquid, "Liquid"), (GlassMode::Clay, "Clay"), (GlassMode::Paper, "Paper"), (GlassMode::Wood, "Wood"), (GlassMode::Custom, "Custom")]) {
        g.set_mode(mode);
    }
    match g.mode {
        GlassMode::Flat => ui.text(x, y + 150.0, "Frosted panels with no refraction, edge light or gloss.", 12.5, false, ui.ink, 0.6, Align::Left),
        GlassMode::Glass => {
            let mut a = g.amount;
            f.slider(ui, "Glassiness", &mut a, 0.0, 1.0, "");
            if a != g.amount {
                g.amount = a;
                g.apply_mode();
            }
            ui.text(x, y + 190.0, "0 is flat, 1 is the full Jelly Glass look.", 12.5, false, ui.ink, 0.6, Align::Left);
        }
        GlassMode::Liquid => return Some(glass_liquid(ui, g, x, y + 140.0, cw, global)),
        GlassMode::Clay => {
            f.slider(ui, "Puffiness", &mut g.bezel, 6.0, 60.0, " px");
            f.slider(ui, "Texture", &mut g.dispersion, 0.0, 1.0, "");
            f.slider(ui, "Highlight", &mut g.rim, 0.0, 1.0, "");
            ui.text(x, y + 276.0, "Soft, opaque pastel clay: a puffy rim, a fingertip texture and a deep shadow.", 12.5, false, ui.ink, 0.6, Align::Left);
        }
        GlassMode::Paper => {
            f.slider(ui, "Torn edges", &mut g.blur, 0.0, 14.0, " px");
            f.slider(ui, "Grain", &mut g.dispersion, 0.0, 1.0, "");
            f.slider(ui, "Creases", &mut g.rim, 0.0, 1.0, "");
            ui.text(x, y + 276.0, "Sheets of paper: torn edges, fibres, creases and a soft shadow.", 12.5, false, ui.ink, 0.6, Align::Left);
        }
        GlassMode::Wood => {
            f.slider(ui, "Rings", &mut g.blur, 0.3, 3.0, "");
            f.slider(ui, "Grain", &mut g.dispersion, 0.0, 1.0, "");
            f.slider(ui, "Varnish", &mut g.gloss, 0.0, 1.0, "");
            ui.text(x, y + 276.0, "Wooden boards: grain, rings, knots and a varnished bevel.", 12.5, false, ui.ink, 0.6, Align::Left);
        }
        GlassMode::Custom => glass_custom(ui, g, x, y + 118.0, cw),
    }
    None
}

fn glass_liquid(ui: &mut Ui, g: &mut theme::GlassStyle, x: f32, y: f32, cw: f32, global: bool) -> f32 {
    use chebrium::style::Tone;
    let mut f = Form::new(x, y, cw, 29.0);
    let section = |ui: &mut Ui, f: &mut Form, name: &str| {
        f.skip(8.0);
        ui.section(x, f.y, name);
        f.skip(26.0);
    };
    ui.section(x, f.y, "LENS");
    f.skip(26.0);
    f.slider(ui, "Frost", &mut g.blur, 0.0, 40.0, "");
    f.slider(ui, "Lens width", &mut g.bezel, 6.0, 90.0, " px");
    f.slider(ui, "Bending", &mut g.refraction, 0.0, 120.0, "");
    f.slider(ui, "Colour split", &mut g.dispersion, 0.0, 0.3, "");
    if global {
        f.slider(ui, "Edge curve", &mut g.drop.curve, 1.0, 8.0, "");
        f.slider(ui, "Clear rim", &mut g.drop.clear_rim, 0.0, 1.0, "");
        f.slider(ui, "Reflection", &mut g.drop.reflection, 0.0, 3.0, "");
    }
    section(ui, &mut f, "COLOUR");
    f.slider(ui, "Tint strength", &mut g.tint[3], 0.0, 0.9, "");
    ui.tinted(Tone::Danger, |ui| f.slider(ui, "Tint red", &mut g.tint[0], 0.0, 1.0, ""));
    ui.tinted(Tone::Success, |ui| f.slider(ui, "Tint green", &mut g.tint[1], 0.0, 1.0, ""));
    ui.tinted(Tone::Primary, |ui| f.slider(ui, "Tint blue", &mut g.tint[2], 0.0, 1.0, ""));
    f.slider(ui, "Saturation", &mut g.saturation, 0.2, 2.5, "");
    if global {
        f.slider(ui, "Brightness", &mut g.drop.brightness, -0.15, 0.15, "");
        f.slider(ui, "Adaptive shade", &mut g.adapt, 0.0, 1.0, "");
    }
    section(ui, &mut f, "LIGHT");
    f.slider(ui, "Edge light", &mut g.rim, 0.0, 3.0, "");
    if global {
        f.slider(ui, "Light angle", &mut g.drop.light_angle, -180.0, 180.0, "°");
        f.slider(ui, "Bottom light", &mut g.drop.bottom_light, 0.0, 1.5, "");
        f.slider(ui, "Line inset", &mut g.drop.line_inset, 0.0, 12.0, " px");
        f.slider(ui, "Inner glow", &mut g.drop.glow, 0.0, 4.0, "");
    }
    section(ui, &mut f, "DARK EDGE");
    if global {
        f.toggle(ui, "Dark outline", &mut g.drop.outline);
    }
    // (one outline switch for all glass: a panel's own editor goes by the shell's)
    if !global || g.drop.outline {
        f.slider(ui, "Outline strength", &mut g.contour, 0.0, 8.0, "");
        if global {
            f.slider(ui, "Outline width", &mut g.drop.contour_width, 0.3, 6.0, " px");
        }
    }
    f.slider(ui, "Edge shade", &mut g.shade, 0.0, 0.8, "");
    if global {
        f.slider(ui, "Shade width", &mut g.drop.shade_width, 2.0, 60.0, " px");
    }
    f.slider(ui, "Sides only", &mut g.sides, 0.0, 8.0, "");
    section(ui, &mut f, "SHADOW");
    f.slider(ui, "Shadow opacity", &mut g.shadow[0], 0.0, 0.8, "");
    f.slider(ui, "Shadow size", &mut g.shadow[1], 0.0, 60.0, " px");
    f.slider(ui, "Shadow drop", &mut g.shadow[2], 0.0, 30.0, " px");
    f.skip(10.0);
    if ui.button([x, f.y, 170.0, 30.0], "Reset liquid glass", false) {
        let dark = g.tint[0] < 0.5;
        *g = theme::GlassStyle { mode: GlassMode::Liquid, amount: g.amount, custom: g.custom.take(), ..theme::GlassStyle::liquid(dark) };
        ui.changed = true;
    }
    f.skip(44.0);
    let note = if global { "Glass like a drop of water: a lens at the edge, a dark rim on the sides, a bright line on top." } else { "The finer settings are shared by all glass: set them under Windows & menus." };
    ui.text(x, f.y + 6.0, note, 12.5, false, ui.ink, 0.6, Align::Left);
    f.y + 30.0
}

fn glass_custom(ui: &mut Ui, g: &mut theme::GlassStyle, x: f32, y: f32, cw: f32) {
    let mut f = Form::new(x, y + 18.0, cw, 29.0);
    ui.section(x, y, "LIGHT & REFRACTION");
    f.slider(ui, "Blur", &mut g.blur, 0.0, 40.0, "");
    f.slider(ui, "Refraction", &mut g.refraction, 0.0, 200.0, "");
    f.slider(ui, "Edge width", &mut g.bezel, 0.0, 90.0, "");
    f.slider(ui, "Colour split", &mut g.dispersion, 0.0, 0.5, "");
    f.slider(ui, "Edge light", &mut g.rim, 0.0, 3.0, "");
    f.slider(ui, "Edge sharpness", &mut g.rim_sharp, 0.0, 1.0, "");
    f.slider(ui, "Gloss", &mut g.gloss, 0.0, 1.0, "");
    f.slider(ui, "Saturation", &mut g.saturation, 0.0, 2.5, "");
    ui.section(x, f.y + 8.0, "TINT & SHADE");
    f.skip(26.0);
    f.slider(ui, "Tint strength", &mut g.tint[3], 0.0, 0.9, "");
    f.toggle(ui, "Tint follows accent", &mut g.tint_accent);
    // (the three colour sliders are in their own colours when the accent is several)
    use chebrium::style::Tone;
    ui.tinted(Tone::Danger, |ui| f.slider(ui, "Tint red", &mut g.tint[0], 0.0, 1.0, ""));
    ui.tinted(Tone::Success, |ui| f.slider(ui, "Tint green", &mut g.tint[1], 0.0, 1.0, ""));
    ui.tinted(Tone::Primary, |ui| f.slider(ui, "Tint blue", &mut g.tint[2], 0.0, 1.0, ""));
    f.slider(ui, "Adaptive shade", &mut g.adapt, 0.0, 1.0, "");
    f.slider(ui, "Border opacity", &mut g.border[3], 0.0, 1.0, "");
    f.slider(ui, "Shadow opacity", &mut g.shadow[0], 0.0, 0.8, "");
}

fn widget_label(kind: &str) -> &str {
    widget::CATALOG.iter().find(|(k, _)| *k == kind).map(|(_, l)| *l).unwrap_or(kind)
}

/// Room for the names of the rows of a panel.
const LBL: f32 = 92.0;

fn page_panels(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, st: &mut PanelsState) {
    ui.text(x, y + 52.0, "Panels", 22.0, true, ui.ink, 0.97, Align::Left);
    let menubar = ctx.theme.menubar.clone();
    let accent = ui.accent;
    let bars = &mut ctx.theme.bars;
    st.panel = st.panel.min(bars.len().saturating_sub(1));

    // while the add-widget picker is open the page underneath ignores the pointer
    let (click, held) = (ui.click, ui.held);
    if st.add_zone.is_some() || st.pick.is_some() {
        ui.click = false;
        ui.held = false;
    }

    // on the left the panels as cards, on the right the chosen one's settings in groups
    const LW: f32 = 176.0;
    const ROW: f32 = 38.0;
    let top = y + 80.0;
    let (rx, rw) = (x + LW + 22.0, cw - LW - 22.0);
    let mut chosen_card: Option<usize> = None;
    for (i, b) in bars.iter().enumerate() {
        let r = [x, top + i as f32 * 62.0, LW, 54.0];
        let on = i == st.panel;
        let hov = ui.hit(r);
        ui.plate(r, 12.0, false, hov);
        if on {
            ui.fill(r, ui.corner(12.0), accent, 0.20);
        }
        // a little screen with the panel on its edge
        let s = [r[0] + 8.0, r[1] + 9.0, 44.0, 36.0];
        ui.fill(s, 6.0, ui.ink, 0.14);
        let strip = match b.edge {
            Edge::Top => [s[0] + 3.0, s[1] + 3.0, s[2] - 6.0, 5.0],
            Edge::Bottom => [s[0] + 3.0, s[1] + s[3] - 8.0, s[2] - 6.0, 5.0],
            Edge::Left => [s[0] + 3.0, s[1] + 3.0, 5.0, s[3] - 6.0],
            Edge::Right => [s[0] + s[2] - 8.0, s[1] + 3.0, 5.0, s[3] - 6.0],
        };
        ui.fill(strip, 2.5, if on { accent } else { ui.ink }, 0.85);
        let name: String = if b.name.chars().count() > 11 { b.name.chars().take(10).collect::<String>() + "…" } else { b.name.clone() };
        ui.text(r[0] + 62.0, r[1] + 24.0, &name, 13.0, true, ui.ink, 0.95, Align::Left);
        let edge = match b.edge {
            Edge::Top => "top",
            Edge::Bottom => "bottom",
            Edge::Left => "left",
            Edge::Right => "right",
        };
        let shape = if b.shape == BarShape::Strip { "full width" } else { "floating" };
        ui.text(r[0] + 62.0, r[1] + 40.0, &format!("{edge} · {shape}"), 10.0, false, ui.ink, 0.55, Align::Left);
        if ui.click && ui.hit(r) {
            chosen_card = Some(i);
        }
    }
    if let Some(i) = chosen_card {
        st.panel = i;
        st.sel = None;
    }
    let nb = [x, top + bars.len() as f32 * 62.0 + 2.0, LW, 30.0];
    if ui.button(nb, "+ New panel", false) {
        bars.push(BarConfig { name: format!("panel {}", bars.len() + 1), edge: Edge::Bottom, surface: BarSurface::Glass, height: Some(44.0), center: vec![WidgetSpec::taskbar()], right: vec![WidgetSpec::new("clock")], ..Default::default() });
        st.panel = bars.len() - 1;
        st.sel = None;
        ui.changed = true;
        return;
    }
    if !bars.is_empty() && ui.danger_button([rx + rw - 72.0, top, 72.0, 30.0], "Delete") {
        st.ask_delete = Some(st.panel);
    }
    let Some(bar) = bars.get_mut(st.panel) else {
        ui.text(rx, top + 20.0, "No panels. Press + New panel to add one.", 13.0, false, ui.ink, 0.6, Align::Left);
        return;
    };
    let mut name = bar.name.clone();
    if ui.text_field([rx, top, rw - 84.0, 30.0], &format!("bar-name-{}", st.panel), &mut name) && !name.trim().is_empty() {
        bar.name = name;
    }

    let strip = bar.shape == BarShape::Strip;
    // the choices come from the same table as the right-click menu; every row is 38 high with its label on the middle of the control
    let props = &widget::PANEL_PROPS;
    let prop = |ui: &mut Ui, bar: &mut BarConfig, mb: &mut theme::MenubarStyle, p: &widget::PanelProp, ry: f32| {
        ui.row(rx, ry + 14.0, p.name);
        let mut sel = (p.get)(bar, mb);
        if ui.segmented([rx + LBL, ry, rw - LBL, 28.0], p.choices, &mut sel) {
            (p.set)(bar, mb, sel);
        }
    };
    let sl = |ry: f32| [rx + LBL, ry + 5.0, rw - LBL - 50.0, 18.0];
    let mb = &mut ctx.theme.menubar;
    let mut ry = top + 52.0;

    ui.section(rx, ry, "PLACEMENT");
    ry += 14.0;
    prop(ui, bar, mb, &props[0], ry);
    ry += ROW;
    prop(ui, bar, mb, &props[1], ry);
    ry += ROW + 14.0;

    ui.section(rx, ry, "LOOK");
    ry += 14.0;
    if strip {
        prop(ui, bar, mb, &props[2], ry);
        ry += ROW;
        ui.row(rx, ry + 14.0, "Height");
        let mut h = bar.height.unwrap_or(menubar.height);
        let old = h;
        ui.slider(sl(ry), &mut h, 20.0, 90.0, "");
        if h != old {
            bar.height = Some(h.round());
        }
        ry += ROW;
        if bar.surface == BarSurface::Glass {
            ui.row(rx, ry + 14.0, "Radius");
            ui.slider(sl(ry), &mut bar.radius, 0.0, 40.0, "");
        } else {
            ui.row(rx, ry + 14.0, "Opacity");
            let look = bar.look.get_or_insert_with(|| menubar.clone());
            ui.slider(sl(ry), &mut look.opacity, 0.0, 1.0, "");
        }
        ry += ROW;
        ui.row(rx, ry + 14.0, "Inset");
        ui.slider(sl(ry), &mut bar.inset, 0.0, 40.0, "");
        ry += ROW;
    } else {
        ui.row(rx, ry + 14.0, "Margin");
        ui.slider(sl(ry), &mut bar.margin, 0.0, 60.0, "");
        ry += ROW;
    }
    ry += 14.0;

    ui.section(rx, ry, "BEHAVIOUR");
    ry += 14.0;
    prop(ui, bar, mb, &props[3], ry);
    ry += ROW;
    // how it goes away and comes back
    if bar.autohide != widget::AutoHide::Off {
        use widget::HideAnim;
        const ANIMS: [HideAnim; 4] = [HideAnim::Slide, HideAnim::Squeeze, HideAnim::Fade, HideAnim::Drop];
        ui.row(rx, ry + 14.0, "Animation");
        let mut sel = ANIMS.iter().position(|a| *a == bar.hide_anim).unwrap_or(0);
        if ui.segmented([rx + LBL, ry, rw - LBL, 28.0], &["Slide", "Squeeze", "Fade", "Drop"], &mut sel) {
            bar.hide_anim = ANIMS[sel];
        }
        ry += ROW;
        ui.row(rx, ry + 14.0, "Speed");
        ui.slider(sl(ry), &mut bar.hide_speed, 0.3, 3.0, "");
        ry += ROW;
    }
    ry += 14.0;

    // widgets, by zone
    let wy = ry;
    ui.section(rx, ry, "WIDGETS");
    ui.text(rx + 90.0, ry, "A widget's own settings (Fettle's too) open when it is selected.", 11.5, false, ui.ink, 0.5, Align::Left);
    let zt = ry + 14.0;
    for z in 0..3 {
        let yy = zt + z as f32 * 36.0;
        ui.text(rx, yy + 19.0, ["Left", "Centre", "Right"][z], 12.0, false, ui.ink, 0.55, Align::Left);
        let labels: Vec<String> = bar.zone_mut(z).iter().map(|w| widget_label(&w.kind).to_string()).collect();
        let est: Vec<f32> = labels.iter().map(|l| l.chars().count() as f32 * 6.6 + 22.0).collect();
        let total: f32 = est.iter().map(|w| w + 6.0).sum::<f32>() + 34.0;
        let k = ((rw - 64.0) / total).min(1.0);
        let mut cx = rx + 64.0;
        for (i, (lab, w)) in labels.iter().zip(&est).enumerate() {
            let r = [cx, yy, w * k, 28.0];
            let selected = st.sel == Some((z, i));
            let hov = ui.hit(r);
            ui.plate(r, 14.0, false, hov);
            if selected {
                ui.fill(r, ui.corner(14.0), accent, 0.30);
            }
            ui.text(r[0] + r[2] / 2.0, r[1] + 18.5, lab, 12.0 * k.max(0.85), selected, ui.ink, 0.95, Align::Center);
            if ui.click && ui.hit(r) {
                st.sel = Some((z, i));
            }
            cx += r[2] + 6.0;
        }
        let r = [cx, yy, 28.0, 28.0];
        let hov = ui.hit(r);
        ui.plate(r, 14.0, false, hov);
        ui.glyph(r[0] + 14.0, r[1] + 14.0, 14.0, "plus", ui.ink, 0.9);
        if ui.click && ui.hit(r) {
            st.add_zone = Some(z);
        }
    }

    // the selected widget: move / remove, then its own options
    let ty = zt + 114.0;
    let mut sel = st.sel.filter(|&(z, i)| i < bar.zone_mut(z).len());
    st.sel = sel;
    match sel.take() {
        None => ui.text(rx, ty + 20.0, "Select a widget above to move or configure it.", 12.5, false, ui.ink, 0.55, Align::Left),
        Some((z, i)) => {
            let n = bar.zone_mut(z).len();
            if ui.button([rx, ty, 36.0, 28.0], "←", false) && i > 0 {
                bar.zone_mut(z).swap(i, i - 1);
                st.sel = Some((z, i - 1));
            }
            if ui.button([rx + 42.0, ty, 36.0, 28.0], "→", false) && i + 1 < n {
                bar.zone_mut(z).swap(i, i + 1);
                st.sel = Some((z, i + 1));
            }
            if ui.button([rx + 84.0, ty, 110.0, 28.0], "Next zone", false) {
                let w = bar.zone_mut(z).remove(i);
                let nz = (z + 1) % 3;
                bar.zone_mut(nz).push(w);
                st.sel = Some((nz, bar.zone_mut(nz).len() - 1));
            }
            if ui.danger_button([rx + 200.0, ty, 80.0, 28.0], "Remove") {
                bar.zone_mut(z).remove(i);
                st.sel = None;
                ui.changed = true;
            }
            if let Some((z, i)) = st.sel.or(Some((z, i))).filter(|&(z, i)| i < bar.zone_mut(z).len()) {
                let spec = &mut bar.zone_mut(z)[i];
                let opts = widget::options(&spec.kind);
                ui.section(rx, ty + 54.0, &format!("{} OPTIONS", widget_label(&spec.kind).to_uppercase()));
                let fettle = matches!(spec.kind.as_str(), "control-center" | "cc");
                if opts.is_empty() && !fettle {
                    ui.text(rx, ty + 82.0, "This widget has nothing to configure.", 12.5, false, ui.ink, 0.55, Align::Left);
                }
                let mut f = Form::new(rx, ty + 76.0, rw, 30.0);
                let preset_before = spec.str("preset").map(str::to_string);
                for o in &opts {
                    match o.kind {
                        OptKind::Num(lo, hi, _) => {
                            let old = spec.opt_num(o);
                            let mut v = old;
                            f.slider(ui, o.label, &mut v, lo, hi, "");
                            if v != old {
                                spec.set_num(o.key, v);
                            }
                        }
                        OptKind::Bool(_) => {
                            let old = spec.opt_bool(o);
                            let mut b = old;
                            f.toggle(ui, o.label, &mut b);
                            if b != old {
                                spec.set_bool(o.key, b);
                            }
                        }
                        OptKind::Text(_) => {
                            let mut t = spec.opt_str(o);
                            let key = format!("w{}:{}:{}:{}", st.panel, z, i, o.key);
                            let hint = (spec.kind == "clock").then(|| widget::format_time(&if t.is_empty() { "%a %e %b %l:%M %P".to_string() } else { t.clone() }));
                            if f.text(ui, o.label, &key, &mut t, hint.as_deref()) {
                                spec.set_str(o.key, &t);
                            }
                            if o.key == "pack_icon" {
                                // (any icon of the pack in use: the shell shows them and the pointer picks)
                                if ui.button([f.x + 150.0, f.y, 170.0, 28.0], "Choose from the pack…", false) {
                                    st.pick = Some((z, i));
                                    st.pick_page = 0;
                                    st.pick_q.clear();
                                }
                                f.skip(34.0);
                            }
                        }
                        OptKind::Choice(choices, _) => {
                            let cur = spec.opt_choice(o);
                            let step = f.stepper(ui, o.label, choices[cur].1);
                            if step != 0 {
                                spec.set_str(o.key, choices[(cur as i32 + step).rem_euclid(choices.len() as i32) as usize].0);
                            }
                        }
                    }
                }
                // the button that opens Fettle also holds how Fettle looks
                if fettle {
                    f.pick(ui, "Controls", &mut ctx.theme.quick, &[(theme::QuickLook::Fettle, "Fettle"), (theme::QuickLook::Classic, "Classic")]);
                    if ctx.theme.quick == theme::QuickLook::Fettle {
                        f.pick(ui, "Under the controls", &mut ctx.theme.quick_backing, &[(theme::QuickBacking::None, "Nothing"), (theme::QuickBacking::Glass, "Glass"), (theme::QuickBacking::Blur, "Blur")]);
                        f.pick(
                            ui,
                            "Lists open",
                            &mut ctx.theme.quick_grow,
                            &[(theme::QuickGrow::Over, "Over the others"), (theme::QuickGrow::InPlace, "In place"), (theme::QuickGrow::Column, "Column"), (theme::QuickGrow::Beside, "Next to it"), (theme::QuickGrow::Sheet, "One sheet")],
                        );
                    }
                }
                // a new preset of the start button replaces its look
                if spec.kind == "start" && spec.str("preset").map(str::to_string) != preset_before {
                    if let Some(name) = spec.str("preset").map(str::to_string) {
                        widget::apply_start_preset(spec, &name);
                        ui.changed = true;
                    }
                }
            }
        }
    }

    // the icon picker: every icon of the pack in use, a page at a time
    if let Some((z, i)) = st.pick {
        ui.click = click;
        ui.held = held;
        let r = [rx - 10.0, top + 10.0, rw + 20.0, 400.0];
        let bg = if ui.dark { [0.139, 0.139, 0.139] } else { [0.98, 0.99, 1.0] };
        ui.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 13.0, ui.ink, 0.18);
        ui.fill(r, 12.0, bg, 0.98);
        ui.text(r[0] + 16.0, r[1] + 26.0, "Choose an icon from the pack", 13.5, true, ui.ink, 0.95, Align::Left);
        let mut f = Form::new(r[0] + 16.0, r[1] + 36.0, r[2] - 32.0, 30.0);
        let before = st.pick_q.clone();
        f.text(ui, "Search", "iconpick:q", &mut st.pick_q, None);
        if st.pick_q != before {
            st.pick_page = 0;
        }
        let q = st.pick_q.trim().to_lowercase();
        let names: Vec<&String> = ctx.icon_names.iter().filter(|n| q.is_empty() || n.to_lowercase().contains(&q)).collect();
        let (cols, rows, cell) = (7usize, 3usize, 58.0);
        let per = cols * rows;
        let pages = names.len().div_ceil(per).max(1);
        st.pick_page = st.pick_page.min(pages - 1);
        let gx = r[0] + (r[2] - cols as f32 * cell) / 2.0;
        let mut chosen: Option<String> = None;
        if names.is_empty() {
            ui.text(r[0] + r[2] / 2.0, r[1] + 190.0, if ctx.icon_names.is_empty() { "The icons are still being indexed…" } else { "No icon has that name" }, 12.5, false, ui.ink, 0.6, Align::Center);
        }
        for (n, name) in names.iter().skip(st.pick_page * per).take(per).enumerate() {
            let c = [gx + (n % cols) as f32 * cell, r[1] + 84.0 + (n / cols) as f32 * (cell + 18.0), cell - 6.0, cell - 6.0];
            let hov = ui.hit(c);
            ui.plate(c, 9.0, false, hov);
            let id = crate::widget::pack_icon_key(name);
            match (ctx.app_icon)(&id) {
                Some(cellid) => ui.d.image([c[0] + 6.0, c[1] + 6.0, c[2] - 12.0, c[3] - 12.0], 7.0, cellid),
                None => ctx.want_icons.push(id),
            }
            let short: String = if name.chars().count() > 10 { name.chars().take(9).collect::<String>() + "…" } else { name.to_string() };
            ui.text_raw(c[0] + c[2] / 2.0, c[1] + c[3] + 12.0, &short, 10.0, false, ui.ink, 0.7, Align::Center);
            if ui.click && hov {
                chosen = Some(name.to_string());
            }
        }
        let fy = r[1] + r[3] - 40.0;
        if ui.button([r[0] + 16.0, fy, 36.0, 28.0], "←", false) && st.pick_page > 0 {
            st.pick_page -= 1;
        }
        ui.text(r[0] + 100.0, fy + 19.0, &format!("{} / {}", st.pick_page + 1, pages), 12.5, false, ui.ink, 0.7, Align::Center);
        if ui.button([r[0] + 148.0, fy, 36.0, 28.0], "→", false) && st.pick_page + 1 < pages {
            st.pick_page += 1;
        }
        let clear = ui.button([r[0] + r[2] - 190.0, fy, 80.0, 28.0], "No icon", false);
        let cancel = ui.button([r[0] + r[2] - 90.0, fy, 74.0, 28.0], "Cancel", false);
        if let Some(name) = chosen {
            if let Some(spec) = bar.zone_mut(z).get_mut(i) {
                spec.set_str("pack_icon", &name);
            }
            st.pick = None;
            ui.changed = true;
        } else if clear {
            if let Some(spec) = bar.zone_mut(z).get_mut(i) {
                spec.set_str("pack_icon", "");
            }
            st.pick = None;
            ui.changed = true;
        } else if cancel {
            st.pick = None;
        }
    }

    // the add-widget picker
    if let Some(z) = st.add_zone {
        ui.click = click;
        ui.held = held;
        let r = [rx - 10.0, wy - 20.0, rw + 20.0, 252.0];
        let bg = if ui.dark { [0.139, 0.139, 0.139] } else { [0.98, 0.99, 1.0] };
        ui.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], 13.0, ui.ink, 0.18);
        ui.fill(r, 12.0, bg, 0.98);
        ui.text(r[0] + 16.0, r[1] + 26.0, &format!("Add a widget to the {} zone", ["left", "centre", "right"][z]), 13.5, true, ui.ink, 0.95, Align::Left);
        let (cols, cell_w, cell_h) = (4usize, (r[2] - 32.0) / 4.0, 34.0);
        let mut chosen = None;
        for (n, (kind, label)) in widget::CATALOG.iter().enumerate() {
            let cell = [r[0] + 16.0 + (n % cols) as f32 * cell_w, r[1] + 44.0 + (n / cols) as f32 * (cell_h + 4.0), cell_w - 6.0, cell_h];
            let hov = ui.hit(cell);
            ui.plate(cell, 8.0, false, hov);
            ui.text(cell[0] + cell[2] / 2.0, cell[1] + 21.0, label, 12.0, false, ui.ink, 0.95, Align::Center);
            if ui.click && ui.hit(cell) {
                chosen = Some(*kind);
            }
        }
        if let Some(kind) = chosen {
            bar.zone_mut(z).push(WidgetSpec::new(kind));
            st.sel = Some((z, bar.zone_mut(z).len() - 1));
            st.add_zone = None;
            ui.changed = true;
        } else if ui.button([r[0] + r[2] - 90.0, r[1] + r[3] - 40.0, 74.0, 28.0], "Cancel", false) || (ui.click && !ui.hit(r)) {
            st.add_zone = None;
        }
    }
}

fn page_wallpaper(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, first_row: usize, actions: &mut Vec<SettingsAction>) {
    ui.text(x, y + 52.0, "Wallpaper", 22.0, true, ui.ink, 0.97, Align::Left);
    // parallax: the wallpaper moves a little with the desktops, and with the pointer too (the same switches as on the
    // Animations page)
    {
        let an = &mut ctx.theme.animations;
        let on = |an: &theme::AnimStyle, id: &str| an.effects.get(id).copied().unwrap_or_else(|| theme::default_effect(id)).on;
        let mut sel = match (on(an, "wallpaper_desktops"), on(an, "wallpaper_pointer")) {
            (_, true) => 2,
            (true, false) => 1,
            _ => 0,
        };
        let sw = 300.0f32.min(cw * 0.5);
        ui.text(x + cw - sw - 10.0, y + 48.0, "Parallax", 12.5, false, ui.ink, 0.7, Align::Right);
        if ui.segmented([x + cw - sw, y + 30.0, sw, 28.0], &["Off", "Desktops", "+ Pointer"], &mut sel) {
            for (id, want) in [("wallpaper_desktops", sel >= 1), ("wallpaper_pointer", sel == 2)] {
                let mut e = an.effects.get(id).copied().unwrap_or_else(|| theme::default_effect(id));
                e.on = want;
                if e == theme::default_effect(id) {
                    an.effects.remove(id);
                } else {
                    an.effects.insert(id.to_string(), e);
                }
            }
            ui.changed = true;
        }
    }
    ui.section(x, y + 86.0, "CHOOSE ONE");
    let cols = 4.0;
    let gap = 14.0;
    let tw = (cw - gap * (cols - 1.0)) / cols;
    let th = tw * 0.62;
    for (i, item) in ctx.walls.iter().enumerate() {
        let row_idx = i / 4;
        if row_idx < first_row || row_idx >= first_row + 4 {
            continue;
        }
        let (col, row) = ((i % 4) as f32, (row_idx - first_row) as f32);
        let r = [x + col * (tw + gap), y + 100.0 + row * (th + 34.0), tw, th];
        let current = ctx.theme.wallpaper == item.spec;
        let hov = ui.hit(r);
        if current {
            ui.fill([r[0] - 3.0, r[1] - 3.0, r[2] + 6.0, r[3] + 6.0], 10.0, ui.accent, 1.0);
        }
        match (item.cell, item.colors) {
            (Some(cell), _) => {
                ui.d.image(r, 8.0, cell);
            }
            (None, Some((a, b))) => {
                ui.grad(r, 8.0, a, b, 1.0);
                ui.fill([r[0] + 8.0, r[1] + 8.0, 34.0, 16.0], 8.0, [0.0; 3], 0.45);
                ui.text(r[0] + 25.0, r[1] + 20.0, "LIVE", 9.5, true, [1.0; 3], 0.95, Align::Center);
            }
            _ => ui.fill(r, 8.0, ui.ink, 0.12),
        }
        if hov && !current {
            ui.fill(r, 8.0, [1.0; 3], 0.12);
        }
        let name: String = if item.name.chars().count() > 20 { item.name.chars().take(19).collect::<String>() + "…" } else { item.name.clone() };
        ui.text(r[0] + r[2] / 2.0, r[1] + r[3] + 16.0, &name, 11.5, current, ui.ink, 0.9, Align::Center);
        if ui.click && hov {
            actions.push(SettingsAction::Wallpaper(item.spec.clone()));
        }
    }
    if ctx.walls.len() > 16 {
        ui.text(x + cw, y + 86.0, &format!("scroll for more ({} total)", ctx.walls.len()), 11.0, false, ui.ink, 0.5, Align::Right);
    }
    if ctx.walls.is_empty() {
        ui.text(x, y + 130.0, "No wallpapers found. Put images in ~/Pictures/Wallpapers.", 13.0, false, ui.ink, 0.6, Align::Left);
    }
}

fn page_title(ui: &mut Ui, x: f32, y: f32, title: &str) {
    ui.text(x, y + 52.0, title, 22.0, true, ui.ink, 0.97, Align::Left);
}

/// A page: its title and the groups under it.
fn show_page<S>(ui: &mut Ui, x: f32, y: f32, cw: f32, title: &str, groups: Vec<Node<'_, S>>, state: &mut S) {
    page_title(ui, x, y, title);
    layout::column(groups).gap(24.0).show(ui, x, y + 70.0, cw, state);
}

/// A settings line with a slider and its unit.
fn slide<'a, S: 'a>(title: &str, range: std::ops::RangeInclusive<f32>, unit: &'a str, at: impl Fn(&mut S) -> &mut f32 + 'a) -> Node<'a, S> {
    layout::form_row(title, layout::slider_unit(range, unit, at))
}

/// The Dock, and first of all the kind of shell it belongs to.
fn page_dock(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    struct S<'s> {
        layout: Layout,
        dock: &'s mut theme::DockStyle,
    }
    let before = ctx.theme.layout;
    let mut st = S { layout: before, dock: &mut ctx.theme.dock };
    let mut groups = vec![layout::card(layout::form_row("Shell layout", layout::pick(&[(Layout::Macos, "Menu bar + Dock"), (Layout::Taskbar, "Taskbar")], |s: &mut S| &mut s.layout)))];
    if before == Layout::Taskbar {
        groups.push(layout::card(layout::column(vec![layout::label("The taskbar is built from panels and widgets."), layout::note("Position, start button, search box, tray, clock and icon sizes are on the Panels tab.")])));
    } else {
        groups.push(layout::group(
            "DOCK",
            vec![
                slide("Dock icon size", 40.0..=88.0, " px", |s: &mut S| &mut s.dock.icon_size),
                layout::switch_row("Magnify on hover", |s: &mut S| &mut s.dock.magnify),
                // a soft, blurred copy of each icon inside the Dock's glass
                slide("Bloom", 0.0..=1.0, "", |s: &mut S| &mut s.dock.bloom),
            ],
        ));
    }
    show_page(ui, x, y, cw, "Dock", groups, &mut st);
    let layout = st.layout;
    if layout != before {
        ctx.theme.layout = layout;
        // each layout brings its own panels
        ctx.theme.bars = if layout == Layout::Macos { widget::default_bars() } else { theme::preset("windows11").map(|t| t.bars).unwrap_or_default() };
    }
}

fn page_menubar(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    let taskbar = ctx.theme.layout == Layout::Taskbar;
    let groups = if taskbar {
        vec![layout::card(layout::note("The taskbar layout has no menu bar; the layout is chosen on the Dock tab."))]
    } else {
        vec![layout::group(
            "MENU BAR",
            vec![
                layout::switch_row("Menu bar", |m: &mut theme::MenubarStyle| &mut m.bar),
                layout::form_row("Bar style", layout::pick(&[(MenubarKind::Glass, "Glass"), (MenubarKind::Solid, "Solid"), (MenubarKind::Fade, "Fade"), (MenubarKind::Clear, "None")], |m: &mut theme::MenubarStyle| &mut m.kind)),
                slide("Opacity", 0.0..=1.0, "", |m: &mut theme::MenubarStyle| &mut m.opacity),
                slide("Blur", 0.0..=30.0, "", |m: &mut theme::MenubarStyle| &mut m.blur),
                slide("Height", 34.0..=44.0, " px", |m: &mut theme::MenubarStyle| &mut m.height),
                layout::switch_row("Bottom border line", |m: &mut theme::MenubarStyle| &mut m.border),
                layout::switch_row("Logo and app name", |m: &mut theme::MenubarStyle| &mut m.show_title),
            ],
        )]
    };
    show_page(ui, x, y, cw, "Menu Bar", groups, &mut ctx.theme.menubar);
}

/// What is on the desktop itself, and how programs are started from it.
fn page_desktop(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    use theme::LauncherKind as Kind;
    struct S<'s> {
        kind: &'s mut Kind,
        desk: &'s mut crate::desktop::DesktopPrefs,
    }
    let mut st = S { kind: &mut ctx.theme.launcher.style, desk: &mut ctx.cfg.desktop };
    let kinds = [(Kind::Launchpad, "Launchpad"), (Kind::StartMenuWin11, "Start (Fluent)"), (Kind::StartMenuWin7, "Start (Aero)"), (Kind::Plasma, "Plasma"), (Kind::Figlet, "Search only")];
    let groups = vec![
        layout::group("STARTING PROGRAMS", vec![layout::form_row("Apps menu", layout::pick(&kinds, |s: &mut S| &mut *s.kind)), layout::note("Alt+Space opens the apps menu. The search (Figlet) is always on Super+S.")]),
        layout::group("ICONS", vec![layout::switch_row("Icons on the desktop", |s: &mut S| &mut s.desk.show), slide("Desktop icon size", 32.0..=128.0, " px", |s: &mut S| &mut s.desk.icon_size)]),
    ];
    show_page(ui, x, y, cw, "Desktop", groups, &mut st);
    st.desk.icon_size = st.desk.icon_size.round();
}

fn page_windows(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    use theme::{BarMaterial, BodyTone, ButtonColors, ButtonOrder, ButtonShape, ButtonSide, FrameStyle, GlyphShow, MarkSet, MaxControls, TitleIcon};
    struct S<'s> {
        w: &'s mut theme::WindowStyle,
        corners: &'s mut f32,
        shadow: f32,
        start: Option<DecoKind>,
        tabs: &'s mut bool,
    }
    let before = ctx.theme.window.decoration;
    let custom = before == DecoKind::Custom;
    let (hides, max_controls, title_icon) = (ctx.theme.window.hide_title_max, ctx.theme.window.max_controls, ctx.theme.window.title_icon);
    let shadow = ctx.theme.window.shadow[0];
    let mut st = S { w: &mut ctx.theme.window, corners: &mut ctx.theme.ui.corners, shadow, start: None, tabs: &mut ctx.cfg.window_tabs };
    let decos = [(DecoKind::Mac, "Mac"), (DecoKind::Win11, "Win 11"), (DecoKind::Aero, "Aero"), (DecoKind::Minimal, "None"), (DecoKind::Custom, "Custom")];
    let sides = [(ButtonSide::Left, "Left"), (ButtonSide::Right, "Right")];
    let shapes = [(ButtonShape::Circle, "Circle"), (ButtonShape::Rounded, "Rounded"), (ButtonShape::Square, "Square"), (ButtonShape::Pill, "Pill"), (ButtonShape::Dot, "Dot"), (ButtonShape::Flat, "Flat"), (ButtonShape::Bar, "Bar")];
    let colours = [(ButtonColors::Traffic, "Traffic"), (ButtonColors::Accent, "Accent"), (ButtonColors::Mono, "Mono"), (ButtonColors::CloseRed, "Red close")];
    let shown = [(GlyphShow::Hover, "On hover"), (GlyphShow::Always, "Always"), (GlyphShow::Never, "Never")];
    let mut groups = vec![layout::group(
        "TITLE BAR",
        vec![
            layout::form_row("Title bar style", layout::pick(&decos, |s: &mut S| &mut s.w.decoration)),
            layout::switch_row("Jelly buttons", |s: &mut S| &mut s.w.jelly_buttons),
            // a few things a title bar does not usually do
            layout::switch_row("Glowing lights", |s: &mut S| &mut s.w.glow),
            layout::switch_row("Calm windows in the back", |s: &mut S| &mut s.w.calm),
            slide("Colour of each program", 0.0..=1.0, "", |s: &mut S| &mut s.w.app_tint),
        ],
    )];
    if custom {
        // ---- the constructor
        let mut starts: Vec<Node<S>> = [(DecoKind::Mac, "Mac"), (DecoKind::Win11, "Windows"), (DecoKind::Gnome, "GNOME"), (DecoKind::Aero, "Aero")].into_iter().map(|(kind, name)| layout::button(name, move |s: &mut S| s.start = Some(kind))).collect();
        starts.push(layout::spacer());
        groups.push(layout::group(
            "BUTTONS",
            vec![
                layout::form_row("Start from", layout::row(starts).gap(8.0)),
                layout::form_row("Side", layout::pick(&sides, |s: &mut S| &mut s.w.frame.side)),
                layout::form_row("Order from the edge", layout::pick(&[(ButtonOrder::CloseMinMax, "x – +"), (ButtonOrder::CloseMaxMin, "x + –"), (ButtonOrder::MinMaxClose, "– + x"), (ButtonOrder::MinCloseMax, "– x +")], |s: &mut S| &mut s.w.frame.order)),
                layout::form_row("Shape", layout::pick(&shapes, |s: &mut S| &mut s.w.frame.shape)),
                layout::form_row("Colours", layout::pick(&colours, |s: &mut S| &mut s.w.frame.colors)),
                layout::form_row("Icons", layout::pick(&shown, |s: &mut S| &mut s.w.frame.glyphs)),
                slide("Size", 10.0..=52.0, " px", |s: &mut S| &mut s.w.frame.button),
                slide("Gap", 0.0..=24.0, " px", |s: &mut S| &mut s.w.frame.gap),
            ],
        ));
        groups.push(layout::group(
            "BAR AND FRAME",
            vec![
                layout::form_row("Bar", layout::pick(&[(BarMaterial::Body, "As window"), (BarMaterial::Tone, "Tinted"), (BarMaterial::Accent, "Accent"), (BarMaterial::Glass, "Glass")], |s: &mut S| &mut s.w.frame.bar)),
                layout::form_row("Window colour", layout::pick(&[(BodyTone::Auto, "Follow theme"), (BodyTone::Light, "Light"), (BodyTone::Dark, "Dark")], |s: &mut S| &mut s.w.frame.body)),
                slide("Frame thickness", 0.0..=14.0, " px", |s: &mut S| &mut s.w.frame.border),
                slide("Title size", 10.0..=18.0, " px", |s: &mut S| &mut s.w.frame.title_size),
                layout::switch_row("Bold title", |s: &mut S| &mut s.w.frame.title_bold),
                layout::switch_row("Hairline outline", |s: &mut S| &mut s.w.frame.outline),
                layout::form_row("Title position", layout::pick(&[(theme::TitleAlign::Left, "Left"), (theme::TitleAlign::Center, "Centre")], |s: &mut S| &mut s.w.title_align)),
            ],
        ));
    }
    // (everything rounded follows the corners: windows, panels, buttons, the programs' own controls)
    let shape = vec![
        slide("Corner radius", 0.0..=32.0, " px", |s: &mut S| &mut s.w.radius),
        slide("Corner smoothing", 0.0..=1.0, "", |s: &mut S| &mut *s.corners),
        slide("Title bar height", 24.0..=52.0, " px", |s: &mut S| &mut s.w.titlebar),
        slide("Content opacity", 0.3..=1.0, "", |s: &mut S| &mut s.w.client_opacity),
        slide("Shadow strength", 0.0..=0.8, "", |s: &mut S| &mut s.shadow),
        slide("Outline", 0.0..=0.4, "", |s: &mut S| &mut s.w.outline),
    ];
    groups.push(layout::group("SHAPE", shape));
    let mut maxed = vec![slide("Gap around maximized", 0.0..=60.0, " px", |s: &mut S| &mut s.w.max_gap), layout::switch_row("Hide the title bar when maximized", |s: &mut S| &mut s.w.hide_title_max)];
    if hides {
        maxed.push(layout::form_row("Buttons of a maximized window", layout::pick(&[(MaxControls::MenuBar, "In the menu bar"), (MaxControls::Corner, "Magic corner"), (MaxControls::Strip, "Thin strip")], |s: &mut S| &mut s.w.max_controls)));
        if max_controls != MaxControls::MenuBar {
            maxed.push(layout::form_row("Corner", layout::pick(&sides, |s: &mut S| &mut s.w.max_marks.side)));
            maxed.push(layout::form_row("Buttons", layout::pick(&[(MarkSet::Close, "Close"), (MarkSet::CloseMin, "Close, minimize"), (MarkSet::All, "All three")], |s: &mut S| &mut s.w.max_marks.set)));
            maxed.push(layout::form_row("Mark shape", layout::pick(&[(ButtonShape::Circle, "Circle"), (ButtonShape::Rounded, "Rounded"), (ButtonShape::Square, "Square"), (ButtonShape::Pill, "Pill"), (ButtonShape::Dot, "Dot"), (ButtonShape::Bar, "Line")], |s: &mut S| &mut s.w.max_marks.shape)));
            maxed.push(layout::form_row("Mark colours", layout::pick(&[(ButtonColors::Traffic, "Traffic"), (ButtonColors::CloseRed, "Red close"), (ButtonColors::Accent, "Accent"), (ButtonColors::Mono, "Mono")], |s: &mut S| &mut s.w.max_marks.colors)));
            maxed.push(layout::form_row("Mark icons", layout::pick(&shown, |s: &mut S| &mut s.w.max_marks.glyphs)));
            maxed.push(slide("Mark size", 5.0..=22.0, " px", |s: &mut S| &mut s.w.max_marks.size));
            if max_controls == MaxControls::Strip {
                maxed.push(slide("Strip height", 1.0..=14.0, " px", |s: &mut S| &mut s.w.max_marks.strip));
            } else {
                maxed.push(slide("Hot corner size", 2.0..=64.0, " px", |s: &mut S| &mut s.w.max_marks.corner));
                maxed.push(layout::switch_row("Glass plate under the buttons", |s: &mut S| &mut s.w.max_marks.plate));
            }
            maxed.push(layout::switch_row("Grow under the pointer", |s: &mut S| &mut s.w.max_marks.grow));
        }
    }
    groups.push(layout::group("MAXIMIZED", maxed));
    let mut icon = vec![layout::form_row("App icon in the title bar", layout::pick(&[(TitleIcon::None, "Off"), (TitleIcon::Left, "Left"), (TitleIcon::Title, "By the title"), (TitleIcon::Right, "Right")], |s: &mut S| &mut s.w.title_icon))];
    if title_icon != TitleIcon::None {
        icon.push(slide("App icon size", 12.0..=26.0, " px", |s: &mut S| &mut s.w.title_icon_size));
    }
    groups.push(layout::group("APP ICON", icon));
    groups.push(layout::group(
        "TABS",
        vec![
            layout::switch_row("Open new windows of a program as tabs", |s: &mut S| &mut *s.tabs),
            layout::note("Drop a window on the title bar of another one of the same program to join them; pull a tab out to part them."),
        ],
    ));
    groups.push(layout::note("Windows already open keep their frame until the next theme change."));
    show_page(ui, x, y, cw, "Windows", groups, &mut st);

    let S { w, shadow: sh, start, .. } = st;
    if let Some(kind) = start {
        w.frame = FrameStyle::from_kind(kind);
        ui.changed = true;
    }
    // choosing Custom starts from the frame that was in use, so nothing jumps
    if before != w.decoration && w.decoration == DecoKind::Custom {
        w.frame = FrameStyle::from_kind(before);
    }
    // (only when moved: the theme's own unfocused and tight shadows stay as they are until then)
    if sh != w.shadow[0] {
        w.shadow[0] = sh;
        w.shadow_idle[0] = sh * 0.52;
        w.shadow_near[0] = sh * 0.53;
        w.shadow_near_idle[0] = sh * 0.33;
    }
}

fn page_tiling(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    struct S<'s> {
        all: bool,
        t: &'s mut crate::tiling::TilingPrefs,
    }
    let all = !ctx.cfg.tiling.desks.is_empty();
    let mut st = S { all, t: &mut ctx.cfg.tiling };
    let mut lines = vec![layout::switch_row("Windows arrange themselves", |s: &mut S| &mut s.all)];
    if all {
        lines.push(slide("Space between", 0.0..=32.0, "px", |s: &mut S| &mut s.t.gap));
        lines.push(layout::switch_row("Title bars", |s: &mut S| &mut s.t.titles));
        lines.push(layout::switch_row("One status bar, no Dock", |s: &mut S| &mut s.t.bar));
    }
    lines.push(layout::note("Super+T turns tiling for one desktop. Arrows move the focus, with Shift the window, with Ctrl a border."));
    show_page(ui, x, y, cw, "Tiling", vec![layout::group("TILING", lines)], &mut st);
    // (here for every desktop at once; Super+T turns one desktop)
    if st.all != all {
        st.t.desks = if st.all { (0..crate::tiling::WORKSPACES).collect() } else { Vec::new() };
    }
}

/// The room an effect's row keeps for its switch, its slider and the number.
const EFFECT_CONTROLS: f32 = 44.0 + 8.0 + 50.0 + 58.0;

/// Words (lower case) that find a page in the sidebar search besides its name.
fn page_keywords(page: Page) -> &'static str {
    match page {
        Page::General => "language shortcuts screenshots power sleep lock idle weather city sidebar scroll",
        Page::Themes => "template preset import export share save theme gnome fluent aero jelly",
        Page::Displays => "monitor screen resolution scale refresh rate hdr arrangement",
        Page::Appearance => "light dark mode accent colour color highlight wallpaper tint",
        Page::Glass => "blur refraction rim dispersion tint saturation bezel material paper wood clay",
        Page::Panels => "bar dock taskbar widget menu bar tray clock start fettle control center quick settings controls lists over column sheet beside in place grow backing under",
        Page::Wallpaper => "background picture image live shader parallax depth layers pointer mouse",
        Page::Layout => "layout shell taskbar dock icon size magnify bloom",
        Page::MenuBar => "menu bar top bar style height opacity blur logo app name",
        Page::Desktop => "launcher figlet launchpad start menu desktop icons size",
        Page::Windows => "title bar buttons frame border corner radius squircle smoothing continuous shadow opacity traffic lights decoration custom",
        Page::Animations => "motion speed jelly genie minimize open close effects sounds volume transition parallax wallpaper pointer mouse start intro",
        Page::Keys => "keyboard shortcut keys layout run program",
        Page::Phone => "phone android memrium link notifications calls messages sms pair twin",
        Page::Mouse => "mouse pointer speed acceleration adaptive flat scroll natural left-handed",
        Page::Touchpad => "touchpad trackpad tap click scroll natural fingers test gestures three finger swipe",
        Page::Cursor => "cursor theme size look colour outline shadow shape arrow hand text edges loading busy starting program launch icon bounce hide typing smooth morph animate shake find custom build sliders navigator",
        Page::Icons => "icon shape plate tile padding theme",
        Page::About => "version info credits",
        Page::Notifications => "notification toast do not disturb dnd corner position time",
        Page::Osd => "osd on-screen indicator volume brightness keys bar pill popup hud media",
        Page::Privacy => "privacy search by meaning semantic index photos screenshots camera gestures hand thumbs up like peace reactions effects confetti indicator dot permission microphone",
        Page::DateTime => "clock time date 24 hour seconds calendar week monday sunday format",
        Page::Sound => "volume mute speaker output sound effects audio",
        Page::Network => "wifi wi-fi wireless bluetooth internet connection",
        Page::Power => "battery power profile saver performance sleep suspend lock screen off idle health charge",
        Page::Programs => "programs apps rules per program opacity frost blur dark light font popup menu tooltip density slide highlight qt gtk kde other",
        Page::Controls => "controls style file sliders switches buttons check boxes radio text fields roundness shape gtk theme",
        Page::Tiling => "tiling tile arrange windows automatically gap status bar i3 sway hyprland",
    }
}

fn page_animations(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    use theme::{AnimStyle as A, SwitchAnim};
    let enabled = ctx.theme.animations.enabled;
    // one effect: its name, whether it plays, and how fast
    fn effect<'a>(id: &'static str, label: &'static str, enabled: bool) -> Node<'a, A> {
        layout::custom(0.0, 30.0, move |ui, r, an: &mut A| {
            let mut e = an.effects.get(id).copied().unwrap_or_else(|| theme::default_effect(id));
            let before = e;
            let (ink, mid) = (ui.ink, r[1] + r[3] / 2.0);
            let left = r[0] + r[2] - EFFECT_CONTROLS;
            // (a long name takes two lines)
            let lines = general::wrapped(ui, label, 12.0, left - r[0] - 8.0);
            general::lines_at(ui, r[0], mid, &lines, 12.0, if enabled { 0.92 } else { 0.45 });
            ui.toggle(left, mid - 12.0, &mut e.on);
            if e.on {
                ui.slider([left + 52.0, mid - 10.0, 50.0, 20.0], &mut e.speed, 0.25, 3.0, "x");
            } else {
                ui.text(left + 52.0, mid + 4.5, "off", 12.0, false, ink, 0.4, Align::Left);
            }
            if e != before {
                if e == theme::default_effect(id) {
                    an.effects.remove(id);
                } else {
                    an.effects.insert(id.to_string(), e);
                }
            }
        })
    }
    let mut kinds: Vec<(&str, Vec<Node<A>>)> = Vec::new();
    for (g, id, label) in theme::EFFECTS {
        if kinds.last().is_none_or(|k| k.0 != *g) {
            kinds.push((g, Vec::new()));
        }
        kinds.last_mut().expect("just pushed").1.push(effect(id, label, enabled));
    }
    let cards: Vec<Node<A>> = kinds.into_iter().map(|(g, lines)| layout::group(g.to_uppercase(), lines)).collect();
    let groups = vec![
        layout::card(layout::column(vec![layout::switch_row("Animations", |a: &mut A| &mut a.enabled), slide("Speed of all", 0.25..=3.0, "x", |a: &mut A| &mut a.speed)])),
        layout::grid(330.0, cards).gap(24.0),
        layout::group(
            "LIGHT / DARK SWITCH",
            vec![
                layout::form_row("How", layout::pick(&[(SwitchAnim::Circle, "Circle"), (SwitchAnim::Fade, "Fade"), (SwitchAnim::None, "None")], |a: &mut A| &mut a.switch)),
                slide("Duration", 150.0..=2500.0, " ms", |a: &mut A| &mut a.switch_ms),
                layout::switch_row("Glowing edge", |a: &mut A| &mut a.rim),
            ],
        ),
        layout::group("SOUNDS", vec![layout::switch_row("Interface sounds", |a: &mut A| &mut a.sounds), slide("Volume", 0.0..=1.5, "", |a: &mut A| &mut a.sound_volume)]),
        layout::note("A switched-off animation does not play at all: what it moves jumps to where it ends."),
    ];
    show_page(ui, x, y, cw, "Animations", groups, &mut ctx.theme.animations);
}

/// Whether the "Ours" icon kind is offered on the icons page.
const SHOW_OWN_ICONS: bool = true;

/// A few of our icons to show the looks with: the usual apps first, when they were made, then any others.
fn own_sample() -> Vec<String> {
    let dir = crate::iconrender::theme_dir().join("64x64/apps");
    let mut made: Vec<String> = std::fs::read_dir(dir).map(|rd| rd.flatten().filter_map(|e| e.path().file_stem().map(|n| n.to_string_lossy().to_string())).collect()).unwrap_or_default();
    made.sort();
    let usual = ["system-file-manager", "org.kde.dolphin", "firefox", "internet-web-browser", "utilities-terminal", "org.kde.konsole", "preferences-system", "systemsettings"];
    let mut out: Vec<String> = usual.iter().filter(|u| made.iter().any(|m| m == *u)).map(|u| u.to_string()).collect();
    out.extend(made.into_iter().filter(|m| !m.contains(':')));
    let mut seen = std::collections::HashSet::new();
    out.retain(|n| seen.insert(n.clone()));
    out.truncate(4);
    out
}

/// Returns the rectangle where the live preview goes (drawn in the shell layer, see `icon_preview`).
fn page_icons(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) -> [f32; 4] {
    ui.text(x, y + 52.0, "Icons", 22.0, true, ui.ink, 0.97, Align::Left);
    let mut f = Form::new(x, y + 92.0, cw, 46.0);
    let accent = ctx.theme.accent;
    let icons = &mut ctx.theme.icons;
    // two kinds of icons: the simple ones of a pack on the shell's plate, and ours (made in Memrium Icons)
    ui.section(x, f.y - 6.0, "ICONS");
    f.skip(14.0);
    let own_ready = crate::iconrender::theme_dir().join("index.theme").is_file();
    let is_own = icons.is_own();
    let half = (cw - 10.0) / 2.0;
    for (i, (glyph, title, sub)) in [("layers", "Simple, with a plate", "A pack's icons on the shell's plate"), ("sparkles", "Ours", "Made in Memrium Icons, each with its own plate")].iter().enumerate() {
        if i == 1 && !SHOW_OWN_ICONS {
            continue;
        }
        let r = [x + i as f32 * (half + 10.0), f.y - 15.0, half, 64.0];
        let selected = is_own == (i == 1);
        let usable = i == 0 || own_ready;
        let hov = ui.hit(r) && usable;
        if hov {
            ui.want_cursor(chebrium::ui::Cursor::Pointer);
        }
        ui.plate(r, 12.0, false, hov);
        if selected {
            ui.fill([r[0] - 1.5, r[1] - 1.5, r[2] + 3.0, r[3] + 3.0], 13.0, accent, 0.9);
            ui.fill(r, 12.0, if ui.dark { [0.181, 0.181, 0.181] } else { [0.93, 0.95, 1.0] }, 1.0);
            ui.fill(r, 12.0, accent, 0.14);
        }
        let a = if usable { 1.0 } else { 0.4 };
        ui.glyph(r[0] + 26.0, r[1] + 32.0, 22.0, glyph, ui.ink, 0.8 * a);
        ui.text_raw(r[0] + 50.0, r[1] + 28.0, title, 13.5, true, ui.ink, 0.95 * a, Align::Left);
        let sub = if usable { sub } else { "Build the icons in Memrium Icons first" };
        ui.text_raw(r[0] + 50.0, r[1] + 47.0, sub, 11.0, false, ui.ink, 0.6 * a, Align::Left);
        if ui.click && hov && !selected {
            icons.use_own(i == 1);
            ui.changed = true;
        }
    }
    f.skip(74.0);
    // which look of our icons the shell shows: a card per look, with a few of our icons drawn in it
    if icons.is_own() {
        static OWN_SAMPLE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        let sample = OWN_SAMPLE.get_or_init(own_sample);
        let (cols, gap, card_h) = (4usize, 10.0, 82.0);
        let w = (cw - gap * (cols as f32 - 1.0)) / cols as f32;
        for (i, (key, name, theme)) in crate::theme::OWN_LOOKS.iter().enumerate() {
            let r = [x + (i % cols) as f32 * (w + gap), f.y - 12.0 + (i / cols) as f32 * (card_h + gap), w, card_h];
            let selected = icons.own_look == *key;
            let hov = ui.hit(r);
            if hov {
                ui.want_cursor(chebrium::ui::Cursor::Pointer);
            }
            ui.plate(r, 12.0, false, hov);
            if selected {
                ui.fill([r[0] - 1.5, r[1] - 1.5, r[2] + 3.0, r[3] + 3.0], 13.0, accent, 0.9);
                ui.fill(r, 12.0, if ui.dark { [0.181, 0.181, 0.181] } else { [0.93, 0.95, 1.0] }, 1.0);
                ui.fill(r, 12.0, accent, 0.14);
            }
            // the look that follows light and dark shows half its icons in each
            let n = sample.len().min(4);
            let sw = ((r[2] - 16.0) / 4.0).min(34.0);
            let start = r[0] + (r[2] - n as f32 * sw) / 2.0;
            for (k, icon) in sample.iter().take(n).enumerate() {
                let pack = match theme.is_empty() {
                    true if k < n / 2 => crate::theme::OWN_ICON_THEME.to_string(),
                    true => format!("{}-Dark", crate::theme::OWN_ICON_THEME),
                    false => theme.to_string(),
                };
                let id = format!("pack:{pack}:{icon}");
                let cell = [start + k as f32 * sw + 2.0, r[1] + 12.0, sw - 4.0, sw - 4.0];
                match (ctx.app_icon)(&id) {
                    Some(c) => ui.d.image(cell, 7.0, c),
                    None => {
                        ui.fill(cell, 7.0, ui.ink, 0.07);
                        ctx.want_icons.push(id);
                    }
                }
            }
            ui.text_raw(r[0] + r[2] / 2.0, r[1] + r[3] - 13.0, name, 12.0, selected, ui.ink, if selected { 1.0 } else { 0.8 }, Align::Center);
            if ui.click && hov && !selected {
                icons.own_look = key.to_string();
                ui.changed = true;
            }
        }
        f.skip(((crate::theme::OWN_LOOKS.len() + cols - 1) / cols) as f32 * (card_h + gap) + 4.0);
        // how the clear icons stand out of their glass (kept with the icons' glass, not in the theme)
        if icons.live_look() {
            use crate::iconrender::ClearStyle;
            static CLEAR: std::sync::OnceLock<std::sync::Mutex<ClearStyle>> = std::sync::OnceLock::new();
            let cell = CLEAR.get_or_init(|| {
                let t = crate::iconrender::GlassTune::load();
                std::sync::Mutex::new(if t.colour_clear { ClearStyle::Colour } else { t.clear })
            });
            let mut style = *cell.lock().unwrap();
            let opts = [(ClearStyle::Frost, "Frost"), (ClearStyle::Contrast, "Contrast"), (ClearStyle::Ink, "Ink"), (ClearStyle::Colour, "Colour"), (ClearStyle::Auto, "Auto")];
            if f.pick(ui, "Clear style", &mut style, &opts) {
                *cell.lock().unwrap() = style;
                crate::iconrender::set_clear(style);
            }
            f.note(ui, match style {
                ClearStyle::Frost => "The symbols take the colour of what is behind them",
                ClearStyle::Contrast => "White symbols with a shadow on smoky glass",
                ClearStyle::Ink => "Dark symbols on milky glass",
                ClearStyle::Colour => "The symbols keep their own colours",
                ClearStyle::Auto => "Frost, turning to Contrast over light pictures",
            }, true);
        }
    }
    f.pick(ui, "Shape", &mut icons.shape, &[(IconShape::None, "Original"), (IconShape::Squircle, "Squircle"), (IconShape::Circle, "Circle"), (IconShape::Rounded, "Rounded")]);
    if f.pick(ui, "Plate behind icons", &mut icons.plate, &[(Plate::None, "None"), (Plate::Glass, "Glass"), (Plate::Solid, "Solid"), (Plate::Tile, "Tile")]) && icons.plate == Plate::Tile && icons.padding < 0.04 {
        icons.padding = 0.16;
    }
    if icons.plate == Plate::Tile {
        f.pick(ui, "Tile colour", &mut icons.tile, &[(TileMode::Auto, "Auto"), (TileMode::Light, "Light"), (TileMode::Dark, "Dark"), (TileMode::Vivid, "Vivid")]);
    }
    f.slider(ui, "Inner padding", &mut icons.padding, 0.0, 0.4, "");
    // the icon pack app icons come from, a card per installed pack with a few of its icons (only for the simple icons:
    // ours bring their own)
    if !icons.is_own() {
        ui.section(x, f.y, "ICON PACK");
        f.skip(14.0);
        static PACKS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        // (the themes of our icons are chosen above, not among the packs)
        let packs = PACKS.get_or_init(|| crate::apps::installed_icon_themes().into_iter().filter(|n| !n.starts_with(crate::theme::OWN_ICON_THEME)).collect());
        const SAMPLE: [&str; 4] = ["system-file-manager", "internet-web-browser", "utilities-terminal", "preferences-system"];
        let (cols, gap, card_h) = (3usize, 10.0, 88.0);
        let card_w = (cw - gap * (cols as f32 - 1.0)) / cols as f32;
        let auto = icons.theme.is_empty() || icons.theme == "auto";
        // "Auto" first: the desktop's own pack
        let mut cards: Vec<(&str, &str)> = vec![("auto", "Follow the desktop")];
        cards.extend(packs.iter().map(|p| (p.as_str(), p.as_str())));
        for (i, (value, name)) in cards.iter().enumerate() {
            let r = [x + (i % cols) as f32 * (card_w + gap), f.y + (i / cols) as f32 * (card_h + gap) - 15.0, card_w, card_h];
            let selected = if *value == "auto" { auto } else { icons.theme == *value };
            let hov = ui.hit(r);
            if hov {
                ui.want_cursor(chebrium::ui::Cursor::Pointer);
            }
            ui.plate(r, 12.0, false, hov);
            if selected {
                ui.fill([r[0] - 1.5, r[1] - 1.5, r[2] + 3.0, r[3] + 3.0], 13.0, accent, 0.9);
                ui.fill(r, 12.0, if ui.dark { [0.181, 0.181, 0.181] } else { [0.93, 0.95, 1.0] }, 1.0);
                ui.fill(r, 12.0, accent, 0.14);
            }
            if *value == "auto" {
                ui.glyph(r[0] + r[2] / 2.0, r[1] + 32.0, 24.0, "monitor", ui.ink, 0.7);
            } else {
                let sw = 34.0;
                let start = r[0] + (r[2] - SAMPLE.len() as f32 * sw) / 2.0;
                for (k, icon) in SAMPLE.iter().enumerate() {
                    let id = format!("pack:{value}:{icon}");
                    let cell = [start + k as f32 * sw + 2.0, r[1] + 14.0, 30.0, 30.0];
                    match (ctx.app_icon)(&id) {
                        Some(c) => ui.d.image(cell, 7.0, c),
                        None => {
                            ui.fill(cell, 7.0, ui.ink, 0.07);
                            ctx.want_icons.push(id);
                        }
                    }
                }
            }
            ui.text_raw(r[0] + r[2] / 2.0, r[1] + r[3] - 14.0, name, 12.0, selected, ui.ink, if selected { 1.0 } else { 0.8 }, Align::Center);
            if ui.click && hov && !selected {
                icons.theme = value.to_string();
                ui.changed = true;
            }
        }
        f.skip(((cards.len() + cols - 1) / cols) as f32 * (card_h + gap) + 6.0);
    }
    let mut mono = icons.tint.is_some();
    let before = mono;
    f.toggle(ui, "One-colour icons", &mut mono);
    if mono != before {
        icons.tint = if mono { Some(accent) } else { None };
    }
    f.skip(14.0);
    ui.section(x, f.y, "PREVIEW");
    f.skip(20.0);
    let rect = [x, f.y, cw, 318.0];
    f.skip(rect[3] + 10.0);
    f.note(ui, "The preview updates live. App icons come from the icon theme above;", true);
    f.note(ui, "set per-app replacements under [override.icons.overrides] in config.toml.", true);
    rect
}

/// The icon preview: your apps in the current style, growing under the pointer, in several sizes, and in a Dock, a
/// notification and a list, as they will be used.
fn icon_preview(ui: &mut Ui, ctx: &SettingsCtx, r: [f32; 4], sp: &mut Vec<Panel>, sl: &mut Vec<Label>) {
    use crate::renderer::Panel as P;
    let theme: &Theme = ctx.theme;
    let ink = ui.ink;
    let apps = ctx.icons;
    if apps.is_empty() {
        sl.push(Label::new("No application icons loaded yet", r[0] + r[2] / 2.0, r[1] + 60.0, 13.0, false, ink, 0.55, Align::Center));
        return;
    }
    // a card behind everything, so the icons are seen on a plain ground
    let ground = if theme.dark { [0.0, 0.0, 0.0] } else { [1.0, 1.0, 1.0] };
    sp.push(P::solid(r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, r[2], r[3], 16.0, ground, ground).flat().alpha(if theme.dark { 0.22 } else { 0.45 }));
    // ---- the apps, in a row; the one under the pointer grows
    let n = apps.len().min(8);
    let slot = (r[2] - 40.0) / n as f32;
    let row_y = r[1] + 56.0;
    for (i, (cell, name)) in apps.iter().take(n).enumerate() {
        let cx = r[0] + 20.0 + slot * (i as f32 + 0.5);
        let hot = (ui.mouse[0] - cx).abs() < slot / 2.0 && (ui.mouse[1] - row_y).abs() < 52.0;
        let k = ui.ease(9100 + i as u64, if hot { 1.28 } else { 1.0 }, 16.0);
        let size = 52.0 * k;
        crate::theme::push_app_icon(theme, sp, cx, row_y - (k - 1.0) * 26.0, size, *cell, (0.22, 10.0, 4.0));
        let short: String = if name.chars().count() > 12 { name.chars().take(11).collect::<String>() + "…" } else { name.clone() };
        sl.push(Label::new(short, cx, row_y + 46.0, 11.5, false, ink, if hot { 0.95 } else { 0.6 }, Align::Center));
    }
    // ---- one icon in every size
    let (cell, _) = &apps[0];
    sl.push(Label::new("Sizes", r[0] + 20.0, r[1] + 118.0, 11.5, true, ink, 0.5, Align::Left));
    let mut x = r[0] + 40.0;
    for size in [16.0, 24.0, 32.0, 48.0, 64.0] {
        crate::theme::push_app_icon(theme, sp, x + size / 2.0, r[1] + 168.0 - size / 2.0 + 24.0, size, *cell, (0.16, 6.0, 2.0));
        sl.push(Label::new(format!("{size:.0}"), x + size / 2.0, r[1] + 206.0, 10.5, false, ink, 0.5, Align::Center));
        x += size + 26.0;
    }
    // ---- in use: a Dock, a notification, a list row
    let gy = r[1] + 238.0;
    let dock_w = 5.0 * 44.0 + 24.0;
    let dock_x = r[0] + 20.0;
    let mut dock = theme.glass.panel(dock_x + dock_w / 2.0, gy + 24.0, dock_w, 58.0, theme.dock.radius.min(22.0)).tinted([0.5, 0.55, 0.65, 0.20]);
    dock.fx[0] = dock.fx[0].max(14.0);
    sp.push(dock);
    for i in 0..5 {
        let (c, _) = &apps[i % apps.len()];
        crate::theme::push_app_icon(theme, sp, dock_x + 22.0 + i as f32 * 44.0 + 2.0, gy + 24.0, 38.0, *c, (0.2, 8.0, 3.0));
    }
    let tx = r[0] + 20.0 + dock_w + 28.0;
    let tw = r[2] - (tx - r[0]) - 20.0;
    let mut toast = theme.glass.panel(tx + tw / 2.0, gy + 24.0, tw.max(160.0), 58.0, 16.0).tinted(if theme.dark { [0.1, 0.1, 0.1, 0.7] } else { [0.96, 0.97, 1.0, 0.7] });
    toast.fx[0] = toast.fx[0].max(14.0);
    sp.push(toast);
    crate::theme::push_app_icon(theme, sp, tx + 30.0, gy + 24.0, 34.0, apps[apps.len() / 2].0, (0.16, 6.0, 2.0));
    sl.push(Label::new(apps[apps.len() / 2].1.clone(), tx + 56.0, gy + 20.0, 12.5, true, ink, 0.95, Align::Left));
    sl.push(Label::new("Your icons look like this in notifications", tx + 56.0, gy + 38.0, 11.0, false, ink, 0.6, Align::Left));
    let _ = ground;
}

fn page_about(ui: &mut Ui, x: f32, y: f32) {
    ui.text(x, y + 52.0, "About", 22.0, true, ui.ink, 0.97, Align::Left);
    let lines = [
        "Memrium: a configurable Wayland desktop.",
        "Glass renderer: wgpu. Protocol: smithay. Icons: Lucide.",
        "",
        "Themes are TOML files. Choose a template, then change anything:",
        "   Jelly Glass  |  Fluent  |  Aero",
        "",
        "Config:   ~/.config/memrium/config.toml",
        "Themes:   ~/.config/memrium/themes/*.toml",
        "Shortcuts: Super+S  search       Alt+Tab  switch window",
        "           Super+Q  close           Super+M  minimize",
    ];
    for (i, t) in lines.iter().enumerate() {
        ui.text(x, y + 100.0 + i as f32 * 24.0, t, 13.0, false, ui.ink, 0.8, Align::Left);
    }
    let _ = theme::config_dir;
}

/// Wallpaper kinds that exist (for the compositor's scanning code).
pub fn live_choices() -> Vec<WallItem> {
    // pictures the program draws itself come first, then the animated ones
    let drawn = crate::wallpapers::BUILTIN.iter().map(|(name, id, a, b)| WallItem { name: name.to_string(), spec: WallpaperSpec { kind: WallKind::Image, path: id.to_string() }, cell: None, colors: Some((*a, *b)) });
    drawn.chain([
        ("Aurora", "aurora", [0.05, 0.10, 0.30], [0.10, 0.80, 0.60]),
        ("Liquid Gradient", "liquid-gradient", [0.45, 0.25, 0.95], [0.95, 0.45, 0.60]),
        ("Ocean Waves", "ocean", [0.02, 0.18, 0.40], [0.20, 0.65, 0.85]),
        ("Starfield", "starfield", [0.01, 0.02, 0.08], [0.20, 0.25, 0.55]),
        ("Spectrum", "spectrum", [0.04, 0.02, 0.12], [0.90, 0.30, 0.75]),
        ("Pulse", "pulse", [0.02, 0.02, 0.10], [0.45, 0.35, 0.95]),
    ]
    .iter()
    .map(|(name, id, a, b)| WallItem { name: name.to_string(), spec: WallpaperSpec { kind: WallKind::Live, path: id.to_string() }, cell: None, colors: Some((*a, *b)) }))
    .collect()
}

/// A fill of `rc` that is rounded (by `radius`) only at those of its corners that are corners of the window `win`, so a
/// window's content keeps the window's rounded shape: a rounded box reaching past every side that is not on the window's
/// edge, cut back to `rc`.
fn window_fill(rc: [f32; 4], win: [f32; 4], radius: f32, color: [f32; 3], alpha: f32) -> crate::renderer::Panel {
    let on = |a: f32, b: f32| (a - b).abs() < 1.0;
    let g = if radius > 0.0 { 2.0 * radius } else { 0.0 };
    let x0 = if on(rc[0], win[0]) { rc[0] } else { rc[0] - g };
    let y0 = if on(rc[1], win[1]) { rc[1] } else { rc[1] - g };
    let x1 = if on(rc[0] + rc[2], win[0] + win[2]) { rc[0] + rc[2] } else { rc[0] + rc[2] + g };
    let y1 = if on(rc[1] + rc[3], win[1] + win[3]) { rc[1] + rc[3] } else { rc[1] + rc[3] + g };
    let p = crate::renderer::Panel::solid((x0 + x1) / 2.0, (y0 + y1) / 2.0, x1 - x0, y1 - y0, radius, color, color).flat().alpha(alpha);
    if g > 0.0 { p.cut_to(rc) } else { p }
}
