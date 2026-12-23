//! The settings of the right side described with `chebrium::layout`: the state a page edits, its rows, and the pages.

use super::inspector::{reset_link, swatch_in};
use super::*;
use chebrium::layout::{self, Node};
use chebrium::ui::Field;

/// How a layer is painted.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Paint {
    Original,
    Solid,
    Gradient,
}

/// How a gradient runs.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Run {
    Linear,
    Radial,
    Blobs,
}

#[derive(Clone, PartialEq)]
pub(super) struct SprayEdit {
    pub on: bool,
    pub size: f32,
    pub flow: f32,
    pub wide: f32,
}

/// What a page changes in a frame.
#[derive(Clone)]
pub(super) struct Edit {
    pub name: String,
    pub p: Props,
    pub paint: Paint,
    pub run: Run,
    /// the gradient of `p`, or the one it would get
    pub gradient: Gradient,
    /// the blob of it that is edited
    pub blob: usize,
    pub solid: Option<Solid>,
    /// the object in `solid` that is edited
    pub held: usize,
    pub spray: SprayEdit,
    pub plate: Background,
    pub base: Base,
    pub by_hand: bool,
    pub live: bool,
    pub live_glass: bool,
    /// the layer has a photo in it
    pub photo: bool,
    /// the colours of the whole picture counted (of a picture, not of an icon)
    pub histogram: Option<Arc<Histogram>>,
    pub acts: Vec<Act>,
}

impl Edit {
    fn solid(&mut self) -> &mut Solid {
        self.solid.as_mut().expect("the page of a 3D object")
    }

    fn inside(&mut self) -> &mut Solid {
        let i = self.held;
        &mut self.solid().inside[i]
    }

    fn spot(&mut self) -> &mut icondoc::Blob {
        &mut self.gradient.blobs.spots[self.blob]
    }

    /// The paint chosen, put into the settings of the layer.
    pub fn paint_props(&mut self, was: &Edit) {
        if self.run != was.run {
            self.gradient.radial = self.run == Run::Radial;
            if self.run == Run::Blobs {
                self.gradient.blobs = Blobs::starter(self.gradient.a, self.gradient.b);
                self.blob = 0;
            } else {
                self.gradient.blobs.count = 0;
            }
        }
        if self.paint == was.paint && self.gradient == was.gradient {
            return;
        }
        match self.paint {
            Paint::Original => (self.p.fill, self.p.gradient) = (None, None),
            Paint::Solid => (self.p.fill, self.p.gradient) = (Some(self.p.fill.unwrap_or([0.5; 3])), None),
            Paint::Gradient => self.p.gradient = Some(self.gradient),
        }
    }
}

/// What was pressed: done once the page is drawn.
#[derive(Clone)]
pub(super) enum Act {
    /// the picker is opened on this colour, beside this height
    Colour(PickTarget, [f32; 3], f32),
    PutInside(Shape3),
    TakeOut,
    Svg(SvgOp),
    Centre,
    Make3d,
    Inherit,
    Unique,
    Open(String),
    AllLinks,
    Export,
    Crop,
    /// this layer is picked
    Pick(u32),
    Original,
    ResetAll,
}

type Row<'a> = Node<'a, Edit>;

/// The width of the names beside the controls.
const NAME: f32 = 130.0;

pub(super) fn index_of(look: Appearance) -> usize {
    Appearance::ALL.iter().position(|a| *a == look).unwrap_or(0)
}

// ------------------------------------------------------------------------------------------------------------- the rows

/// The name of a setting with its sign before it, as tall as the name alone.
fn titled<'a>(glyph: &'a str, title: &str) -> Row<'a> {
    let sign = layout::custom(15.0, 15.0, move |ui: &mut Ui<'_>, r: [f32; 4], _: &mut Edit| ui.glyph(r[0] + 7.5, r[1] + r[3] / 2.0, 15.0, glyph, ui.ink, 0.7));
    layout::row(vec![sign, layout::label(title).fill()]).gap(8.0)
}

/// [`layout::switch_row`] with a sign before its name.
fn switch<'a>(glyph: &'a str, title: &str, at: impl Fn(&mut Edit) -> &mut bool + 'a) -> Row<'a> {
    layout::row(vec![titled(glyph, title).fill(), layout::toggle(at)])
}

