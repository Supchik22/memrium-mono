//! Style files: the look of the controls written as a small part of CSS, as GTK and Qt themes are. Colours are kept as
//! expressions and worked out against the accent, the ink and light or dark when a widget draws, so one file serves every
//! theme. What is not understood is reported and left out; the built-in Memrium Design (`assets/memrium.css`) stands
//! under every file, so a broken one still gives whole windows.

use crate::style::{Controls, SwitchLook};
use crate::ui::texture::{from_oklch, oklch};
use std::collections::HashMap;

/// A colour as the file writes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Colour {
    Accent,
    /// the ink of the window
    Text,
    Rgb([f32; 3]),
    /// the hue of a colour at another lightness, its chroma held down
    Tone(Box<Colour>, f32, f32),
    Alpha(Box<Colour>, f32),
    Mix(Box<Colour>, Box<Colour>, f32),
}

impl Colour {
    /// (colour, alpha) for this accent and ink.
    pub fn resolve(&self, accent: [f32; 3], ink: [f32; 3]) -> ([f32; 3], f32) {
        match self {
            Colour::Accent => (accent, 1.0),
            Colour::Text => (ink, 1.0),
            Colour::Rgb(c) => (*c, 1.0),
            Colour::Tone(of, light, most) => {
                let (c, a) = of.resolve(accent, ink);
                let [_, chroma, hue] = oklch(c);
                (from_oklch([*light, (chroma * 0.35).min(*most), hue]), a)
            }
            Colour::Alpha(of, a) => (of.resolve(accent, ink).0, *a),
            Colour::Mix(a, b, k) => {
                let ((a, aa), (b, ba)) = (a.resolve(accent, ink), b.resolve(accent, ink));
                ([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k), aa + (ba - aa) * k)
            }
        }
    }
}

/// A colour, or a fade from `top` to `bottom`.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    pub top: Colour,
    pub bottom: Colour,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shadow {
    pub y: f32,
    pub blur: f32,
    pub colour: Colour,
}

/// How one kind of surface is made: its shadow, the line round it and what fills it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Boxed {
    pub background: Option<Paint>,
    pub border: Option<(f32, Paint)>,
    pub shadow: Option<Shadow>,
}

/// The selectors that are surfaces.
const BOXES: [&str; 18] = ["button.danger", "button.danger:hover", "button", "button:hover", "button.primary", "button.primary:hover", "field", "field:hover", "field:focus", "check", "check:checked", "container", "bed", "segmented", "segmented:selected", "knob", "row:hover", "row:selected"];

/// Everything a style says, for one of light and dark.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub roundness: f32,
    pub button: Colour,
    pub button_text: Colour,
    pub button_hover: Colour,
    pub primary: Colour,
    pub primary_text: Colour,
    pub primary_hover: Colour,
    /// index into `style::PARTS[0]`
    pub slider: u8,
    pub rail: f32,
    pub slider_colour: Colour,
    pub bed: Colour,
    pub knob: f32,
    pub gap: f32,
    pub switch: SwitchLook,
    pub container: Colour,
    pub border: Colour,
    pub radius: f32,
    pub check_bg: Colour,
    pub check_border: Colour,
    pub check_on: Colour,
    pub check_mark: Colour,
    pub check_radius: f32,
    pub field_bg: Colour,
    pub field_hover: Colour,
    pub field_focus: Colour,
    pub field_radius: f32,
    pub menu_bg: Colour,
    pub menu_border: Colour,
    pub menu_selected: Colour,
    pub menu_radius: f32,
    pub row_hover: Colour,
    pub row_selected: Colour,
    pub scroll_colour: Colour,
    pub scroll_width: f32,
    pub segment_bg: Colour,
    pub segment_selected: Colour,
    pub segment_text: Colour,
    /// what a style may add and Memrium Design does without: a window colour of its own, hairlines round buttons,
    /// fields and ticked boxes, a slider knob that is not the rail's colour
    pub window_bg: Option<Colour>,
    pub button_border: Option<Colour>,
    pub button_border_hover: Option<Colour>,
    pub field_border: Option<Colour>,
    pub knob_colour: Option<Colour>,
    pub knob_border: Option<Colour>,
    pub check_on_border: Option<Colour>,
    /// how fast the controls move: 1 as designed
    pub motion: f32,
    /// 0 .. 1: how much of the accent is in the colour of text and lines (and of the greys made from it); 1 as
    /// Memrium Design has it, 0 neutral
    pub ink_tint: f32,
    /// the family of the interface's text; empty: the desktop's own (read when a program starts)
    pub font: String,
    /// looks for particular places (`slider.volume { }`): see [`crate::ui::Ui::place`]
    pub places: Vec<Place>,
    /// the surfaces, by selector
    pub boxes: HashMap<String, Boxed>,
}

