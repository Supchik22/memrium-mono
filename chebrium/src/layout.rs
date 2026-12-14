//! Containers for pages (see `docs/LAYOUT.md`): a page is described as a small tree of rows, columns and cards, its
//! rectangles are worked out from what is in it, and then it is drawn. The tree lives for one frame.
//!
//! ```ignore
//! let mut page = column(vec![
//!     section("WHEN IDLE"),
//!     card(column(vec![form_row("Lock before sleep", toggle(|p: &mut Prefs| &mut p.lock))])),
//! ]);
//! page.show(ui, x, y, width, &mut prefs);
//! ```

use crate::design::space;
use crate::draw::Align;
use crate::ui::{Cursor, Field, Ui};

/// How wide a node wants to be inside a row (in a column every child is as wide as the column).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Width {
    /// as wide as its content
    Fit,
    Fixed(f32),
    /// a share of what is left, by weight
    Fill(f32),
}

/// What the content of a leaf asks for.
enum Natural {
    Px(f32),
    /// a text and what goes round it
    Text { text: String, size: f32, bold: bool, extra: f32 },
    /// the words of a segmented control
    Words(Vec<String>),
    /// wrapped to the width it gets
    Paragraph { text: String, size: f32 },
}

type Paint<'a, S> = Box<dyn FnMut(&mut Ui<'_>, [f32; 4], &mut S) + 'a>;
type Act<'a, S> = Box<dyn FnMut(&mut S) + 'a>;

enum Kind<'a, S> {
    Column(Vec<Node<'a, S>>),
    Row(Vec<Node<'a, S>>),
    Card(Box<Node<'a, S>>),
    /// equal columns at least this wide, filled row by row
    Grid(Vec<Node<'a, S>>, f32),
    Tap(Box<Node<'a, S>>, Act<'a, S>),
    /// side by side at their own widths, going on to the next line when there is no more room
    Flow(Vec<Node<'a, S>>),
    Leaf { natural: Natural, paint: Option<Paint<'a, S>> },
}

/// One thing on a page: a container or a leaf.
pub struct Node<'a, S> {
    kind: Kind<'a, S>,
    width: Width,
    height: Option<f32>,
    gap: f32,
    pad: f32,
    rect: [f32; 4],
}

/// What the solver needs to know about text (the `Ui` in a program, a stand-in in the tests).
pub trait Measure {
    fn text_width(&mut self, text: &str, size: f32, bold: bool) -> f32;
}

impl Measure for Ui<'_> {
    fn text_width(&mut self, text: &str, size: f32, bold: bool) -> f32 {
        self.measure(text, size, bold)
    }
}

/// The height of a line of controls.
const LINE: f32 = 30.0;
/// The column of names in [`form_row`].
const NAME: f32 = 180.0;

fn node<'a, S>(kind: Kind<'a, S>) -> Node<'a, S> {
    Node { kind, width: Width::Fit, height: None, gap: 0.0, pad: 0.0, rect: [0.0; 4] }
}

pub fn column<'a, S>(children: Vec<Node<'a, S>>) -> Node<'a, S> {
    Node { gap: space::M, ..node(Kind::Column(children)) }
}

pub fn row<'a, S>(children: Vec<Node<'a, S>>) -> Node<'a, S> {
    Node { gap: space::M, ..node(Kind::Row(children)) }
}

/// How many columns of at least `min` fit into `w` with `gap` between them.
pub fn columns(w: f32, min: f32, gap: f32) -> usize {
    (((w + gap) / (min + gap)).floor() as usize).max(1)
}

/// Tiles: equal columns at least `min` wide, filled row by row; a row is as tall as its tallest tile.
pub fn grid<'a, S>(min: f32, children: Vec<Node<'a, S>>) -> Node<'a, S> {
    Node { gap: space::M, ..node(Kind::Grid(children, min)) }
}

/// Chips and tags: each as wide as its content, side by side, wrapping to the next line.
pub fn flow<'a, S>(children: Vec<Node<'a, S>>) -> Node<'a, S> {
    Node { gap: space::S, ..node(Kind::Flow(children)) }
}

/// The settings plate round its content.
pub fn card<'a, S>(child: Node<'a, S>) -> Node<'a, S> {
    Node { pad: space::L, ..node(Kind::Card(Box::new(child))) }
}