fn named<'a>(glyph: &'a str, title: &str, control: Row<'a>) -> Row<'a> {
    layout::row(vec![titled(glyph, title).width(NAME), control.fill()])
}

fn slide<'a>(glyph: &'a str, title: &str, range: std::ops::RangeInclusive<f32>, unit: &'a str, at: impl Fn(&mut Edit) -> &mut f32 + 'a) -> Row<'a> {
    named(glyph, title, layout::slider_unit(range, unit, at))
}

/// A part of one, shown in percent.
fn percent_in<'a>(glyph: &'a str, title: &str, range: std::ops::RangeInclusive<f32>, at: impl Fn(&mut Edit) -> &mut f32 + 'a) -> Row<'a> {
    let (lo, hi) = range.into_inner();
    let slider = layout::custom(180.0, 30.0, move |ui: &mut Ui<'_>, r: [f32; 4], e: &mut Edit| {
        let v = at(e);
        let (was, mut x) = (*v * 100.0, *v * 100.0);
        ui.slider([r[0], r[1] + r[3] / 2.0 - 9.0, (r[2] - 70.0).max(40.0), 18.0], &mut x, lo, hi, "%");
        // (left alone, the value keeps its last bits)
        if x != was {
            *v = x / 100.0;
        }
    });
    named(glyph, title, slider)
}

fn percent<'a>(glyph: &'a str, title: &str, at: impl Fn(&mut Edit) -> &mut f32 + 'a) -> Row<'a> {
    percent_in(glyph, title, 0.0..=100.0, at)
}

/// One of a few: beside its name when the words fit there, under it when they do not.
fn choice<'a, T: Copy + PartialEq + 'a>(glyph: &'a str, title: &str, options: &[(T, &'a str)], at: impl Fn(&mut Edit) -> &mut T + 'a) -> Row<'a> {
    let long = options.iter().map(|o| o.1.chars().count()).max().unwrap_or(0) as f32 * 7.0 + 10.0;
    let control = layout::pick(options, at);
    if long * options.len() as f32 <= 200.0 {
        named(glyph, title, control)
    } else {
        layout::column(vec![titled(glyph, title), control]).gap(4.0)
    }
}

fn all_of<'a, T: Copy>(all: &[T], name: fn(T) -> &'static str) -> Vec<(T, &'a str)> {
    all.iter().map(|v| (*v, name(*v))).collect()
}

/// A colour, which opens the picker.
fn colour_row<'a>(glyph: &'a str, title: &str, c: [f32; 3], target: PickTarget) -> Row<'a> {
    let well = layout::custom(60.0, 30.0, move |ui: &mut Ui<'_>, r: [f32; 4], e: &mut Edit| {
        if swatch_in(ui, r, Some(c)) {
            e.acts.push(Act::Colour(target, c, r[1] + 15.0));
        }
    });
    named(glyph, title, well)
}

/// A value with a step back and a step on: what it says, and what a step does.
fn stepper<'a>(glyph: &'a str, title: &str, value: String, step: impl Fn(&mut Edit, i32) + 'a) -> Row<'a> {
    let control = layout::custom(180.0, 30.0, move |ui: &mut Ui<'_>, r: [f32; 4], e: &mut Edit| {
        let y = r[1] + r[3] / 2.0;
        if ui.button([r[0], y - 12.0, 28.0, 24.0], "‹", false) {
            step(e, -1);
        }
        if ui.button([r[0] + r[2] - 28.0, y - 12.0, 28.0, 24.0], "›", false) {
            step(e, 1);
        }
        ui.text(r[0] + r[2] / 2.0, y + 4.5, &value, 12.5, false, ui.ink, 0.95, Align::Center);
    });
    named(glyph, title, control)
}

fn text_row<'a>(glyph: &'a str, title: &str, key: &'a str, hint: String, at: impl Fn(&mut Edit) -> &mut String + 'a) -> Row<'a> {
    let field = layout::custom(180.0, 30.0, move |ui: &mut Ui<'_>, r: [f32; 4], e: &mut Edit| {
        ui.field(r, key, at(e), Field { hint: &hint, ..Field::default() });
    });
    named(glyph, title, field)
}