/// What a style says about the slider and the switch of one place in a program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub name: String,
    pub slider: Option<u8>,
    pub switch: Option<SwitchLook>,
    pub colour: Option<Colour>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    light: Rules,
    dark: Rules,
}

const BUILT_IN: &str = include_str!("../assets/memrium.css");

/// The themes the toolkit carries: what each says is laid over the built-in one.
pub const THEMES: [(&str, &str); 5] = [
    ("keys", include_str!("../assets/themes/keys.css")),
    ("flat", include_str!("../assets/themes/flat.css")),
    ("mono", include_str!("../assets/themes/mono.css")),
    ("jelly", include_str!("../assets/themes/jelly.css")),
    ("adwaita", include_str!("../assets/themes/adwaita.css")),
];

fn built_in(name: &str) -> Option<&'static str> {
    if name == BASE {
        return Some(BUILT_IN);
    }
    THEMES.iter().find(|t| t.0 == name).map(|t| t.1)
}

impl Sheet {
    /// The built-in Memrium Design.
    pub fn memrium() -> &'static Sheet {
        static SHEET: std::sync::OnceLock<Sheet> = std::sync::OnceLock::new();
        SHEET.get_or_init(|| Sheet::parse(BUILT_IN).0)
    }

    /// `css` over the built-in style, and what in it was not understood.
    pub fn parse(css: &str) -> (Sheet, Vec<String>) {
        let mut warnings = Vec::new();
        let blank = Colour::Text;
        let empty = Rules { roundness: 1.0, button: blank.clone(), button_text: blank.clone(), button_hover: blank.clone(), primary: Colour::Accent, primary_text: blank.clone(), primary_hover: Colour::Accent, slider: 0, rail: 10.0, slider_colour: Colour::Accent, bed: blank.clone(), knob: 16.0, gap: 3.0, switch: SwitchLook::Drop, container: blank.clone(), border: blank.clone(), radius: 22.0, check_bg: blank.clone(), check_border: blank.clone(), check_on: blank.clone(), check_mark: blank.clone(), check_radius: 8.0, field_bg: blank.clone(), field_hover: blank.clone(), field_focus: blank.clone(), field_radius: 8.0, menu_bg: blank.clone(), menu_border: blank.clone(), menu_selected: blank.clone(), menu_radius: 8.0, row_hover: blank.clone(), row_selected: blank.clone(), scroll_colour: blank.clone(), scroll_width: 8.0, segment_bg: blank.clone(), segment_selected: blank.clone(), segment_text: blank.clone(), window_bg: None, button_border: None, button_border_hover: None, field_border: None, knob_colour: None, knob_border: None, check_on_border: None, motion: 1.0, ink_tint: 1.0, font: String::new(), places: Vec::new(), boxes: HashMap::new() };
        let mut sheet = Sheet { light: empty.clone(), dark: empty };
        // the built-in first, so a file only says what it changes
        let own = css != BUILT_IN;
        let layers: &[&str] = if own { &[BUILT_IN, css] } else { &[BUILT_IN] };
        let mut quiet = Vec::new();
        let split: Vec<(String, String)> = layers.iter().enumerate().map(|(i, l)| split_dark(&strip_comments(l), if i + 1 == layers.len() { &mut warnings } else { &mut quiet })).collect();
        // all the colour names before any rule: a file may redefine one the built-in rules use
        let (mut light, mut dark) = (HashMap::new(), HashMap::new());
        for (plain, in_dark) in &split {
            defines(plain, &mut light);
            defines(plain, &mut dark);
            defines(in_dark, &mut dark);
        }
        for (i, (plain, in_dark)) in split.iter().enumerate() {
            let said = if i + 1 == split.len() { &mut warnings } else { &mut quiet };
            rules(plain, &light, &mut sheet.light, said);
            rules(plain, &dark, &mut sheet.dark, &mut Vec::new());
            rules(in_dark, &dark, &mut sheet.dark, said);
        }
        (sheet, warnings)
    }

    /// Every value worked out, for programs that do not read style files (the Qt style): flat TOML lines, the colours
    /// of light and of dark apart as `"r g b a"`, or `"accent a"` where a program's own accent should go.
    pub fn export(&self, accent: [f32; 3]) -> String {
        let mut out = String::new();
        for (dark, tag) in [(false, "light"), (true, "dark")] {
            let t = crate::design::Tonal::new(accent, dark);
            let r = self.rules(dark);
            let flat = |c: [f32; 3]| format!("{:.4} {:.4} {:.4} 1", c[0], c[1], c[2]);
            let said = |c: &Colour| match c {
                Colour::Accent => "accent 1".to_string(),
                Colour::Alpha(of, a) if **of == Colour::Accent => format!("accent {a:.3}"),
                _ => {
                    let (v, a) = c.resolve(accent, t.on_surface);
                    format!("{:.4} {:.4} {:.4} {a:.3}", v[0], v[1], v[2])
                }
            };
            for (name, value) in [
                ("check_bg", said(&r.check_bg)),
                ("check_border", said(&r.check_border)),
                ("check_on", said(&r.check_on)),
                ("check_mark", said(&r.check_mark)),
                ("field_bg", said(&r.field_bg)),
                ("field_focus", said(&r.field_focus)),
                ("menu_bg", said(&r.menu_bg)),
                ("menu_border", said(&r.menu_border)),
                ("menu_selected", said(&r.menu_selected)),
                ("row_hover", said(&r.row_hover)),
                ("row_selected", said(&r.row_selected)),
                ("scroll", said(&r.scroll_colour)),
                ("surface", flat(t.surface)),
                ("text", flat(t.on_surface)),
                ("muted", flat(t.on_surface_variant)),
                ("raised", flat(t.container_high)),
                ("button", said(&r.button)),
                ("button_text", said(&r.button_text)),
                ("button_hover", said(&r.button_hover)),
                ("primary", said(&r.primary)),
                ("primary_text", said(&r.primary_text)),
                ("primary_hover", said(&r.primary_hover)),
                ("slider", said(&r.slider_colour)),
                ("bed", said(&r.bed)),
                ("container", said(&r.container)),
                ("border", said(&r.border)),
            ] {
                // (a window colour of the style's own stands for the surface)
                let value = match (name, &r.window_bg) {
                    ("surface", Some(w)) => said(w),
                    _ => value,
                };
                out += &format!("style_{tag}_{name} = \"{value}\"\n");
            }
            for (name, c) in [("button_border", &r.button_border), ("button_border_hover", &r.button_border_hover), ("field_border", &r.field_border), ("knob", &r.knob_colour), ("knob_border", &r.knob_border), ("check_on_border", &r.check_on_border)] {
                if let Some(c) = c {
                    out += &format!("style_{tag}_{name}_colour = \"{}\"\n", said(c));
                }
            }
        }
        let r = self.rules(false);
        out += &format!("style_roundness = {:.3}\nstyle_rail = {:.1}\nstyle_knob = {:.1}\nstyle_gap = {:.1}\nstyle_radius = {:.1}\n", r.roundness, r.rail, r.knob, r.gap, r.radius);
        out += &format!("style_check_radius = {:.1}\nstyle_field_radius = {:.1}\nstyle_menu_radius = {:.1}\nstyle_scroll_width = {:.1}\n", r.check_radius, r.field_radius, r.menu_radius, r.scroll_width);
        out
    }

    pub fn rules(&self, dark: bool) -> &Rules {
        if dark { &self.dark } else { &self.light }
    }

    /// `base` with this theme on. What the user turns (depth, roundness, accents) stays as it is.
    pub fn apply(&'static self, mut base: Controls) -> Controls {
        base.slider = self.light.slider;
        base.switch = self.light.switch;
        base.sheet = self;
        // (what is drawn with no style at hand, such as the shell's own panels, takes the tint from here)
        crate::design::set_ink_tint(self.light.ink_tint);
        base
    }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        rest = rest[at + 2..].find("*/").map_or("", |end| &rest[at + 2 + end + 2..]);
    }
    out.push_str(rest);
    out
}

