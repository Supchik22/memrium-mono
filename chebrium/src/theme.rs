//! The look of the desktop the program runs on, so it can follow it.
//!
//! The Memrium shell writes its current look to `~/.config/memrium/appearance.toml` (light or dark, the accent, the shape
//! of windows, the glass tint, the language) every time it changes. [`Appearance::load`] reads that file; the runtime
//! reads it again whenever it changes, so a program follows a theme switch while it is open. Without the file (the program
//! runs on another desktop) the defaults apply. `CHEBRIUM_APPEARANCE` names another file.

use crate::style::Style;
use std::path::PathBuf;
use std::time::SystemTime;

/// How the shell decorates windows: it decides what a program's own header looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Decor {
    #[default]
    Mac,
    Win11,
    Aero,
    Gnome,
    /// KDE Plasma's Breeze: minimise, maximise, close at the right, round hovers, a red close
    Kde,
    Minimal,
}

impl Decor {
    fn parse(s: &str) -> Decor {
        match s {
            "win11" => Decor::Win11,
            "aero" => Decor::Aero,
            "gnome" => Decor::Gnome,
            "kde" => Decor::Kde,
            "minimal" => Decor::Minimal,
            _ => Decor::Mac,
        }
    }
}

/// One of the window's three buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WinBtn {
    Close,
    Minimize,
    Maximize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChromeShape {
    Circle,
    Square,
    Rounded,
    Flat,
    Bar,
    /// a capsule, wider than tall
    Pill,
    /// a small dot that grows into the button under the pointer
    Dot,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChromeColors {
    Traffic,
    Accent,
    Mono,
    CloseRed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChromeGlyphs {
    Hover,
    Always,
    Never,
}

/// The window buttons exactly as the shell's theme lays them out (the compositor draws the same ones on windows that have
/// a frame of their own): a program that draws its own header takes the side, order, shape, colours and spacing from here
/// instead of guessing from the decoration name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chrome {
    /// the buttons are at the right edge of the window (else the left)
    pub right: bool,
    /// from the window's edge inwards
    pub order: [WinBtn; 3],
    pub shape: ChromeShape,
    pub colors: ChromeColors,
    pub glyphs: ChromeGlyphs,
    /// the plates are jelly, like the icons' (the desktop's "Jelly buttons")
    pub jelly: bool,
    /// the clickable rectangle of one button (a `Bar` one is as tall as the header whatever the height says)
    pub hit: [f32; 2],
    /// the drawn size of a round / square button inside it
    pub dot: f32,
    /// from the window's edge to the first button, and between two buttons
    pub margin: f32,
    pub gap: f32,
}

impl Chrome {
    /// How far the buttons reach into the header from their edge: a toolbar stays clear of it.
    pub fn room(&self) -> f32 {
        self.margin + 3.0 * self.hit[0] + 2.0 * self.gap + 10.0
    }

    fn parse(t: &toml::Table) -> Option<Chrome> {
        if !t.get("chrome").and_then(|v| v.as_bool()).unwrap_or(false) {
            return None;
        }
        let s = |k: &str| t.get(k).and_then(|v| v.as_str());
        let num = |k: &str| t.get(k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64))).map(|v| v as f32);
        let names = t.get("chrome_order")?.as_array()?;
        let mut order = [WinBtn::Close, WinBtn::Minimize, WinBtn::Maximize];
        for (i, n) in names.iter().take(3).enumerate() {
            order[i] = match n.as_str()? {
                "minimize" => WinBtn::Minimize,
                "maximize" => WinBtn::Maximize,
                _ => WinBtn::Close,
            };
        }
        Some(Chrome {
            right: s("chrome_side") == Some("right"),
            order,
            shape: match s("chrome_shape")? {
                "square" => ChromeShape::Square,
                "rounded" => ChromeShape::Rounded,
                "flat" => ChromeShape::Flat,
                "bar" => ChromeShape::Bar,
                "pill" => ChromeShape::Pill,
                "dot" => ChromeShape::Dot,
                _ => ChromeShape::Circle,
            },
            colors: match s("chrome_colors")? {
                "accent" => ChromeColors::Accent,
                "mono" => ChromeColors::Mono,
                "close_red" => ChromeColors::CloseRed,
                _ => ChromeColors::Traffic,
            },
            glyphs: match s("chrome_glyphs")? {
                "always" => ChromeGlyphs::Always,
                "never" => ChromeGlyphs::Never,
                _ => ChromeGlyphs::Hover,
            },
            jelly: t.get("chrome_jelly").and_then(|v| v.as_bool()).unwrap_or(false),
            hit: t.get("chrome_hit").and_then(floats::<2>)?,
            dot: num("chrome_dot")?,
            margin: num("chrome_margin")?,
            gap: num("chrome_gap")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub dark: bool,
    pub accent: [f32; 3],
    /// destructive buttons and errors
    pub danger: [f32; 3],
    /// corner radius of windows and height of the header of a window
    pub radius: f32,
    pub titlebar: f32,
    pub decor: Decor,
    /// how opaque the content of a window is (the rest lets the frosted glass show through)
    pub opacity: f32,
    /// the glass of the theme: rgb tint + strength, rgb + opacity of the border
    pub glass_tint: [f32; 4],
    pub glass_border: [f32; 4],
    /// how the theme's glass is made: blur, refraction and bezel (logical px), dispersion, rim light, rim sharpness, saturation
    pub glass_look: [f32; 7],
    /// the droplet glass of the shell's liquid style (`None`: another style, or an older shell): the vectors of
    /// `drop.wgsl`'s `DropP` in order, the last without its fourth number
    pub glass_drop: Option<[f32; 15]>,
    /// "auto" or a language code
    pub language: String,
    /// how the controls look
    pub controls: crate::style::Controls,
    /// the desktop shows a menu bar with the menus of the program in front (a program may leave its own menus to it)
    pub menubar: bool,
    /// running under another desktop (KDE, GNOME...): nobody frosts the glass or rounds the corners, so the window is
    /// opaque and rounds its own corners
    pub foreign: bool,
    /// how far rounded corners are smoothed into squircles, 0 (circular) .. 1 (see `canvas::set_corner_smoothing`)
    pub corners: f32,
    /// the theme's window buttons (`None`: this program is on another desktop, or the shell is older: use `decor`)
    pub chrome: Option<Chrome>,
}

impl Default for Appearance {
    fn default() -> Appearance {
        Appearance { dark: true, accent: [0.23, 0.55, 1.0], danger: crate::style::DANGER, radius: 22.0, titlebar: 40.0, decor: Decor::Mac, opacity: 0.84, glass_tint: [0.73, 0.84, 0.92, 0.11], glass_border: [0.0, 0.0, 0.0, 0.05], glass_look: [5.0, 26.0, 24.0, 0.04, 0.85, 1.0, 1.22], glass_drop: Some(crate::canvas::DROP), language: "auto".into(), controls: crate::style::Controls::default(), menubar: false, foreign: false, corners: 0.0, chrome: None }
    }
}

fn floats<const N: usize>(v: &toml::Value) -> Option<[f32; N]> {
    let a = v.as_array()?;
    if a.len() < N {
        return None;
    }
    let mut out = [0.0; N];
    for (i, x) in a.iter().take(N).enumerate() {
        out[i] = x.as_float().or_else(|| x.as_integer().map(|n| n as f64))? as f32;
    }
    Some(out)
}

/// Is the window on the Memrium shell? Its sessions say so in `XDG_CURRENT_DESKTOP`; its nested and headless displays
/// are the sockets `memrium-N`.
pub fn on_memrium() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|x| x.eq_ignore_ascii_case("memrium"))) || std::env::var("WAYLAND_DISPLAY").is_ok_and(|w| w.starts_with("memrium"))
}