/// A button with a sign, and what it does (`on`: it is lit).
pub(super) fn act_button<'a>(glyph: &'a str, text: &'a str, on: bool, act: impl Fn(&mut Edit) + 'a) -> Row<'a> {
    let button = move |ui: &mut Ui<'_>, r: [f32; 4], e: &mut Edit| {
        if ui.icon_button(r, glyph, text, on) {
            act(e);
        }
    };
    layout::custom(40.0, 28.0, button).fill()
}

// ------------------------------------------------------------------------------------------------------------ the pages

/// Evenly see-through instead of fading down the layer. Switched on it starts wholly clear; the slider above sets how much.
fn clear_row<'a>(at: fn(&mut Edit) -> &mut Glass) -> Row<'a> {
    let control = layout::custom(44.0, 30.0, move |ui: &mut Ui<'_>, r: [f32; 4], e: &mut Edit| {
        let g = at(e);
        let was = g.even;
        ui.toggle(r[0] + r[2] - 44.0, r[1] + r[3] / 2.0 - 12.0, &mut g.even);
        if g.even && !was {
            g.translucency = 1.0;
        }
    });
    layout::row(vec![titled("circle-dashed", "Fully translucent").fill(), control])
}

/// The glass of a layer, group or plate, as it is now (`g`) and where it is changed.
fn glass_lines<'a>(g: &Glass, at: fn(&mut Edit) -> &mut Glass) -> Vec<Row<'a>> {
    let mut l = vec![switch("droplet", "Glass", move |e: &mut Edit| &mut at(e).enabled)];
    if !g.enabled {
        return l;
    }
    l.push(percent("sparkle", "Specular", move |e| &mut at(e).specular));
    // (the edge light on the outer side too, as Icon Composer's "Exterior" specular: only with some specular to show)
    if g.specular > 0.0 {
        l.push(percent("expand", "Exterior light", move |e| &mut at(e).exterior));
    }
    l.push(percent("focus", "Blur", move |e| &mut at(e).blur));
    l.push(percent("waves", "Refractivity", move |e| &mut at(e).refraction));
    l.push(percent("blend", "Translucency", move |e| &mut at(e).translucency));
    l.push(clear_row(at));
    l.push(percent("square-round-corner", "Bevel", move |e| &mut at(e).bevel));
    if g.bevel > 0.0 {
        l.push(percent("ruler", "Bevel width", move |e| &mut at(e).bevel_width));
    }
    l.push(percent("circle-dot", "Inner shadow", move |e| &mut at(e).inner_shadow));
    l.push(percent("sun", "Glow", move |e| &mut at(e).glow));
    l.push(percent("palette", "Coloured edge", move |e| &mut at(e).fringe));
    l.push(choice("moon", "Shadow", &all_of(ShadowKind::ALL, ShadowKind::label), move |e| &mut at(e).shadow));
    if g.shadow != ShadowKind::None {
        l.push(percent("gauge", "Shadow strength", move |e| &mut at(e).shadow_amount));
    }
    l
}

/// What a 3D object is made of and how thick it is, the same for one on the icon and one held in another.
fn body_lines<'a>(s: &Solid, at: fn(&mut Edit) -> &mut Solid) -> [Vec<Row<'a>>; 2] {
    let mut shape = Vec::new();
    if matches!(s.form, Shape3::Slab | Shape3::Star | Shape3::Extrude) {
        shape.push(slide("layers", "Thickness", 0.05..=1.0, "", move |e| &mut at(e).depth));
    }
    if matches!(s.form, Shape3::Cube | Shape3::Cylinder | Shape3::Slab | Shape3::Extrude) {
        shape.push(percent("square-round-corner", "Rounding", move |e| &mut at(e).bevel));
    }
    let mut matter = Vec::new();
    if matches!(s.material, Material::Glass | Material::Crystal) {
        matter.push(slide("waves", "Refraction", 1.0..=2.4, "", move |e| &mut at(e).ior));
        matter.push(percent("swatch-book", "Rainbow", move |e| &mut at(e).dispersion));
    }
    if s.material.clear() {
        matter.push(percent("droplet", "Colour depth", move |e| &mut at(e).density));
    }
    if s.material == Material::Crystal {
        matter.push(percent("cloud", "Cloudiness", move |e| &mut at(e).haze));
    }
    matter.push(percent("scan-line", "Roughness", move |e| &mut at(e).rough));
    [shape, matter]
}