/// (everything outside `@dark { }`, everything inside it)
fn split_dark(css: &str, warnings: &mut Vec<String>) -> (String, String) {
    let (mut plain, mut dark) = (String::new(), String::new());
    let mut rest = css;
    while let Some(at) = rest.find("@dark") {
        plain.push_str(&rest[..at]);
        let body = &rest[at + 5..];
        let Some(open) = body.find('{') else {
            warnings.push("@dark has no block".into());
            return (plain, dark);
        };
        let mut depth = 0;
        let close = body.char_indices().skip(open).find(|&(_, c)| {
            depth += (c == '{') as i32 - (c == '}') as i32;
            depth == 0
        });
        let Some((close, _)) = close else {
            warnings.push("@dark is not closed".into());
            return (plain, dark);
        };
        dark.push_str(&body[open + 1..close]);
        rest = &body[close + 1..];
    }
    plain.push_str(rest);
    (plain, dark)
}

fn defines(css: &str, names: &mut HashMap<String, String>) {
    let mut rest = css;
    while let Some(at) = rest.find("@define-color") {
        let line = &rest[at + 13..];
        let end = line.find(';').unwrap_or(line.len());
        if let Some((name, value)) = line[..end].trim().split_once(char::is_whitespace) {
            names.insert(name.to_string(), value.trim().to_string());
        }
        rest = &line[end..];
    }
}