/// How the windows of another desktop (the colon-separated `XDG_CURRENT_DESKTOP`) look: the buttons of its header and the
/// radius of its corners. `None` for a desktop this does not know (the shell's own look stays).
pub fn native_look(desktop: &str) -> Option<(Decor, f32)> {
    let has = |name: &str| desktop.split(':').any(|d| d.eq_ignore_ascii_case(name));
    if has("kde") || has("plasma") {
        Some((Decor::Kde, 8.0))
    } else if has("gnome") {
        Some((Decor::Gnome, 12.0))
    } else {
        None
    }
}

impl Appearance {
    /// Where the shell leaves it.
    pub fn path() -> PathBuf {
        if let Some(p) = std::env::var_os("CHEBRIUM_APPEARANCE") {
            return p.into();
        }
        crate::paths::config_dir().join("appearance.toml")
    }

    /// The file's last change, to notice a new look.
    pub fn stamp() -> Option<SystemTime> {
        let at = |p: PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        // (the user's style file too, so saving it restyles open programs)
        at(Self::path()).max(at(crate::stylesheet::active_path())).max(at(crate::stylesheet::choice_path()))
    }

    /// The shell's look; without its file (another desktop is running) the defaults, with an opaque window: only the Liquid
    /// shell frosts the glass behind a translucent window, elsewhere it would just look washed out.
    pub fn load() -> Appearance {
        let mut a = match std::fs::read_to_string(Self::path()) {
            Ok(t) => Self::parse(&t),
            Err(_) => Appearance { opacity: 1.0, ..Appearance::default() },
        };
        // the look file stays after the desktop is left: under another desktop the window is opaque all the same
        if !on_memrium() {
            a.opacity = 1.0;
            a.foreign = true;
            a.chrome = None;
            // a program that draws its own header there wears that desktop's buttons and corners, not the shell's
            if let Some((decor, radius)) = native_look(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()) {
                a.decor = decor;
                a.radius = radius;
            }
        }
        a
    }