fn solid_part<'a>(s: &Solid) -> Row<'a> {
    let [shape, matter] = body_lines(s, Edit::solid);
    let mut l = vec![
        heading("box", format!("3D: {}", s.form.label())),
        layout::note("Drag it on the icon to turn it. Alt+drag moves it."),
        choice("boxes", "Material", &all_of(&Material::ALL, Material::label), |e| &mut e.solid().material),
        colour_row("droplet", "Colour", s.colour, PickTarget::SolidColour),
        slide("rotate-cw", "Turn", -180.0..=180.0, "°", |e| &mut e.solid().turn),
        slide("flip-vertical", "Tilt", -90.0..=90.0, "°", |e| &mut e.solid().tilt),
        slide("orbit", "Roll", -180.0..=180.0, "°", |e| &mut e.solid().roll),
    ];
    l.extend(shape);
    if s.form == Shape3::Blobs {
        l.push(stepper("circle-plus", "Blobs", s.count.to_string(), |e, by| e.solid().count = (e.solid().count as i32 + by).clamp(1, 9) as u32));
        l.push(percent("blend", "Merge", |e| &mut e.solid().merge));
        l.push(layout::row(vec![act_button("shuffle", "Another arrangement", false, |e| e.solid().seed = e.solid().seed.wrapping_add(1))]));
    }
    l.extend(matter);
    l.push(slide("sun", "Light", 0.0..=360.0, "°", |e| &mut e.solid().light));
    l.push(percent("palette", "Coloured edge", |e| &mut e.solid().fringe));
    part(l)
}

/// The water on a 3D object, and what to put into it (seen through it when it is clear glass; listed under the layer).
fn water_part<'a>(s: &Solid, spray: &SprayEdit) -> Row<'a> {
    let mut buttons = vec![act_button("droplets", "Spray", spray.on, |e| e.spray.on = !e.spray.on)];
    if !s.drops.is_empty() {
        buttons.push(act_button("eraser", "Dry", false, |e| e.solid().drops.clear()));
    }
    let mut l = vec![named("droplets", "Water drops", layout::row(buttons))];
    if spray.on {
        l.push(percent("scaling", "Drop size", |e| &mut e.spray.size));
        l.push(percent("gauge", "Flow", |e| &mut e.spray.flow));
        l.push(percent_in("expand", "Spray width", 3.0..=60.0, |e| &mut e.spray.wide));
    }
    let forms = [("circle", Shape3::Sphere), ("square", Shape3::Cube), ("cylinder", Shape3::Cylinder)];
    l.push(named("cuboid", "Put inside", layout::row(forms.map(|(glyph, form)| act_button(glyph, "", false, move |e| e.acts.push(Act::PutInside(form)))).into())));
    part(l)
}

/// An object held in a 3D object: what it is made of, where it is in the glass and how big. It turns with the glass too.
pub(super) fn held_parts<'a>(s: &Solid, at: usize) -> Vec<Row<'a>> {
    let [shape, matter] = body_lines(s, Edit::inside);
    let mut l = vec![
        heading("box", format!("Inside: {}", s.form.label())),
        layout::note("Drag it on the icon to turn it in the glass; pick the layer above to turn them all."),
        text_row("tag", "Name", "held-name", s.label(), |e| &mut e.inside().name),
        choice("boxes", "Material", &all_of(&Material::ALL, Material::label), |e| &mut e.inside().material),
        colour_row("droplet", "Colour", s.colour, PickTarget::HeldColour(at)),
        slide("rotate-cw", "Turn", -180.0..=180.0, "°", |e| &mut e.inside().spin[0]),
        slide("flip-vertical", "Tilt", -90.0..=90.0, "°", |e| &mut e.inside().spin[1]),
        slide("orbit", "Roll", -180.0..=180.0, "°", |e| &mut e.inside().spin[2]),
        slide("arrow-right", "Move across", -1.0..=1.0, "", |e| &mut e.inside().at[0]),
        slide("arrow-up", "Move up", -1.0..=1.0, "", |e| &mut e.inside().at[1]),
        slide("zoom-in", "Move nearer", -1.0..=1.0, "", |e| &mut e.inside().at[2]),
        slide("scaling", "Size", 0.05..=2.0, "×", |e| &mut e.inside().scale),
    ];
    l.extend(shape);
    l.extend(matter);
    l.push(layout::row(vec![act_button("trash-2", "Take it out", false, |e| e.acts.push(Act::TakeOut))]));
    vec![part(l)]
}

