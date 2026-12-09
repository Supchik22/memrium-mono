//! The few colours every widget needs, and how the controls (switches, sliders, segmented pickers) are built.

/// How the controls look: what they are made of. The shapes are the same in every kind (roundness and thickness are separate
/// settings); only the texture changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ControlKind {
    /// domed keys with a pale ring, sunk grooves: like the keys of a pocket calculator
    #[default]
    Keys,
    /// flat fills
    Flat,
    /// clear glass: a pale gradient, a bright rim and a highlight on top, like the shell's Liquid Glass
    Glass,
    /// frosted plates: even, matte, a hairline rim and a wide soft shadow, nothing glossy
    Frost,
    /// clay: the same stuff as the surface, pressed up from it with a light edge and a dark one
    Soft,
    /// ink and paper: ring knobs, pale beds, outlined fields and cards; the accent for what is on or chosen (with a graphite accent it is
    /// plain black and white)
    Mono,
    /// between Keys and Mono: white pearls, softly domed, on pale flat grooves; the accent where something is on or chosen
    Pearl,
    /// jelly, like the plates of the Memrium icons: a body light at the top and deep at the bottom, light coming through
    /// its lower edge, a soft shadow in its own colour; the accent for what is on or chosen, white jelly for the rest
    Jelly,
}

impl ControlKind {
    pub const ALL: [ControlKind; 8] = [ControlKind::Keys, ControlKind::Flat, ControlKind::Glass, ControlKind::Frost, ControlKind::Soft, ControlKind::Mono, ControlKind::Pearl, ControlKind::Jelly];

    /// The name it has in the look file the shell writes (`controls = "glass"`).
    pub fn name(self) -> &'static str {
        match self {
            ControlKind::Keys => "keys",
            ControlKind::Flat => "flat",
            ControlKind::Glass => "glass",
            ControlKind::Frost => "frost",
            ControlKind::Soft => "soft",
            ControlKind::Mono => "mono",
            ControlKind::Pearl => "pearl",
            ControlKind::Jelly => "jelly",
        }
    }

    /// The kind a name stands for; an unknown one is `Keys`.
    pub fn parse(s: &str) -> ControlKind {
        ControlKind::ALL.into_iter().find(|k| k.name() == s).unwrap_or_default()
    }
}

/// A signature on top of the `Mono` texture: the same ring knobs, pale beds and outlines, with one idea added. Other textures ignore it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Flavour {
    #[default]
    Plain,
    /// what is on glows in the accent (a soft light round the filled track, the chosen segment, the primary button)
    Halo,
    /// every outline is a hairline lit from above: light on its upper edge, fading below
    Edge,
    /// the accent drifts in hue along what it fills (a track, a button), like an aurora
    Aurora,
    /// neutral controls are outlines only (a ring button, a ring switch, an outlined card); the accent stays solid
    Line,
    /// the greys take a hint of the accent: beds, rings, outlines and neutral buttons
    Tint,
}

impl Flavour {
    pub const ALL: [Flavour; 6] = [Flavour::Plain, Flavour::Halo, Flavour::Edge, Flavour::Aurora, Flavour::Line, Flavour::Tint];

    pub fn name(self) -> &'static str {
        match self {
            Flavour::Plain => "plain",
            Flavour::Halo => "halo",
            Flavour::Edge => "edge",
            Flavour::Aurora => "aurora",
            Flavour::Line => "line",
            Flavour::Tint => "tint",
        }
    }

    pub fn parse(s: &str) -> Flavour {
        Flavour::ALL.into_iter().find(|f| f.name() == s).unwrap_or_default()
    }
}

/// How an on / off switch is drawn: as the texture draws it, or in a look of its own over any texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SwitchLook {
    /// what the control texture makes of it
    #[default]
    Texture,
    /// a pill with a white round knob and a shadow
    Classic,
    /// a tall pill handle in a gap, the same as the slider's
    Handle,
    /// an outline when off, a filled pill when on, a dot for a knob
    Ring,
    /// a round knob with a tick (on) or a cross (off) in it
    Tick,
}

impl SwitchLook {
    pub const ALL: [SwitchLook; 5] = [SwitchLook::Texture, SwitchLook::Classic, SwitchLook::Handle, SwitchLook::Ring, SwitchLook::Tick];

    pub fn name(self) -> &'static str {
        match self {
            SwitchLook::Texture => "texture",
            SwitchLook::Classic => "classic",
            SwitchLook::Handle => "handle",
            SwitchLook::Ring => "ring",
            SwitchLook::Tick => "tick",
        }
    }

    pub fn parse(s: &str) -> SwitchLook {
        SwitchLook::ALL.into_iter().find(|f| f.name() == s).unwrap_or_default()
    }
}