fn rules(css: &str, names: &HashMap<String, String>, into: &mut Rules, warnings: &mut Vec<String>) {
    // (the colour definitions are read apart)
    let mut body = String::new();
    let mut rest = css;
    while let Some(at) = rest.find("@define-color") {
        body.push_str(&rest[..at]);
        rest = rest[at..].find(';').map_or("", |e| &rest[at + e + 1..]);
    }
    body.push_str(rest);
    for block in body.split('}') {
        let Some((selector, declarations)) = block.split_once('{') else {
            if !block.trim().is_empty() {
                warnings.push(format!("not a rule: {}", block.trim()));
            }
            continue;
        };
        let selector = selector.split_whitespace().collect::<Vec<_>>().join(" ");
        for d in declarations.split(';').map(str::trim).filter(|d| !d.is_empty()) {
            if !d.split_once(':').is_some_and(|(k, v)| set(into, &selector, k.trim(), v.trim(), names)) {
                warnings.push(format!("{selector} {{ {d} }}"));
            }
        }
    }
}

/// One declaration; false when it is not understood.
fn set(r: &mut Rules, selector: &str, key: &str, value: &str, names: &HashMap<String, String>) -> bool {
    if let Some((widget, place)) = selector.split_once('.').filter(|(w, p)| (*w == "slider" || *w == "switch") && !p.is_empty()) {
        return set_place(r, widget, place, key, value, names);
    }
    if BOXES.contains(&selector) && matches!(key, "background" | "border" | "shadow") {
        return set_box(r, selector, key, value, names);
    }
    set_plain(r, selector, key, value, names)
}

/// A paint: a colour, or `gradient(top, bottom)`.
fn paint(value: &str, names: &HashMap<String, String>) -> Option<Paint> {
    if let Some(a) = call(value, "gradient") {
        let [top, bottom] = <[&str; 2]>::try_from(a).ok()?;
        return Some(Paint { top: colour(top, names, 0)?, bottom: colour(bottom, names, 0)? });
    }
    colour(value, names, 0).map(|c| Paint { top: c.clone(), bottom: c })
}

fn px(text: &str) -> Option<f32> {
    text.strip_suffix("px")?.parse().ok().filter(|v: &f32| (0.0..=60.0).contains(v))
}

/// `background: <paint>`, `border: [<width>px] <paint>`, `shadow: <x> <y> <blur> <colour>`; `none` takes one away.
fn set_box(r: &mut Rules, selector: &str, key: &str, value: &str, names: &HashMap<String, String>) -> bool {
    let mut b = r.boxes.get(selector).cloned().unwrap_or_default();
    match key {
        "background" => {
            let Some(p) = paint(value, names) else { return false };
            b.background = Some(p);
        }
        "border" if value == "none" => b.border = None,
        "border" => {
            let (width, rest) = value.split_once(' ').and_then(|(w, rest)| Some((px(w)?, rest.trim()))).unwrap_or((1.0, value));
            let Some(p) = paint(rest, names) else { return false };
            b.border = Some((width, p));
        }
        _ if value == "none" => b.shadow = None,
        _ => {
            let mut words = value.splitn(4, ' ');
            let (Some(_), Some(y), Some(blur), Some(rest)) = (words.next(), words.next().and_then(px), words.next().and_then(px), words.next()) else { return false };
            let Some(c) = colour(rest.trim(), names, 0) else { return false };
            b.shadow = Some(Shadow { y, blur, colour: c });
        }
    }
    r.boxes.insert(selector.to_string(), b);
    // (what reads single colours, the Qt style among them, takes the top of a fade)
    if key != "shadow" {
        let paint = if key == "border" { r.boxes[selector].border.as_ref().map(|b| b.1.top.clone()) } else { r.boxes[selector].background.as_ref().map(|p| p.top.clone()) };
        if let Some(c) = paint {
            set_colour(r, selector, key, c);
        }
    }
    true
}

fn set_colour(r: &mut Rules, selector: &str, key: &str, c: Colour) {
    match (selector, key) {
        ("check", "background") => r.check_bg = c,
        ("check", "border") => r.check_border = c,
        ("check:checked", "background") => r.check_on = c,
        ("check:checked", "border") => r.check_on_border = Some(c),
        ("field", "background") => r.field_bg = c,
        ("field", "border") => r.field_border = Some(c),
        ("field:hover", "background") => r.field_hover = c,
        ("field:focus", "border") => r.field_focus = c,
        ("row:hover", "background") => r.row_hover = c,
        ("row:selected", "background") => r.row_selected = c,
        ("segmented", "background") => r.segment_bg = c,
        ("segmented:selected", "background") => r.segment_selected = c,
        ("button", "background") => r.button = c,
        ("button", "border") => r.button_border = Some(c),
        ("button:hover", "background") => r.button_hover = c,
        ("button:hover", "border") => r.button_border_hover = Some(c),
        ("button.primary", "background") => r.primary = c,
        ("button.primary:hover", "background") => r.primary_hover = c,
        ("container", "background") => r.container = c,
        ("container", "border") => r.border = c,
        _ => {}
    }
}