fn paint_lines<'a>(e: &Edit) -> Vec<Row<'a>> {
    // the layer's own colours, one colour, or a gradient
    let mut l = vec![choice("brush", "Paint", &[(Paint::Original, "Original"), (Paint::Solid, "Solid"), (Paint::Gradient, "Gradient")], |e| &mut e.paint)];
    let g = &e.gradient;
    match e.paint {
        Paint::Original => {}
        Paint::Solid => l.push(colour_row("paint-bucket", "Fill", e.p.fill.unwrap_or([0.5; 3]), PickTarget::LayerFill)),
        Paint::Gradient => {
            l.push(choice("spline", "Type", &[(Run::Linear, "Linear"), (Run::Radial, "Radial"), (Run::Blobs, "Blobs")], |e| &mut e.run));
            l.push(colour_row("droplet", if e.run == Run::Blobs { "Base" } else { "From" }, g.a, PickTarget::GradFrom));
            if e.run != Run::Blobs {
                l.push(colour_row("droplet", "To", g.b, PickTarget::GradTo));
            }
            if e.run == Run::Linear {
                l.push(slide("compass", "Angle", 0.0..=360.0, "°", |e| &mut e.gradient.angle));
            }
            if e.run == Run::Blobs && g.blobs.count > 0 {
                l.extend(blob_lines(e));
            }
        }
    }
    l
}

fn blob_lines<'a>(e: &Edit) -> Vec<Row<'a>> {
    let count = e.gradient.blobs.count;
    let next = |e: &mut Edit, by: i32| e.blob = (e.blob as i32 + by).rem_euclid(e.gradient.blobs.count.max(1) as i32) as usize;
    let add = |e: &mut Edit| {
        if e.gradient.blobs.add() {
            e.blob = e.gradient.blobs.count as usize - 1;
        }
    };
    // (a gradient without blobs would turn back into a plain one: one stays)
    let remove = |e: &mut Edit| {
        if e.gradient.blobs.count > 1 {
            e.gradient.blobs.remove(e.blob);
            e.blob = e.blob.min(e.gradient.blobs.count as usize - 1);
        }
    };
    vec![
        stepper("circle-dot", "Blob", format!("{} of {count}", e.blob + 1), next),
        colour_row("droplet", "Colour", e.gradient.blobs.spots[e.blob].colour, PickTarget::GradBlob(e.blob)),
        percent_in("arrow-right", "Left", -20.0..=120.0, |e| &mut e.spot().at[0]),
        percent_in("arrow-down", "Top", -20.0..=120.0, |e| &mut e.spot().at[1]),
        percent_in("scaling", "Size", 5.0..=150.0, |e| &mut e.spot().size),
        layout::row(vec![act_button("plus", "Add blob", false, add), act_button("minus", "Remove", false, remove)]),
    ]
}

/// How many pixels are dark and how many light: red, green and blue over each other, white where all three are.
pub(super) fn histogram_row<'a>(bins: Arc<Histogram>) -> Row<'a> {
    /// this many steps of 256 in a bar
    const STEPS: usize = 2;
    layout::custom(180.0, 76.0, move |ui: &mut Ui<'_>, r: [f32; 4], _: &mut Edit| {
        ui.fill(r, 10.0, [0.07, 0.07, 0.08], 1.0);
        let [x, y, w, h] = [r[0] + 6.0, r[1] + 6.0, r[2] - 12.0, r[3] - 12.0];
        let bars: Vec<[f32; 3]> = (0..256 / STEPS).map(|i| [0, 1, 2].map(|c| bins[c * 256 + i * STEPS..][..STEPS].iter().sum::<u32>() as f32)).collect();
        // (what is wholly black or white may be most of a picture: it does not flatten the rest)
        let top = bars[1..bars.len() - 1].iter().flatten().fold(1.0f32, |a, b| a.max(*b));
        let wide = w / bars.len() as f32;
        for (i, bar) in bars.iter().enumerate() {
            let mut by: Vec<usize> = vec![0, 1, 2];
            by.sort_by(|a, b| bar[*a].total_cmp(&bar[*b]));
            // up to the lowest all three are there, up to the next two of them, then one
            let mut from = 0.0;
            for (k, c) in by.iter().enumerate() {
                let to = (bar[*c] / top).min(1.0) * h;
                if to > from {
                    let mut colour = [0.24, 0.24, 0.26];
                    by[k..].iter().for_each(|c| colour[*c] = 0.86);
                    ui.fill([x + i as f32 * wide, y + h - to, wide + 0.3, to - from], 0.0, colour, 1.0);
                    from = to;
                }
            }
        }
    })
    .fill()
}