/// Makes all of `child` a thing to click: it lights under the pointer and calls `act`. Put no controls inside.
pub fn tap<'a, S>(child: Node<'a, S>, act: impl FnMut(&mut S) + 'a) -> Node<'a, S> {
    node(Kind::Tap(Box::new(child), Box::new(act)))
}

fn leaf<'a, S>(natural: Natural, height: f32, paint: impl FnMut(&mut Ui<'_>, [f32; 4], &mut S) + 'a) -> Node<'a, S> {
    Node { height: Some(height), ..node(Kind::Leaf { natural, paint: Some(Box::new(paint)) }) }
}

/// Anything the library does not have: a box `width` x `height`, painted by `paint`.
pub fn custom<'a, S>(width: f32, height: f32, paint: impl FnMut(&mut Ui<'_>, [f32; 4], &mut S) + 'a) -> Node<'a, S> {
    leaf(Natural::Px(width), height, paint)
}

/// Empty room that takes what is left of a row.
pub fn spacer<'a, S: 'a>() -> Node<'a, S> {
    custom(0.0, 0.0, |_, _, _| {}).fill()
}

fn line<'a, S: 'a>(text: String, size: f32, bold: bool, alpha: f32, raw: bool) -> Node<'a, S> {
    let natural = Natural::Text { text: text.clone(), size, bold, extra: 0.0 };
    leaf(natural, size + 8.0, move |ui, r, _| {
        let t = crate::widgets::fit(ui, &text, size, bold, r[2] + 0.5);
        let (y, ink) = (r[1] + r[3] / 2.0 + size * 0.36, ui.ink);
        if raw {
            ui.text_raw(r[0], y, &t, size, bold, ink, alpha, Align::Left);
        } else {
            ui.text(r[0], y, &t, size, bold, ink, alpha, Align::Left);
        }
    })
}

/// A line of the program's own words (translated).
pub fn label<'a, S: 'a>(text: impl Into<String>) -> Node<'a, S> {
    line(text.into(), 13.0, false, 0.95, false)
}

/// A line that is somebody's name for something (a program, a file): shown as it is.
pub fn name<'a, S: 'a>(text: impl Into<String>) -> Node<'a, S> {
    line(text.into(), 14.0, true, 0.95, true)
}

/// A quiet line beside something: a summary, a unit.
pub fn hint<'a, S: 'a>(text: impl Into<String>) -> Node<'a, S> {
    line(text.into(), 12.0, false, 0.55, false)
}

/// The heading over a group.
pub fn section<'a, S: 'a>(text: impl Into<String>) -> Node<'a, S> {
    line(text.into(), 11.0, true, 0.55, false)
}

/// Words that explain, wrapped to the width they get.
pub fn note<'a, S: 'a>(text: impl Into<String>) -> Node<'a, S> {
    node(Kind::Leaf { natural: Natural::Paragraph { text: text.into(), size: 12.0 }, paint: None })
}