/// The parts of a theme that can be drawn in more than one look, apart from the texture: (key, title, the looks as
/// (name, label)). Look 0 of each is "as the texture draws it". `Controls::parts` holds the chosen look of each, in this order.
pub const PARTS: [(&str, &str, &[(&str, &str)]); 5] = [
    ("slider", "Sliders", &[("texture", "Texture"), ("handle", "Handle"), ("hairline", "Hairline"), ("volume", "Volume"), ("bead", "Bead"), ("glow", "Glow")]),
    ("check", "Check boxes", &[("texture", "Texture"), ("square", "Square"), ("round", "Round"), ("tick", "Tick"), ("soft", "Soft")]),
    ("radio", "Radio buttons", &[("texture", "Texture"), ("dot", "Dot"), ("ring", "Ring"), ("solid", "Solid")]),
    ("button", "Buttons", &[("texture", "Texture"), ("flat", "Flat"), ("outline", "Outline"), ("tint", "Tint"), ("lift", "Lift")]),
    ("field", "Text fields", &[("texture", "Texture"), ("underline", "Underline"), ("outline", "Outline"), ("filled", "Filled")]),
];

/// The index of the look called `name` for part `part` of [`PARTS`] (0, the texture's, when there is none).
pub fn part_look(part: usize, name: &str) -> u8 {
    PARTS.get(part).and_then(|p| p.2.iter().position(|l| l.0 == name)).unwrap_or(0) as u8
}

/// What a colour is for. With a single accent they are all the accent; with several, each has a colour of its own and
/// only `Primary` follows the accent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Primary,
    /// an on / off switch, something that is fine
    Success,
    /// something that wants care
    Warning,
    /// something wrong, or today
    Danger,
    /// a second kind of thing next to the main one (an input beside an output)
    Info,
    /// a third kind
    Special,
    Pink,
    Indigo,
    Yellow,
    Grey,
}

impl Tone {
    /// The colour of this tone beside `accent` (which is `Primary`).
    pub fn colour(self, accent: [f32; 3]) -> [f32; 3] {
        match self {
            Tone::Primary => accent,
            Tone::Success => [0.20, 0.78, 0.35],
            Tone::Warning => [1.0, 0.58, 0.0],
            Tone::Danger => [1.0, 0.27, 0.23],
            Tone::Info => [0.19, 0.69, 0.78],
            Tone::Special => [0.69, 0.32, 0.87],
            Tone::Pink => [1.0, 0.24, 0.45],
            Tone::Indigo => [0.35, 0.34, 0.84],
            Tone::Yellow => [1.0, 0.80, 0.04],
            Tone::Grey => [0.56, 0.58, 0.62],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub kind: ControlKind,
    /// 0 .. 1: how much the keys stand out (their shadow and the dome of their face)
    pub depth: f32,
    /// 0 .. 1: how round the corners are (0 nearly square, 1 pills and discs)
    pub round: f32,
    /// the chosen segment is in the accent colour (instead of a light key)
    pub accent_pick: bool,
    /// several accent colours by context (switches green, a battery green or amber, a warning orange ...), the main one
    /// staying the accent
    pub multi: bool,
    /// 0 .. 1: how thick switches and sliders are: 0 slim (a low track, a knob squashed into a short pill), 1 the full
    /// round size
    pub thickness: f32,
    /// the idea added to `Mono`
    pub flavour: Flavour,
    /// how switches are drawn
    pub switch: SwitchLook,
    /// the look chosen for each of [`PARTS`]
    pub parts: [u8; 5],
}

impl Default for Controls {
    fn default() -> Controls {
        Controls { kind: ControlKind::Keys, depth: 1.0, round: 1.0, accent_pick: false, multi: false, thickness: 0.0, flavour: Flavour::Plain, switch: SwitchLook::Texture, parts: [0; 5] }
    }
}

impl Controls {
    /// The colour for a tone: the accent when there is a single one.
    pub fn tone(&self, accent: [f32; 3], tone: Tone) -> [f32; 3] {
        if self.multi { tone.colour(accent) } else { accent }
    }

    /// `slim` at thickness 0, `full` at 1.
    pub fn thick(&self, slim: f32, full: f32) -> f32 {
        slim + (full - slim) * self.thickness.clamp(0.0, 1.0)
    }

    /// A corner radius that is `full` at roundness 1 and a squarer one below it.
    pub fn radius(&self, full: f32) -> f32 {
        full * (0.28 + 0.72 * self.round.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub dark: bool,
    /// text and line colour
    pub ink: [f32; 3],
    pub accent: [f32; 3],
    pub controls: Controls,
}

impl Style {
    pub fn new(dark: bool, accent: [f32; 3]) -> Style {
        let ink = if dark { [0.95, 0.96, 0.99] } else { [0.10, 0.12, 0.18] };
        Style { dark, ink, accent, controls: Controls::default() }
    }

    pub fn with_controls(mut self, controls: Controls) -> Style {
        self.controls = controls;
        self
    }
}

impl Default for Style {
    fn default() -> Style {
        Style::new(true, [0.23, 0.55, 1.0])
    }
}
