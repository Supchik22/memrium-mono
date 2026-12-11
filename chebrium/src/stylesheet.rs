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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    light: Rules,
    dark: Rules,
}

const BUILT_IN: &str = include_str!("../assets/memrium.css");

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
        let empty = Rules { roundness: 1.0, button: blank.clone(), button_text: blank.clone(), button_hover: blank.clone(), primary: Colour::Accent, primary_text: blank.clone(), primary_hover: Colour::Accent, slider: 0, rail: 10.0, slider_colour: Colour::Accent, bed: blank.clone(), knob: 16.0, gap: 3.0, switch: SwitchLook::Drop, container: blank.clone(), border: blank, radius: 22.0 };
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

    pub fn rules(&self, dark: bool) -> &Rules {
        if dark { &self.dark } else { &self.light }
    }

    /// `base` with this style's looks. A program may still change them afterwards (`Ui::variant`).
    pub fn apply(&'static self, mut base: Controls) -> Controls {
        let r = &self.light;
        base.kind = crate::style::ControlKind::Flat;
        base.depth = 0.0;
        base.thickness = 1.0;
        base.round = r.roundness;
        base.parts[0] = r.slider;
        base.parts[3] = 1;
        base.switch = r.switch;
        base.sheet = Some(self);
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
        ("button", "background") => colour(&mut r.button),
        ("button", "color") => colour(&mut r.button_text),
        ("button:hover", "background") => colour(&mut r.button_hover),
        ("button.primary", "background") => colour(&mut r.primary),
        ("button.primary", "color") => colour(&mut r.primary_text),
        ("button.primary:hover", "background") => colour(&mut r.primary_hover),
        ("slider", "look") => crate::style::PARTS[0].2.iter().position(|l| l.0 == value).map(|i| r.slider = i as u8).is_some(),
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

/// The user's own style (`style.css` beside the other settings) over the built-in one, if there is such a file. It is
/// read again only when it changed.
pub fn user() -> Option<&'static Sheet> {
    use std::sync::Mutex;
    static LAST: Mutex<Option<(String, &'static Sheet)>> = Mutex::new(None);
    let css = std::fs::read_to_string(crate::paths::config_dir().join("style.css")).ok()?;
    let mut last = LAST.lock().ok()?;
    if let Some((seen, sheet)) = last.as_ref() {
        if *seen == css {
            return Some(sheet);
        }
    }
    let (sheet, warnings) = Sheet::parse(&css);
    for w in warnings {
        eprintln!("style.css: not understood: {w}");
    }
    // kept for as long as the program runs: `Controls` is copied everywhere and only borrows it
    let sheet: &'static Sheet = Box::leak(Box::new(sheet));
    *last = Some((css, sheet));
    Some(sheet)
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
            let t = crate::design::Tonal::new(accent, dark);
            let r = sheet.rules(dark);
            let near = |c: &Colour, to: [f32; 3]| c.resolve(accent, t.on_surface).0.iter().zip(to).all(|(a, b)| (a - b).abs() < 1e-5);
            assert!(near(&r.container, t.container) && near(&r.border, t.outline_variant));
        }
        assert_eq!(sheet.light.knob, 16.0);
        assert_eq!(sheet.light.switch, SwitchLook::Drop);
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
    fn what_is_broken_is_reported_and_left_out() {
        let (sheet, warnings) = Sheet::parse("slider knob { size: huge; } window { color: red; } @define-color a a; button { color: a; } @dark {");
        assert_eq!(sheet.light.knob, 16.0);
        assert!(warnings.len() >= 4, "{warnings:?}");
    }
}