pub fn toggle<'a, S: 'a>(at: impl Fn(&mut S) -> &mut bool + 'a) -> Node<'a, S> {
    leaf(Natural::Px(44.0), LINE, move |ui, r, s| ui.toggle(r[0] + r[2] - 44.0, r[1] + r[3] / 2.0 - 12.0, at(s)))
}

/// A slider with its value written beside it.
pub fn slider<'a, S: 'a>(range: std::ops::RangeInclusive<f32>, at: impl Fn(&mut S) -> &mut f32 + 'a) -> Node<'a, S> {
    let (lo, hi) = range.into_inner();
    leaf(Natural::Px(220.0), LINE, move |ui, r, s| ui.slider([r[0], r[1] + r[3] / 2.0 - 9.0, (r[2] - 60.0).max(40.0), 18.0], at(s), lo, hi, ""))
}

/// [`slider`] with the unit written after its value.
pub fn slider_unit<'a, S: 'a>(range: std::ops::RangeInclusive<f32>, unit: &'a str, at: impl Fn(&mut S) -> &mut f32 + 'a) -> Node<'a, S> {
    let (lo, hi) = range.into_inner();
    leaf(Natural::Px(220.0), LINE, move |ui, r, s| ui.slider([r[0], r[1] + r[3] / 2.0 - 9.0, (r[2] - 70.0).max(40.0), 18.0], at(s), lo, hi, unit))
}

/// A line that switches something on or off: the words take the room there is, the switch stands at the end.
pub fn switch_row<'a, S: 'a>(title: impl Into<String>, at: impl Fn(&mut S) -> &mut bool + 'a) -> Node<'a, S> {
    row(vec![label(title).fill(), toggle(at)])
}

/// A hairline between two lines of a card.
pub fn separator<'a, S: 'a>() -> Node<'a, S> {
    leaf(Natural::Px(0.0), 1.0, |ui, r, _| {
        let ink = ui.ink;
        ui.fill(r, 0.0, ink, 0.09);
    })
}

/// A heading with its card of lines under it.
pub fn group<'a, S: 'a>(heading: impl Into<String>, lines: Vec<Node<'a, S>>) -> Node<'a, S> {
    column(vec![section(heading), card(column(lines).gap(10.0))]).gap(space::S)
}

/// A segmented control over the values of `options`.
pub fn pick<'a, S: 'a, T: Copy + PartialEq + 'a>(options: &[(T, &'a str)], at: impl Fn(&mut S) -> &mut T + 'a) -> Node<'a, S> {
    let options = options.to_vec();
    let words = options.iter().map(|o| o.1.to_string()).collect();
    leaf(Natural::Words(words), LINE, move |ui, r, s| {
        let v = at(s);
        let names: Vec<&str> = options.iter().map(|o| o.1).collect();
        let mut chosen = options.iter().position(|o| o.0 == *v).unwrap_or(0);
        if ui.segmented(r, &names, &mut chosen) {
            *v = options[chosen].0;
        }
    })
}