fn set_plain(r: &mut Rules, selector: &str, key: &str, value: &str, names: &HashMap<String, String>) -> bool {
    let percent = |slot: &mut f32| value.strip_suffix('%').and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| (0.0..=1000.0).contains(v)).map(|v| *slot = v / 100.0).is_some();
    let optional = |slot: &mut Option<Colour>| colour(value, names, 0).map(|c| *slot = Some(c)).is_some();
    let colour = |slot: &mut Colour| colour(value, names, 0).map(|c| *slot = c).is_some();
    let number = |slot: &mut f32, unit: &str| value.strip_suffix(unit).and_then(|v| v.trim().parse().ok()).filter(|v: &f32| (0.0..=200.0).contains(v)).map(|v| *slot = v).is_some();
    match (selector, key) {
        ("*", "roundness") => {
            let mut pc = 0.0;
            number(&mut pc, "%") && {
                r.roundness = (pc / 100.0).min(1.0);
                true
            }
        }
        ("*", "ink-tint") => percent(&mut r.ink_tint) && {
            r.ink_tint = r.ink_tint.clamp(0.0, 1.0);
            true
        },
        ("*", "motion") => percent(&mut r.motion) && {
            r.motion = r.motion.clamp(0.2, 5.0);
            true
        },
        ("*", "font") => {
            r.font = value.trim_matches(['"', '\'']).to_string();
            !r.font.is_empty()
        }
        ("check", "background") => colour(&mut r.check_bg),
        ("check", "border") => colour(&mut r.check_border),
        ("check", "radius") => number(&mut r.check_radius, "px"),
        ("check:checked", "background") => colour(&mut r.check_on),
        ("check:checked", "color") => colour(&mut r.check_mark),
        ("field", "background") => colour(&mut r.field_bg),
        ("field", "radius") => number(&mut r.field_radius, "px"),
        ("field:hover", "background") => colour(&mut r.field_hover),
        ("field:focus", "border") => colour(&mut r.field_focus),
        ("menu", "background") => colour(&mut r.menu_bg),
        ("menu", "border") => colour(&mut r.menu_border),
        ("menu", "radius") => number(&mut r.menu_radius, "px"),
        ("menu:selected", "background") => colour(&mut r.menu_selected),
        ("row:hover", "background") => colour(&mut r.row_hover),
        ("row:selected", "background") => colour(&mut r.row_selected),
        ("scrollbar", "color") => colour(&mut r.scroll_colour),
        ("scrollbar", "width") => number(&mut r.scroll_width, "px"),
        ("segmented", "background") => colour(&mut r.segment_bg),
        ("segmented:selected", "background") => colour(&mut r.segment_selected),
        ("segmented:selected", "color") => colour(&mut r.segment_text),
        ("window", "background") => optional(&mut r.window_bg),
        ("button", "border") => optional(&mut r.button_border),
        ("button:hover", "border") => optional(&mut r.button_border_hover),
        ("field", "border") => optional(&mut r.field_border),
        ("slider knob", "color") => optional(&mut r.knob_colour),
        ("slider knob", "border") => optional(&mut r.knob_border),
        ("check:checked", "border") => optional(&mut r.check_on_border),
        ("button", "background") => colour(&mut r.button),
        ("button", "color") => colour(&mut r.button_text),
        ("button:hover", "background") => colour(&mut r.button_hover),
        ("button.primary", "background") => colour(&mut r.primary),
        ("button.primary", "color") => colour(&mut r.primary_text),
        ("button.primary:hover", "background") => colour(&mut r.primary_hover),
        ("slider", "look") => crate::style::SLIDERS.iter().position(|l| l.0 == value).map(|i| r.slider = i as u8).is_some(),
        ("slider", "rail") => number(&mut r.rail, "px"),
        ("slider", "color") => colour(&mut r.slider_colour),
        ("slider", "bed") => colour(&mut r.bed),
        ("slider knob", "size") => number(&mut r.knob, "px"),
        ("slider knob", "gap") => number(&mut r.gap, "px"),
        ("switch", "look") => SwitchLook::ALL.into_iter().find(|l| l.name() == value).map(|l| r.switch = l).is_some(),
        ("container", "background") => colour(&mut r.container),
        ("container", "border") => colour(&mut r.border),
        ("container", "radius") => number(&mut r.radius, "px"),
        _ => false,
    }
}

