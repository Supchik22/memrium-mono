//! The few colours every widget needs, and how the controls (switches, sliders, segmented pickers) are built.

/// How an on / off switch is drawn: as the texture draws it, or in a look of its own over any texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SwitchLook {
    /// a groove and a knob, as the theme makes them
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
    /// the playful looks (see `playful`): a liquid knob, a wave that comes alive, a comb with a running peak, three
    /// beads, a ring that draws itself, dots that soak
    Drop,
    Wave,
    Comb,
    Beads,
    Orbit,
    Ink,
}

impl SwitchLook {
    pub const ALL: [SwitchLook; 11] = [SwitchLook::Texture, SwitchLook::Classic, SwitchLook::Handle, SwitchLook::Ring, SwitchLook::Tick, SwitchLook::Drop, SwitchLook::Wave, SwitchLook::Comb, SwitchLook::Beads, SwitchLook::Orbit, SwitchLook::Ink];

    pub fn name(self) -> &'static str {
        match self {
            SwitchLook::Texture => "texture",
            SwitchLook::Classic => "classic",
            SwitchLook::Handle => "handle",
            SwitchLook::Ring => "ring",
            SwitchLook::Tick => "tick",
            SwitchLook::Drop => "drop",
            SwitchLook::Wave => "wave",
            SwitchLook::Comb => "comb",
            SwitchLook::Beads => "beads",
            SwitchLook::Orbit => "orbit",
            SwitchLook::Ink => "ink",
        }
    }

    pub fn parse(s: &str) -> SwitchLook {
        SwitchLook::ALL.into_iter().find(|f| f.name() == s).unwrap_or_default()
    }
}

/// The shapes a slider can have, as (name in a theme, label). `Controls::slider` is an index here.
pub const SLIDERS: [(&str, &str); 14] = [("texture", "Plain"), ("handle", "Handle"), ("hairline", "Hairline"), ("volume", "Volume"), ("bead", "Bead"), ("glow", "Glow"), ("disc", "Disc"), ("adwaita", "Adwaita"), ("drop", "Drop"), ("wave", "Wave"), ("comb", "Comb"), ("beads", "Beads"), ("arc", "Arc"), ("ink", "Ink")];

/// The index of the slider shape called `name` (0 when there is none).
pub fn slider_shape(name: &str) -> u8 {
    SLIDERS.iter().position(|l| l.0 == name).unwrap_or(0) as u8
}

/// The red of destructive buttons and errors unless the theme says otherwise.
pub const DANGER: [f32; 3] = [1.0, 0.27, 0.23];

static DANGER_RGB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// The theme's danger colour, for this whole program (the runtime sets it from the shell's appearance).
pub fn set_danger(c: [f32; 3]) {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u32);
    DANGER_RGB.store(r << 16 | g << 8 | b, std::sync::atomic::Ordering::Relaxed);
}

pub fn danger() -> [f32; 3] {
    let v = DANGER_RGB.load(std::sync::atomic::Ordering::Relaxed);
    if v == u32::MAX {
        return DANGER;
    }
    [16, 8, 0].map(|s| (v >> s & 255) as f32 / 255.0)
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
            Tone::Danger => danger(),
            Tone::Info => [0.19, 0.69, 0.78],
            Tone::Special => [0.69, 0.32, 0.87],
            Tone::Pink => [1.0, 0.24, 0.45],
            Tone::Indigo => [0.35, 0.34, 0.84],
            Tone::Yellow => [1.0, 0.80, 0.04],
            Tone::Grey => [0.56, 0.58, 0.62],
        }
    }
}

/// How the controls look: the theme, and what the user turns on top of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    /// 0 .. 1.5: how much the theme's shadows and fades stand out
    pub depth: f32,
    /// 0 .. 1: how round the corners are, as a share of the theme's own roundness
    pub round: f32,
    /// several accent colours by context (switches green, a battery green or amber, a warning orange ...), the main one
    /// staying the accent
    pub multi: bool,
    /// the shape of switches (the theme's)
    pub switch: SwitchLook,
    /// the shape of sliders (the theme's), an index in [`SLIDERS`]
    pub slider: u8,
    /// the theme: what every surface is made of (see `stylesheet`)
    pub sheet: &'static crate::stylesheet::Sheet,
}

impl Default for Controls {
    fn default() -> Controls {
        crate::stylesheet::Sheet::memrium().apply(Controls { depth: 1.0, round: 1.0, multi: false, switch: SwitchLook::Drop, slider: 0, sheet: crate::stylesheet::Sheet::memrium() })
    }
}

impl Controls {
    /// The colour for a tone: the accent when there is a single one.
    pub fn tone(&self, accent: [f32; 3], tone: Tone) -> [f32; 3] {
        // (danger is not a decoration: it keeps its colour with a single accent too)
        if self.multi || tone == Tone::Danger { tone.colour(accent) } else { accent }
    }

    /// A corner radius that is `full` at roundness 1 and a squarer one below it.
    pub fn radius(&self, full: f32) -> f32 {
        full * (0.28 + 0.72 * (self.round * self.sheet.rules(false).roundness).clamp(0.0, 1.0))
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
        let ink = crate::design::ink(accent, dark);
        Style { dark, ink, accent, controls: Controls::default() }
    }

    pub fn with_controls(mut self, controls: Controls) -> Style {
        // the theme says how much of the accent the text has
        self.ink = crate::design::ink_tinted(self.accent, self.dark, controls.sheet.rules(self.dark).ink_tint);
        self.controls = controls;
        self
    }
}

impl Default for Style {
    fn default() -> Style {
        Style::new(true, [0.23, 0.55, 1.0])
    }
}