fn press<'a, S: 'a>(text: &str, danger: bool, mut act: impl FnMut(&mut S) + 'a) -> Node<'a, S> {
    let text = text.to_string();
    let natural = Natural::Text { text: text.clone(), size: 12.5, bold: danger, extra: 36.0 };
    leaf(natural, LINE, move |ui, r, s| {
        let clicked = if danger { ui.danger_button(r, &text) } else { ui.button(r, &text, false) };
        if clicked {
            act(s);
        }
    })
}

pub fn button<'a, S: 'a>(text: &str, act: impl FnMut(&mut S) + 'a) -> Node<'a, S> {
    press(text, false, act)
}

pub fn danger_button<'a, S: 'a>(text: &str, act: impl FnMut(&mut S) + 'a) -> Node<'a, S> {
    press(text, true, act)
}

/// A text field; the value takes what was typed on Enter or a click elsewhere. `icon` and `hint` as in [`Field`].
pub fn field<'a, S: 'a>(key: impl Into<String>, icon: Option<&'a str>, hint: &'a str, at: impl Fn(&mut S) -> &mut String + 'a) -> Node<'a, S> {
    let key = key.into();
    leaf(Natural::Px(220.0), LINE, move |ui, r, s| {
        ui.field(r, &key, at(s), Field { icon, hint, ..Field::default() });
    })
}

/// The usual settings line: the name in a column of one width, the control filling the rest.
pub fn form_row<'a, S: 'a>(title: impl Into<String>, control: Node<'a, S>) -> Node<'a, S> {
    row(vec![label(title).width(NAME), control.fill()])
}

impl<'a, S> Node<'a, S> {
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn pad(mut self, pad: f32) -> Self {
        self.pad = pad;
        self
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Width::Fixed(w);
        self
    }

    pub fn fill(self) -> Self {
        self.fill_weight(1.0)
    }

    pub fn fill_weight(mut self, weight: f32) -> Self {
        self.width = Width::Fill(weight);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    /// The width the content asks for.
    fn natural(&self, m: &mut dyn Measure) -> f32 {
        if let Width::Fixed(w) = self.width {
            return w;
        }
        match &self.kind {
            Kind::Column(c) => c.iter().map(|n| n.natural(m)).fold(0.0, f32::max) + 2.0 * self.pad,
            Kind::Row(c) => c.iter().map(|n| n.natural(m)).sum::<f32>() + self.gap * c.len().saturating_sub(1) as f32 + 2.0 * self.pad,
            Kind::Card(c) | Kind::Tap(c, _) => c.natural(m) + 2.0 * self.pad,
            Kind::Grid(_, min) => *min + 2.0 * self.pad,
            Kind::Flow(c) => c.iter().map(|n| n.natural(m)).sum::<f32>() + self.gap * c.len().saturating_sub(1) as f32 + 2.0 * self.pad,
            Kind::Leaf { natural, .. } => match natural {
                Natural::Px(w) => *w,
                Natural::Text { text, size, bold, extra } => m.text_width(text, *size, *bold).ceil() + extra,
                Natural::Words(w) => {
                    let widest = w.iter().map(|w| m.text_width(w, 12.5, true)).fold(0.0, f32::max);
                    (widest + 28.0).ceil() * w.len() as f32
                }
                Natural::Paragraph { text, size } => m.text_width(text, *size, false).ceil(),
            },
        }
    }

    /// The widths of the children of a row `w` wide: fixed ones stay, fills share what is left, and when there is not
    /// room enough the ones sized by their content shrink.
    fn shares(&self, children: &[Node<'a, S>], w: f32, m: &mut dyn Measure) -> Vec<f32> {
        let room = (w - 2.0 * self.pad - self.gap * children.len().saturating_sub(1) as f32).max(0.0);
        let mut out: Vec<f32> = children.iter().map(|c| if matches!(c.width, Width::Fill(_)) { 0.0 } else { c.natural(m) }).collect();
        let fixed: f32 = children.iter().zip(&out).filter(|(c, _)| matches!(c.width, Width::Fixed(_))).map(|(_, w)| *w).sum();
        let fit: f32 = children.iter().zip(&out).filter(|(c, _)| c.width == Width::Fit).map(|(_, w)| *w).sum();
        if fixed + fit > room && fit > 0.0 {
            let k = ((room - fixed).max(0.0)) / fit;
            for (c, o) in children.iter().zip(&mut out) {
                if c.width == Width::Fit {
                    *o *= k;
                }
            }
        }
        let left = (room - out.iter().sum::<f32>()).max(0.0);
        let weights: f32 = children.iter().map(|c| if let Width::Fill(k) = c.width { k } else { 0.0 }).sum();
        for (c, o) in children.iter().zip(&mut out) {
            if let Width::Fill(k) = c.width {
                *o = left * k / weights.max(1e-6);
            }
        }
        out
    }

    /// How tall the node is at this width.
    pub fn measure(&self, w: f32, m: &mut dyn Measure) -> f32 {
        if let Some(h) = self.height {
            return h;
        }
        let inner = (w - 2.0 * self.pad).max(0.0);
        match &self.kind {
            Kind::Column(c) => c.iter().map(|n| n.measure(n.across(inner), m)).sum::<f32>() + self.gap * c.len().saturating_sub(1) as f32 + 2.0 * self.pad,
            Kind::Row(c) => {
                let shares = self.shares(c, w, m);
                c.iter().zip(shares).map(|(n, w)| n.measure(w, m)).fold(0.0, f32::max) + 2.0 * self.pad
            }
            Kind::Card(c) | Kind::Tap(c, _) => c.measure(inner, m) + 2.0 * self.pad,
            Kind::Grid(c, min) => {
                let n = columns(inner, *min, self.gap);
                let cw = (inner - self.gap * (n - 1) as f32) / n as f32;
                let rows: Vec<f32> = c.chunks(n).map(|row| row.iter().map(|t| t.measure(cw, m)).fold(0.0, f32::max)).collect();
                rows.iter().sum::<f32>() + self.gap * rows.len().saturating_sub(1) as f32 + 2.0 * self.pad
            }
            Kind::Flow(c) => flowed(c, inner, self.gap, m).1 + 2.0 * self.pad,
            Kind::Leaf { natural: Natural::Paragraph { text, size }, .. } => wrap(text, *size, w, m).len() as f32 * (size + 4.0),
            Kind::Leaf { .. } => 0.0,
        }
    }

    /// The width in a column of `inner`: all of it, unless fixed.
    fn across(&self, inner: f32) -> f32 {
        match self.width {
            Width::Fixed(w) => w.min(inner),
            _ => inner,
        }
    }

    /// Give every node its rectangle; returns the height of this one.
    pub fn place(&mut self, x: f32, y: f32, w: f32, m: &mut dyn Measure) -> f32 {
        let h = self.measure(w, m);
        self.rect = [x, y, w, h];
        let (pad, gap) = (self.pad, self.gap);
        let inner = (w - 2.0 * pad).max(0.0);
        if let Kind::Row(c) = &self.kind {
            let shares = self.shares(c, w, m);
            let Kind::Row(c) = &mut self.kind else { unreachable!() };
            let mut cx = x + pad;
            for (n, share) in c.iter_mut().zip(shares) {
                let own = n.measure(share, m);
                // (centred on the row's line)
                n.place(cx, y + pad + ((h - 2.0 * pad - own) / 2.0).max(0.0), share, m);
                cx += share + gap;
            }
            return h;
        }
        match &mut self.kind {
            Kind::Column(c) => {
                let mut cy = y + pad;
                for n in c {
                    let cw = n.across(inner);
                    cy += n.place(x + pad, cy, cw, m) + gap;
                }
            }
            Kind::Card(c) | Kind::Tap(c, _) => {
                c.place(x + pad, y + pad, inner, m);
            }
            Kind::Grid(c, min) => {
                let n = columns(inner, *min, gap);
                let cw = (inner - gap * (n - 1) as f32) / n as f32;
                let mut cy = y + pad;
                for row in c.chunks_mut(n) {
                    let tall = row.iter_mut().enumerate().map(|(i, t)| t.place(x + pad + i as f32 * (cw + gap), cy, cw, m)).fold(0.0, f32::max);
                    cy += tall + gap;
                }
            }
            Kind::Flow(c) => {
                let (at, _) = flowed(c, inner, gap, m);
                for (n, [cx, cy, cw]) in c.iter_mut().zip(at) {
                    n.place(x + pad + cx, y + pad + cy, cw, m);
                }
            }
            Kind::Row(_) | Kind::Leaf { .. } => {}
        }
        h
    }

    fn paint(&mut self, ui: &mut Ui<'_>, s: &mut S) {
        let r = self.rect;
        match &mut self.kind {
            Kind::Column(c) | Kind::Row(c) | Kind::Grid(c, _) | Kind::Flow(c) => c.iter_mut().for_each(|n| n.paint(ui, s)),
            Kind::Card(c) => {
                ui.card(r, 12.0);
                c.paint(ui, s);
            }
            Kind::Tap(c, act) => {
                if ui.hit(r) {
                    let ink = ui.ink;
                    ui.fill(r, ui.corner(10.0), ink, 0.06);
                    ui.want_cursor(Cursor::Pointer);
                    if ui.click {
                        act(s);
                    }
                }
                c.paint(ui, s);
            }
            Kind::Leaf { natural: Natural::Paragraph { text, size }, .. } => {
                let (size, ink) = (*size, ui.ink);
                for (i, l) in wrap(text, size, r[2], ui).iter().enumerate() {
                    ui.text(r[0], r[1] + size + i as f32 * (size + 4.0), l, size, false, ink, 0.55, Align::Left);
                }
            }
            Kind::Leaf { paint, .. } => {
                if let Some(p) = paint {
                    p(ui, r, s);
                }
            }
        }
    }

    /// Lay out from (`x`, `y`) at width `w` and draw; returns how tall it came out.
    pub fn show(&mut self, ui: &mut Ui<'_>, x: f32, y: f32, w: f32, state: &mut S) -> f32 {
        let h = self.place(x, y, w, ui);
        self.paint(ui, state);
        h
    }
}

/// Where the children of a flow go in `inner` width, as (x, y, width) from its corner, and how tall it comes out.
fn flowed<S>(children: &[Node<'_, S>], inner: f32, gap: f32, m: &mut dyn Measure) -> (Vec<[f32; 3]>, f32) {
    let (mut x, mut y, mut line) = (0.0f32, 0.0f32, 0.0f32);
    let mut out = Vec::with_capacity(children.len());
    for n in children {
        let w = n.natural(m).min(inner);
        if x > 0.0 && x + w > inner {
            (x, y, line) = (0.0, y + line + gap, 0.0);
        }
        out.push([x, y, w]);
        line = line.max(n.measure(w, m));
        x += w + gap;
    }
    (out, y + line)
}

/// `text` broken between words into lines of at most `w`.
fn wrap(text: &str, size: f32, w: f32, m: &mut dyn Measure) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if m.text_width(&format!("{l} {word}"), size, false) <= w => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every letter is 10 px wide.
    struct Mono;
    impl Measure for Mono {
        fn text_width(&mut self, text: &str, _: f32, _: bool) -> f32 {
            text.chars().count() as f32 * 10.0
        }
    }

    fn boxed<'a>(w: f32, h: f32) -> Node<'a, ()> {
        custom(w, h, |_, _, _| {})
    }

    fn children<'n, 'a>(n: &'n Node<'a, ()>) -> &'n [Node<'a, ()>] {
        match &n.kind {
            Kind::Column(c) | Kind::Row(c) => c,
            _ => panic!("not a container"),
        }
    }

    #[test]
    fn a_row_gives_the_rest_to_the_fills_and_centres_on_one_line() {
        let mut r = row(vec![boxed(50.0, 10.0), boxed(0.0, 30.0).fill(), boxed(0.0, 10.0).fill_weight(3.0)]).gap(10.0);
        assert_eq!(r.place(0.0, 0.0, 270.0, &mut Mono), 30.0);
        let c = children(&r);
        assert_eq!((c[0].rect, c[1].rect, c[2].rect), ([0.0, 10.0, 50.0, 10.0], [60.0, 0.0, 50.0, 30.0], [120.0, 10.0, 150.0, 10.0]));
    }

    #[test]
    fn a_narrow_row_shrinks_what_is_sized_by_content_and_keeps_the_fixed() {
        let mut r = row(vec![boxed(100.0, 10.0), boxed(0.0, 10.0).width(60.0), boxed(100.0, 10.0)]).gap(0.0);
        r.place(0.0, 0.0, 160.0, &mut Mono);
        let w: Vec<f32> = children(&r).iter().map(|n| n.rect[2]).collect();
        assert_eq!(w, vec![50.0, 60.0, 50.0]);
    }

    #[test]
    fn a_note_grows_taller_as_it_gets_narrower() {
        let n: Node<()> = note("aaaa bbbb cccc");
        assert_eq!(n.measure(200.0, &mut Mono), 16.0);
        assert_eq!(n.measure(90.0, &mut Mono), 32.0);
        assert_eq!(n.measure(40.0, &mut Mono), 48.0);
    }

    #[test]
    fn a_grid_fills_rows_of_equal_columns() {
        let mut g = grid(100.0, vec![boxed(0.0, 20.0), boxed(0.0, 30.0), boxed(0.0, 10.0)]).gap(10.0);
        assert_eq!(g.place(0.0, 0.0, 230.0, &mut Mono), 50.0);
        let Kind::Grid(c, _) = &g.kind else { panic!() };
        assert_eq!((c[1].rect, c[2].rect), ([120.0, 0.0, 110.0, 30.0], [0.0, 40.0, 110.0, 10.0]));
    }

    #[test]
    fn a_flow_wraps_when_the_line_is_full() {
        let mut f = flow(vec![boxed(40.0, 10.0), boxed(40.0, 10.0), boxed(40.0, 10.0)]).gap(5.0);
        assert_eq!(f.place(0.0, 0.0, 100.0, &mut Mono), 25.0);
        let Kind::Flow(c) = &f.kind else { panic!() };
        assert_eq!((c[1].rect, c[2].rect), ([45.0, 0.0, 40.0, 10.0], [0.0, 15.0, 40.0, 10.0]));
    }

    #[test]
    fn a_card_is_as_tall_as_what_is_in_it() {
        let mut c = column(vec![card(column(vec![boxed(10.0, 20.0), boxed(10.0, 20.0)]).gap(5.0)).pad(10.0), boxed(10.0, 8.0)]).gap(4.0);
        assert_eq!(c.place(5.0, 100.0, 200.0, &mut Mono), 65.0 + 4.0 + 8.0);
        let kids = children(&c);
        assert_eq!(kids[0].rect, [5.0, 100.0, 200.0, 65.0]);
        assert_eq!(kids[1].rect, [5.0, 169.0, 200.0, 8.0]);
    }
}