fn set_place(r: &mut Rules, widget: &str, name: &str, key: &str, value: &str, names: &HashMap<String, String>) -> bool {
    let mut place = r.places.iter().find(|p| p.name == name).cloned().unwrap_or_else(|| Place { name: name.into(), ..Place::default() });
    let understood = match (widget, key) {
        ("slider", "look") => crate::style::SLIDERS.iter().position(|l| l.0 == value).map(|i| place.slider = Some(i as u8)).is_some(),
        ("slider", "color") => colour(value, names, 0).map(|c| place.colour = Some(c)).is_some(),
        ("switch", "look") => SwitchLook::ALL.into_iter().find(|l| l.name() == value).map(|l| place.switch = Some(l)).is_some(),
        _ => false,
    };
    if understood {
        r.places.retain(|p| p.name != name);
        r.places.push(place);
    }
    understood
}

/// The arguments of `name(...)`, split at the commas that are not inside another call.
fn call<'a>(text: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let inner = text.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')')?;
    let (mut depth, mut from, mut out) = (0, 0, Vec::new());
    for (i, c) in inner.char_indices() {
        depth += (c == '(') as i32 - (c == ')') as i32;
        if c == ',' && depth == 0 {
            out.push(inner[from..i].trim());
            from = i + 1;
        }
    }
    out.push(inner[from..].trim());
    Some(out)
}

fn fraction(text: &str) -> Option<f32> {
    match text.strip_suffix('%') {
        Some(p) => p.trim().parse::<f32>().ok().map(|v| v / 100.0),
        None => text.parse().ok(),
    }
}

fn colour(text: &str, names: &HashMap<String, String>, depth: u8) -> Option<Colour> {
    // (a name that leads back to itself ends here)
    if depth > 8 {
        return None;
    }
    let sub = |t: &str| colour(t, names, depth + 1).map(Box::new);
    match text {
        "accent" => return Some(Colour::Accent),
        "text" => return Some(Colour::Text),
        "white" => return Some(Colour::Rgb([1.0; 3])),
        "black" => return Some(Colour::Rgb([0.0; 3])),
        _ => {}
    }
    if let Some(hex) = text.strip_prefix('#') {
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
        return Some(Colour::Rgb([byte(0)?, byte(2)?, byte(4)?]));
    }
    if let Some(a) = call(text, "rgb") {
        let [r, g, b] = <[&str; 3]>::try_from(a).ok()?;
        let n = |v: &str| v.parse::<f32>().ok().map(|v| v / 255.0);
        return Some(Colour::Rgb([n(r)?, n(g)?, n(b)?]));
    }
    if let Some(a) = call(text, "tone") {
        let [of, light, chroma] = <[&str; 3]>::try_from(a).ok()?;
        return Some(Colour::Tone(sub(of)?, fraction(light)?, fraction(chroma)?));
    }
    if let Some(a) = call(text, "alpha") {
        let [of, k] = <[&str; 2]>::try_from(a).ok()?;
        return Some(Colour::Alpha(sub(of)?, fraction(k)?));
    }
    if let Some(a) = call(text, "mix") {
        let [x, y, k] = <[&str; 3]>::try_from(a).ok()?;
        return Some(Colour::Mix(sub(x)?, sub(y)?, fraction(k)?));
    }
    names.get(text).and_then(|v| colour(v, names, depth + 1))
}

/// The theme other toolkits should wear: the chosen one, when one is.
pub fn for_desktop() -> Option<&'static Sheet> {
    active()
}

/// Memrium Design's own name: the one style the toolkit carries inside, so there is always something to stand on.
/// Every other style is a file (see [`dirs`]) that says only how it differs from this one.
pub const BASE: &str = "memrium";

/// No style file: the controls as the desktop's own settings say.
pub const OFF: &str = "off";

/// Where the user's own style file is.
pub fn user_path() -> std::path::PathBuf {
    crate::paths::config_dir().join("style.css")
}

/// Where the user's own styles live (and Settings writes), one `.css` file each.
pub fn styles_dir() -> std::path::PathBuf {
    crate::paths::config_dir().join("styles")
}

/// Where styles are looked for, as GTK looks for its themes; of two files with one name the earlier stands:
/// `$MEMRIUM_STYLES`, `~/.config/memrium/styles`, `~/.local/share/memrium/styles`, beside the program
/// (`<prefix>/share/memrium/styles`, or the `styles` folder of a checkout run from `target/<profile>`), then
/// `memrium/styles` of every `$XDG_DATA_DIRS`.
pub fn dirs() -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let mut out: Vec<PathBuf> = set("MEMRIUM_STYLES").map(PathBuf::from).into_iter().collect();
    out.push(styles_dir());
    out.extend(set("XDG_DATA_HOME").map(PathBuf::from).or_else(|| set("HOME").map(|h| PathBuf::from(h).join(".local/share"))).map(|d| d.join("memrium/styles")));
    if let Some(bin) = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)) {
        out.push(bin.join("../share/memrium/styles"));
        out.push(bin.join("../../chebrium/styles"));
    }
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    out.extend(system.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("memrium/styles")));
    out
}