/// The light and the colour of a photo.
fn light_part<'a>(e: &Edit) -> Row<'a> {
    let percent = |glyph: &'a str, title: &str, at: fn(&mut Edit) -> &mut f32| percent_in(glyph, title, -100.0..=100.0, at);
    let mut l = vec![heading("aperture", "Light and colour")];
    l.extend(e.histogram.clone().map(histogram_row));
    l.extend([
        slide("sun", "Exposure", -3.0..=3.0, " EV", |e| &mut e.p.adjust.exposure),
        percent("contrast", "Contrast", |e| &mut e.p.adjust.contrast),
        percent("sparkle", "Highlights", |e| &mut e.p.adjust.highlights),
        percent("moon", "Shadows", |e| &mut e.p.adjust.shadows),
        percent("flame", "Warmth", |e| &mut e.p.adjust.warmth),
        percent("droplet", "Tint", |e| &mut e.p.adjust.tint),
        percent("palette", "Saturation", |e| &mut e.p.adjust.saturation),
    ]);
    if !e.p.adjust.is_none() {
        l.push(layout::row(vec![act_button("rotate-ccw", "As it was taken", false, |e| e.p.adjust = Default::default())]));
    }
    part(l)
}

pub(super) fn layer_parts<'a>(e: &Edit, is_group: bool) -> Vec<Row<'a>> {
    let mut page = vec![text_row("tag", "Name", "node-name", String::new(), |e| &mut e.name)];
    if let Some(s) = &e.solid {
        page.push(water_part(s, &e.spray));
        page.push(solid_part(s));
    }
    let drawing = !is_group && e.solid.is_none();
    if e.photo {
        page.push(light_part(e));
    }

    let mut colour = vec![heading("palette", "Color")];
    if drawing {
        colour.extend(paint_lines(e));
    }
    colour.push(percent("contrast", "Opacity", |e| &mut e.p.opacity));
    colour.push(stepper("layers-2", "Blend mode", e.p.blend.label().to_string(), |e, by| {
        let at = Blend::ALL.iter().position(|b| *b == e.p.blend).unwrap_or(0) as i32;
        e.p.blend = Blend::ALL[(at + by).rem_euclid(Blend::ALL.len() as i32) as usize];
    }));
    page.push(part(colour));

    // (a 3D object has the same glass as a flat layer: its shadow, rim and the rest)
    let mut glass = vec![heading("sparkles", "Glass")];
    if is_group {
        glass.push(choice("group", "Mode", &all_of(GlassMode::ALL, GlassMode::label), |e| &mut e.p.glass_mode));
    }
    if is_group && e.p.glass_mode == GlassMode::Individual {
        glass.push(layout::note("Each layer in the group has its own glass."));
    } else {
        glass.extend(glass_lines(&e.p.glass, |e| &mut e.p.glass));
    }
    page.push(part(glass));

    let turns = [("flip-horizontal", SvgOp::FlipH), ("flip-vertical", SvgOp::FlipV), ("rotate-cw", SvgOp::RotateCw)];
    let mut tools: Vec<Row> = turns.into_iter().map(|(glyph, op)| act_button(glyph, "", false, move |e| e.acts.push(Act::Svg(op)))).collect();
    tools.push(act_button("crosshair", "", false, |e| e.acts.push(Act::Centre)));
    let mut place = vec![
        heading("sliders-horizontal", "Composition"),
        switch("eye", "Visible", |e: &mut Edit| &mut e.p.visible),
        slide("arrow-right", "Move across", -0.5..=0.5, "", |e| &mut e.p.offset[0]),
        slide("arrow-down", "Move down", -0.5..=0.5, "", |e| &mut e.p.offset[1]),
        slide("scaling", "Scale", 0.2..=2.0, "×", |e| &mut e.p.scale),
        layout::row(tools),
    ];
    if drawing {
        place.push(layout::row(vec![act_button("box", "Make 3D", false, |e| e.acts.push(Act::Make3d))]));
    }
    page.push(part(place));
    page
}