    /// Anything missing or malformed keeps its default.
    pub fn parse(text: &str) -> Appearance {
        let mut a = Appearance::default();
        let Ok(t) = text.parse::<toml::Table>() else { return a };
        if let Some(v) = t.get("dark").and_then(|v| v.as_bool()) {
            a.dark = v;
        }
        if let Some(v) = t.get("accent").and_then(floats::<3>) {
            a.accent = v;
        }
        if let Some(v) = t.get("danger").and_then(floats::<3>) {
            a.danger = v;
        }
        let num = |k: &str| t.get(k).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64))).map(|v| v as f32);
        a.radius = num("radius").unwrap_or(a.radius);
        a.titlebar = num("titlebar").unwrap_or(a.titlebar);
        a.opacity = num("opacity").unwrap_or(a.opacity).clamp(0.0, 1.0);
        a.corners = num("corners").unwrap_or(a.corners).clamp(0.0, 1.0);
        if let Some(v) = t.get("decoration").and_then(|v| v.as_str()) {
            a.decor = Decor::parse(v);
        }
        if let Some(v) = t.get("glass_tint").and_then(floats::<4>) {
            a.glass_tint = v;
        }
        if let Some(v) = t.get("glass_border").and_then(floats::<4>) {
            a.glass_border = v;
        }
        if let Some(v) = t.get("glass_look").and_then(floats::<7>) {
            a.glass_look = v;
        }
        // (a shell's file, with its glass but without this, means a style that is no droplet)
        if t.get("glass_look").is_some() {
            a.glass_drop = t.get("glass_drop").and_then(floats::<15>);
        }
        if let Some(v) = t.get("language").and_then(|v| v.as_str()) {
            a.language = v.to_string();
        }
        if let Some(v) = t.get("controls").and_then(|v| v.as_str()) {
            a.controls.kind = crate::style::ControlKind::parse(v);
        }
        a.controls.depth = num("controls_depth").unwrap_or(a.controls.depth).clamp(0.0, 1.5);
        a.controls.round = num("controls_round").unwrap_or(a.controls.round).clamp(0.0, 1.0);
        a.controls.thickness = num("controls_thickness").unwrap_or(a.controls.thickness).clamp(0.0, 1.0);
        if let Some(v) = t.get("controls_flavour").and_then(|v| v.as_str()) {
            a.controls.flavour = crate::style::Flavour::parse(v);
        }
        for (i, p) in crate::style::PARTS.iter().enumerate() {
            if let Some(v) = t.get(&format!("controls_{}", p.0)).and_then(|v| v.as_str()) {
                a.controls.parts[i] = crate::style::part_look(i, v);
            }
        }
        if let Some(v) = t.get("controls_switch").and_then(|v| v.as_str()) {
            a.controls.switch = crate::style::SwitchLook::parse(v);
        }
        if let Some(v) = t.get("controls_accent").and_then(|v| v.as_bool()) {
            a.controls.accent_pick = v;
        }
        if let Some(v) = t.get("controls_multi").and_then(|v| v.as_bool()) {
            a.controls.multi = v;
        }
        // the chosen style file, when there is one, stands over the desktop's choice of controls
        if let Some(sheet) = crate::stylesheet::active() {
            a.controls = sheet.apply(a.controls);
        }
        a.chrome = Chrome::parse(&t);
        if let Some(v) = t.get("menubar").and_then(|v| v.as_bool()) {
            a.menubar = v;
        }
        a
    }

    /// Ink and accent for the widgets.
    pub fn style(&self) -> Style {
        Style::new(self.dark, self.accent).with_controls(self.controls)
    }

    /// The colour of a window's content: the glass of the theme, frosted by the shell behind it, as dense as the
    /// theme's window opacity says.
    pub fn background(&self) -> ([f32; 3], f32) {
        // an opaque look stays opaque; a glass one is a little thinner than the shell's own windows
        let thin = if self.opacity >= 0.999 { 0.0 } else if self.dark { 0.06 } else { 0.02 };
        let alpha = if self.opacity >= 0.999 { 1.0 } else { (self.opacity - thin).max(0.30) };
        // a style file may give the window a colour of its own
        if let Some(c) = self.controls.sheet.and_then(|s| s.rules(self.dark).window_bg.as_ref()) {
            return (c.resolve(self.accent, [0.0; 3]).0, alpha);
        }
        if self.dark {
            ([0.13, 0.13, 0.14], alpha)
        } else {
            ([0.97, 0.98, 1.0], alpha)
        }
    }

    /// A little lighter / darker than the background: bars and panels on top of it.
    pub fn panel(&self) -> [f32; 3] {
        if self.dark {
            [0.19, 0.19, 0.21]
        } else {
            [1.0, 1.0, 1.0]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::native_look;

    #[test]
    fn another_desktop_gets_its_own_window_buttons() {
        assert_eq!(native_look("KDE"), Some((Decor::Kde, 8.0)));
        assert_eq!(native_look("ubuntu:GNOME").map(|l| l.0), Some(Decor::Gnome));
        assert_eq!(native_look("sway"), None);
        assert_eq!(native_look(""), None);
    }

    use super::*;

    #[test]
    fn the_file_the_shell_writes_is_understood() {
        let a = Appearance::parse("dark = false\naccent = [0.21, 0.52, 0.89]\nradius = 12.0\ntitlebar = 46.0\ndecoration = \"gnome\"\nopacity = 0.94\nlanguage = \"uk\"\nglass_tint = [0.96, 0.96, 0.97, 0.8]\nglass_border = [0.0, 0.0, 0.0, 0.12]\n");
        assert!(!a.dark);
        assert_eq!((a.decor, a.radius, a.titlebar), (Decor::Gnome, 12.0, 46.0));
        assert_eq!(a.language, "uk");
        assert_eq!(a.glass_tint[3], 0.8);
        assert_eq!(a.accent, [0.21, 0.52, 0.89]);
    }

    #[test]
    fn missing_or_broken_input_keeps_the_defaults() {
        assert_eq!(Appearance::parse(""), Appearance::default());
        assert_eq!(Appearance::parse("this is { not toml"), Appearance::default());
        let a = Appearance::parse("dark = 3\naccent = [1.0]\nopacity = 7\n");
        assert_eq!(a.accent, Appearance::default().accent);
        assert_eq!(a.opacity, 1.0, "clamped");
    }

    #[test]
    fn a_dark_and_a_light_background_differ() {
        let dark = Appearance { dark: true, ..Default::default() };
        let light = Appearance { dark: false, ..Default::default() };
        assert!(dark.background().0[0] < light.background().0[0]);
    }
}