/// The file of the style called `name`, if some folder has one. (A name is a file name, never a path.)
pub fn find(name: &str) -> Option<std::path::PathBuf> {
    if name.is_empty() || name == OFF || name.contains(['/', '\\']) {
        return None;
    }
    dirs().into_iter().map(|d| d.join(format!("{name}.css"))).find(|p| p.is_file())
}

/// The file that names the chosen style.
pub fn choice_path() -> std::path::PathBuf {
    crate::paths::config_dir().join("style-name")
}

/// The chosen style's name: one of [`names`], [`OFF`], or "" for `style.css` when there is one.
pub fn chosen() -> String {
    std::fs::read_to_string(choice_path()).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// Choose a style by name (see [`chosen`]).
pub fn choose(name: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(crate::paths::config_dir())?;
    std::fs::write(choice_path(), name)
}

/// The styles there are to choose from: Memrium Design, then every file's name once, in order.
pub fn names() -> Vec<String> {
    let mut found: Vec<String> = dirs()
        .into_iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter_map(|e| e.path().file_name()?.to_str()?.strip_suffix(".css").map(str::to_string))
        .filter(|n| n != OFF && built_in(n).is_none())
        .collect();
    found.sort();
    found.dedup();
    let own = std::iter::once(BASE).chain(THEMES.iter().map(|t| t.0)).map(str::to_string);
    own.chain(found).collect()
}

/// The text of a style by name ("" is `style.css`).
pub fn text_of(name: &str) -> Option<String> {
    if name.is_empty() {
        return std::fs::read_to_string(user_path()).ok();
    }
    match find(name) {
        Some(path) => std::fs::read_to_string(path).ok(),
        None => built_in(name).map(str::to_string),
    }
}

/// The file of the chosen style (programs restyle when it is saved).
pub fn active_path() -> std::path::PathBuf {
    match chosen().as_str() {
        "" => user_path(),
        name => find(name).unwrap_or_else(|| styles_dir().join(format!("{name}.css"))),
    }
}

/// The name of the theme in use: the chosen one, "" for a `style.css` of one's own, else `usual`.
pub fn current_name(usual: &str) -> String {
    match chosen() {
        n if n == OFF => usual.to_string(),
        n if n.is_empty() && !user_path().is_file() => usual.to_string(),
        n if !n.is_empty() && text_of(&n).is_none() => usual.to_string(),
        n => n,
    }
}

/// The theme called `name`, parsed again only when its text changed.
pub fn theme(name: &str) -> &'static Sheet {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<(String, &'static Sheet)>> = Mutex::new(Vec::new());
    let Some(css) = text_of(name) else { return Sheet::memrium() };
    let Ok(mut seen) = SEEN.lock() else { return Sheet::memrium() };
    if let Some((_, sheet)) = seen.iter().find(|(c, _)| *c == css) {
        return sheet;
    }
    let (sheet, warnings) = Sheet::parse(&css);
    for w in warnings {
        eprintln!("theme {name}: not understood: {w}");
    }
    // kept for as long as the program runs: `Controls` is copied everywhere and only borrows it
    let sheet: &'static Sheet = Box::leak(Box::new(sheet));
    seen.push((css, sheet));
    sheet
}

/// The theme in use (see [`current_name`]).
pub fn current(usual: &str) -> &'static Sheet {
    theme(&current_name(usual))
}

/// The theme somebody chose, when one was: none where the desktop's usual one stands.
pub fn active() -> Option<&'static Sheet> {
    let name = chosen();
    text_of(&name).filter(|_| name != OFF).map(|_| theme(&name))
}

/// Where an edit made in Settings begins in a style file.
const EDITED: &str = "/* edited in Settings */";