pub(super) fn plate_parts<'a>(e: &Edit) -> Vec<Row<'a>> {
    let b = &e.plate;
    let mut plate = vec![
        heading("square-round-corner", "Plate"),
        layout::note("The plate shape is set for all icons in the glass panel."),
        choice("paint-bucket", "Fill", &all_of(FillKind::ALL, FillKind::label), |e| &mut e.plate.fill),
    ];
    if matches!(b.fill, FillKind::Solid | FillKind::Gradient | FillKind::Auto) {
        plate.push(colour_row("droplet", if b.fill == FillKind::Gradient { "Top" } else { "Colour" }, b.top, PickTarget::BgTop));
    }
    if b.fill == FillKind::Gradient {
        plate.push(colour_row("droplet", "Bottom", b.bottom, PickTarget::BgBottom));
    }
    let mut glass = vec![heading("sparkles", "Glass")];
    glass.extend(glass_lines(&b.glass, |e| &mut e.plate.glass));
    vec![part(plate), part(glass)]
}

/// The look a look can be drawn as: its light or dark one.
pub(super) fn twin_of(look: Appearance) -> Appearance {
    match look {
        Appearance::Default => Appearance::Dark,
        Appearance::Dark => Appearance::Default,
        Appearance::ClearLight => Appearance::ClearDark,
        Appearance::ClearDark => Appearance::ClearLight,
        Appearance::TintedLight => Appearance::TintedDark,
        Appearance::TintedDark => Appearance::TintedLight,
    }
}

pub(super) fn part<'a>(lines: Vec<Row<'a>>) -> Row<'a> {
    layout::column(lines).gap(8.0)
}

/// A section's title with a glyph before it.
pub(super) fn heading<'a>(glyph: &'a str, text: impl Into<String>) -> Row<'a> {
    let sign = layout::custom(14.0, 14.0, move |ui: &mut Ui<'_>, r: [f32; 4], _: &mut Edit| ui.glyph(r[0] + 7.0, r[1] + 7.0, 14.0, glyph, ui.ink, 0.55));
    layout::row(vec![sign, layout::section(text)]).gap(6.0)
}

/// One of many names, a line each.
pub(super) fn quiet_name<'a>(text: String) -> Row<'a> {
    layout::custom(60.0, 14.0, move |ui: &mut Ui<'_>, r: [f32; 4], _: &mut Edit| {
        let text = fit(ui, &text, 12.0, false, r[2]);
        ui.text_raw(r[0] + 8.0, r[1] + 11.0, &text, 12.0, false, ui.ink, 0.75, Align::Left);
    })
    .fill()
}

pub(super) fn link<'a>(text: impl Into<String>, act: impl Fn() -> Act + 'a) -> Row<'a> {
    let text = text.into();
    layout::custom(120.0, 20.0, move |ui: &mut Ui<'_>, r: [f32; 4], e: &mut Edit| {
        if reset_link(ui, r[0] + r[2], r[1] + 14.0, &text) {
            e.acts.push(act());
        }
    })
}


/// The colour of the look tinted by the icon.
pub(super) fn tint_part<'a>(doc: &IconDoc) -> Row<'a> {
    let mut lines = vec![heading("pipette", "Tinted by icon"), switch("pencil", "Choose the colour myself", |e: &mut Edit| &mut e.by_hand)];
    lines.push(match doc.icon_tint {
        Some(c) => colour_row("droplet", "Colour", c, PickTarget::IconTint),
        None => layout::note("The colour comes from the colours of the layers."),
    });
    part(lines)
}

pub(super) fn icon_part<'a>() -> Row<'a> {
    part(vec![
        heading("image", "Icon"),
        switch("monitor", "Live in the shell", |e: &mut Edit| &mut e.live),
        switch("sparkles", "Glass changes too (all icons)", |e: &mut Edit| &mut e.live_glass),
        layout::row(vec![act_button("file-image", "Export…", false, |e| e.acts.push(Act::Export)), act_button("rotate-ccw", "Back to original", false, |e| e.acts.push(Act::Original))]),
        layout::row(vec![act_button("trash-2", "Reset all icons…", false, |e| e.acts.push(Act::ResetAll))]),
    ])
}