/// `css` with the block Settings writes at its end replaced by one that says `rules`' measures and looks.
pub fn edited(css: &str, rules: &Rules) -> String {
    let own = css.split(EDITED).next().unwrap_or(css).trim_end();
    format!(
        "{own}\n\n{EDITED}\n* {{ roundness: {:.0}%; motion: {:.0}%; }}\nslider {{ look: {}; rail: {:.0}px; }}\nslider knob {{ size: {:.0}px; gap: {:.0}px; }}\nswitch {{ look: {}; }}\ncontainer {{ radius: {:.0}px; }}\n",
        rules.roundness * 100.0,
        rules.motion * 100.0,
        crate::style::SLIDERS[rules.slider as usize].0,
        rules.rail,
        rules.knob,
        rules.gap,
        rules.switch.name(),
        rules.radius,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_style_is_understood_whole_and_gives_the_tonal_colours() {
        let (sheet, warnings) = Sheet::parse(BUILT_IN);
        assert!(warnings.is_empty(), "{warnings:?}");
        let accent = [0.23, 0.55, 1.0];
        for dark in [false, true] {
            let t = crate::design::Tonal::tinted(accent, dark, 0.0);
            let r = sheet.rules(dark);
            let near = |c: &Colour, to: [f32; 3]| c.resolve(accent, t.on_surface).0.iter().zip(to).all(|(a, b)| (a - b).abs() < 1e-5);
            assert!(near(&r.container, t.container) && near(&r.border, t.outline_variant));
        }
        assert_eq!(sheet.light.knob, 16.0);
        assert_eq!(sheet.light.switch, SwitchLook::Drop);
    }

    #[test]
    fn the_export_is_toml_with_both_looks() {
        let text = Sheet::memrium().export([0.23, 0.55, 1.0]);
        let table: toml::Table = text.parse().expect("TOML");
        assert_eq!(table["style_light_primary_hover"].as_str(), Some("accent 1"));
        assert_eq!(table["style_dark_primary"].as_str(), Some("accent 0.900"));
        assert_ne!(table["style_light_surface"], table["style_dark_surface"]);
        assert!((table["style_knob"].as_float().unwrap() - 16.0).abs() < 1e-6);
    }

    #[test]
    fn a_file_changes_only_what_it_says() {
        let (sheet, warnings) = Sheet::parse("@define-color primary #ff0000; slider knob { size: 24px; } switch { look: ink; }");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(sheet.light.knob, 24.0);
        assert_eq!(sheet.light.rail, 10.0);
        assert_eq!(sheet.dark.switch, SwitchLook::Ink);
        // the built-in rules follow the name the file gave another colour
        assert_eq!(sheet.light.primary_hover.resolve([0.0; 3], [0.0; 3]).0, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn every_style_that_comes_with_the_toolkit_is_understood() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("styles");
        let mut seen = 0;
        for entry in std::fs::read_dir(dir).expect("styles").flatten() {
            let (_, warnings) = Sheet::parse(&std::fs::read_to_string(entry.path()).unwrap());
            assert!(warnings.is_empty(), "{:?}: {warnings:?}", entry.path());
            seen += 1;
        }
        assert!(seen >= 4);
    }

    #[test]
    fn a_theme_says_how_much_of_the_accent_is_in_the_text() {
        let pink = [0.95, 0.30, 0.60];
        let chroma = |c: [f32; 3]| (c[0].max(c[1]).max(c[2])) - (c[0].min(c[1]).min(c[2]));
        let (tinted, warnings) = Sheet::parse("* { ink-tint: 100%; }");
        assert!(warnings.is_empty(), "{warnings:?}");
        // Memrium Design, and what builds on it, writes in neutral ink
        assert_eq!((tinted.rules(true).ink_tint, Sheet::parse("").0.rules(true).ink_tint), (1.0, 0.0));
        let plain: &'static Sheet = Box::leak(Box::new(Sheet::parse("").0));
        let neutral = crate::style::Style::new(true, pink).with_controls(plain.apply(crate::style::Controls::default()));
        let tinted: &'static Sheet = Box::leak(Box::new(tinted));
        let tinted = crate::style::Style::new(true, pink).with_controls(tinted.apply(crate::style::Controls::default()));
        assert!(chroma(neutral.ink) < 0.01 && chroma(tinted.ink) > 0.03, "{:?} {:?}", neutral.ink, tinted.ink);
        crate::design::set_ink_tint(1.0);
    }

    #[test]
    fn places_motion_and_what_settings_writes() {
        let (sheet, warnings) = Sheet::parse("* { motion: 150%; font: \"Noto Sans\"; } slider.volume { look: comb; color: #ff0000; } switch.volume { look: ink; }");
        assert!(warnings.is_empty(), "{warnings:?}");
        let r = sheet.rules(true);
        assert_eq!((r.motion, r.font.as_str()), (1.5, "Noto Sans"));
        let p = &r.places[0];
        assert_eq!((p.name.as_str(), p.switch), ("volume", Some(SwitchLook::Ink)));
        assert!(p.slider.is_some() && p.colour.is_some());
        let mut changed = sheet.rules(false).clone();
        changed.knob = 22.0;
        let css = edited("slider knob { size: 12px; }", &changed);
        let again = edited(&css, &changed);
        assert_eq!(css, again, "one edited block, however often it is written");
        let (sheet, warnings) = Sheet::parse(&css);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(sheet.rules(false).knob, 22.0);
    }

    #[test]
    fn what_is_broken_is_reported_and_left_out() {
        let (sheet, warnings) = Sheet::parse("slider knob { size: huge; } window { color: red; } @define-color a a; button { color: a; } @dark {");
        assert_eq!(sheet.light.knob, 16.0);
        assert!(warnings.len() >= 4, "{warnings:?}");
    }
}
