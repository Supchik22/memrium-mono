//! More pages of Settings: Notifications, Date & Time, Sound, Network and Power & Battery. Each page is a few groups,
//! each group a card with a small heading above it.

use chebrium::layout::{self, Node};
use super::*;
use crate::sysctl::Cmd;
use crate::theme::{Corner, OsdPlace, OsdStyle};

fn title(ui: &mut Ui, x: f32, y: f32, name: &str) {
    ui.text(x, y + 52.0, name, 22.0, true, ui.ink, 0.97, Align::Left);
}

/// A page: its title and the groups under it.
fn show<S>(ui: &mut Ui, x: f32, y: f32, cw: f32, name: &str, groups: Vec<Node<'_, S>>, state: &mut S) {
    title(ui, x, y, name);
    layout::column(groups).gap(24.0).show(ui, x, y + 70.0, cw, state);
}

/// A button on its own line, at the left.
fn lone<'a, S: 'a>(button: Node<'a, S>) -> Node<'a, S> {
    layout::row(vec![button, layout::spacer()])
}

pub(super) fn page_notifications(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>) {
    struct S<'s> {
        n: &'s mut crate::theme::NotifyPrefs,
        most: f32,
        acts: &'s mut Vec<SettingsAction>,
    }
    let most = ctx.cfg.notifications.max_shown as f32;
    let mut st = S { n: &mut ctx.cfg.notifications, most, acts: actions };
    let corners = [(Corner::Auto, "Auto"), (Corner::TopRight, "Top right"), (Corner::TopLeft, "Top left"), (Corner::BottomRight, "Bottom right"), (Corner::BottomLeft, "Bottom left")];
    let groups = vec![
        layout::group("DELIVERY", vec![layout::switch_row("Do not disturb", |s: &mut S| &mut s.n.dnd), layout::separator(), layout::note("Only urgent notifications are shown while it is on.")]),
        layout::group("POSITION", vec![layout::form_row("Corner", layout::pick(&corners, |s: &mut S| &mut s.n.corner)), layout::note("Auto puts them under a top bar, or in the bottom corner over a taskbar.")]),
        layout::group("HOW LONG", vec![layout::form_row("Stay for", layout::slider_unit(2.0..=20.0, " s", |s: &mut S| &mut s.n.seconds)), layout::form_row("Show at most", layout::slider(1.0..=8.0, |s: &mut S| &mut s.most))]),
        lone(layout::button("Show a test notification", |s: &mut S| s.acts.push(SettingsAction::TestNotification))),
    ];
    show(ui, x, y, cw, "Notifications", groups, &mut st);
    st.n.seconds = st.n.seconds.round();
    st.n.max_shown = st.most.round().max(1.0) as u32;
}

/// The indicator that volume, brightness and media keys show.
pub(super) fn page_osd(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>) {
    struct S<'s> {
        o: &'s mut crate::theme::OsdPrefs,
        test: bool,
    }
    let before = ctx.cfg.osd;
    let mut st = S { o: &mut ctx.cfg.osd, test: false };
    let styles = [(OsdStyle::Bar, "Bar"), (OsdStyle::Pill, "Pill"), (OsdStyle::Vertical, "Vertical")];
    let places = [(OsdPlace::Bottom, "Bottom"), (OsdPlace::Top, "Top"), (OsdPlace::Left, "Left"), (OsdPlace::Right, "Right"), (OsdPlace::Centre, "Centre")];
    let groups = vec![
        layout::group("SHOW", vec![layout::switch_row("When a key changes the volume or the brightness", |s: &mut S| &mut s.o.show), layout::separator(), layout::switch_row("Also for play, pause, next and previous", |s: &mut S| &mut s.o.media)]),
        layout::group(
            "LOOK",
            vec![
                layout::form_row("Style", layout::pick(&styles, |s: &mut S| &mut s.o.style)),
                layout::form_row("Size", layout::slider(0.7..=1.6, |s: &mut S| &mut s.o.scale)),
                layout::form_row("Glass tint", layout::slider(0.0..=1.0, |s: &mut S| &mut s.o.tint)),
                layout::form_row("Fill", layout::pick(&[(true, "Accent"), (false, "White")], |s: &mut S| &mut s.o.accent)),
            ],
        ),
        layout::group("PLACE AND TIME", vec![layout::form_row("Where", layout::pick(&places, |s: &mut S| &mut s.o.place)), layout::form_row("Stay for", layout::slider_unit(0.6..=5.0, " s", |s: &mut S| &mut s.o.seconds)), layout::switch_row("Show the percentage", |s: &mut S| &mut s.o.percent)]),
        layout::group("SOUND", vec![layout::switch_row("Tick when the volume changes", |s: &mut S| &mut s.o.sound)]),
        lone(layout::button("Show the indicator", |s: &mut S| s.test = true)),
    ];
    show(ui, x, y, cw, "On-screen indicator", groups, &mut st);
    st.o.seconds = (st.o.seconds * 10.0).round() / 10.0;
    // any change shows it at once, so the look can be judged while it is being set
    if st.test || *st.o != before {
        actions.push(SettingsAction::TestOsd);
    }
}

pub(super) fn page_datetime(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32) {
    let c = &mut ctx.theme.ui.clock;
    let shown = crate::widget::format_time(&c.format());
    let now = layout::custom(0.0, 40.0, move |ui, r, _: &mut crate::theme::ClockPrefs| {
        let ink = ui.ink;
        ui.text_raw(r[0], r[1] + 29.0, &shown, 26.0, false, ink, 0.95, Align::Left);
    });
    let groups = vec![
        layout::group("THE CLOCK IN THE PANEL", vec![now, layout::note("A clock with a format of its own in Panels keeps it.")]),
        layout::group(
            "FORMAT",
            vec![
                layout::switch_row("24-hour time", |c: &mut crate::theme::ClockPrefs| &mut c.hour24),
                layout::switch_row("Show seconds", |c: &mut crate::theme::ClockPrefs| &mut c.seconds),
                layout::switch_row("Show the day and date", |c: &mut crate::theme::ClockPrefs| &mut c.date),
            ],
        ),
        layout::group("CALENDAR", vec![layout::form_row("The week starts on", layout::pick(&[(true, "Monday"), (false, "Sunday")], |c: &mut crate::theme::ClockPrefs| &mut c.week_monday))]),
    ];
    show(ui, x, y, cw, "Date & Time", groups, c);
}

pub(super) fn page_sound(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>) {
    struct S<'s> {
        percent: f32,
        muted: bool,
        a: &'s mut crate::theme::AnimStyle,
    }
    let volume = ctx.sys.volume.map(|v| (v.min(1.5) * 100.0).round());
    let muted = ctx.sys.muted;
    let mut st = S { percent: volume.unwrap_or(0.0), muted, a: &mut ctx.theme.animations };
    let output = match volume {
        Some(_) => vec![
            layout::form_row("Volume", layout::slider_unit(0.0..=100.0, "%", |s: &mut S| &mut s.percent)),
            layout::switch_row("Mute", |s: &mut S| &mut s.muted),
            layout::note("Choose the output device, and the volume of each app, from the sound icon on the panel."),
        ],
        None => vec![layout::note("No sound server found (PipeWire with wpctl).")],
    };
    let groups = vec![
        layout::group("OUTPUT", output),
        layout::group("INTERFACE SOUNDS", vec![layout::switch_row("Play sounds for the interface", |s: &mut S| &mut s.a.sounds), layout::form_row("Their volume", layout::slider(0.0..=1.0, |s: &mut S| &mut s.a.sound_volume))]),
    ];
    show(ui, x, y, cw, "Sound", groups, &mut st);
    if volume.is_some_and(|v| v != st.percent) {
        actions.push(SettingsAction::Sys(Cmd::SetVolume(st.percent / 100.0)));
    }
    if st.muted != muted {
        actions.push(SettingsAction::Sys(Cmd::ToggleMute));
    }
}

pub(super) fn page_network(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>) {
    struct S {
        wifi: bool,
        bluetooth: bool,
    }
    let was = (ctx.sys.wifi.as_ref().is_some_and(|w| w.enabled), ctx.sys.bluetooth.as_ref().is_some_and(|b| b.powered));
    let mut st = S { wifi: was.0, bluetooth: was.1 };
    let wifi = match &ctx.sys.wifi {
        Some(w) => {
            let line = match (&w.ssid, w.enabled) {
                (Some(s), true) => format!("{}  {}", crate::i18n::tr("Connected to"), s),
                (None, true) => crate::i18n::tr("Not connected").into_owned(),
                _ => crate::i18n::tr("Off").into_owned(),
            };
            vec![layout::switch_row("Wi-Fi", |s: &mut S| &mut s.wifi), layout::hint(line)]
        }
        None => vec![layout::note("No Wi-Fi adapter found.")],
    };
    let bluetooth = match &ctx.sys.bluetooth {
        Some(b) => {
            let mut lines = vec![layout::switch_row("Bluetooth", |s: &mut S| &mut s.bluetooth)];
            if b.powered {
                lines.push(layout::hint(format!("{} {}", b.connected, crate::i18n::tr("devices connected"))));
            }
            lines
        }
        None => vec![layout::note("No Bluetooth adapter found.")],
    };
    let groups = vec![layout::group("WI-FI", wifi), layout::group("BLUETOOTH", bluetooth), layout::note("Join a network, or leave one, from the Wi-Fi icon on the panel.")];
    show(ui, x, y, cw, "Network", groups, &mut st);
    if st.wifi != was.0 {
        actions.push(SettingsAction::Sys(Cmd::SetWifi(st.wifi)));
    }
    if st.bluetooth != was.1 {
        actions.push(SettingsAction::Sys(Cmd::SetBluetooth(st.bluetooth)));
    }
}

pub(super) fn page_power(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>) {
    use crate::gpu;
    struct S<'s> {
        profile: usize,
        charge: usize,
        efficient: bool,
        mode: usize,
        shell: usize,
        card_on: bool,
        power: &'s mut crate::idle::IdlePrefs,
    }
    let profiles: Vec<String> = ctx.sys.profiles.iter().rev().cloned().collect();
    let order = crate::sysctl::charge_order(&ctx.sys.charge_types);
    let gpus = gpu::detect();
    let graphics = gpu::hybrid(&gpus) || gpu::has_nvidia();
    let mode = gpu::load_mode();
    let cur_profile = ctx.sys.profile.clone().unwrap_or_default();
    let cur_charge = ctx.sys.charge.clone().unwrap_or_default();
    let mut st = S {
        profile: profiles.iter().position(|p| *p == cur_profile).unwrap_or(0),
        charge: order.iter().position(|k| *k == cur_charge).unwrap_or(0),
        efficient: crate::efficiency::enabled(),
        mode: gpu::Mode::ALL.iter().position(|m| *m == mode).unwrap_or(0),
        shell: usize::from(gpu::shell_dedicated()),
        card_on: graphics && !gpu::dedicated_off(),
        power: &mut ctx.cfg.power,
    };
    let was = (st.profile, st.charge, st.efficient, st.mode, st.shell, st.card_on);
    let mut groups: Vec<Node<S>> = Vec::new();
    if !profiles.is_empty() {
        let names: Vec<(usize, &str)> = profiles.iter().map(|p| match p.as_str() { "power-saver" => "Power saver", "balanced" => "Balanced", "performance" => "Performance", _ => "Other" }).enumerate().collect();
        groups.push(layout::group("POWER PROFILE", vec![layout::form_row("Mode", layout::pick(&names, |s: &mut S| &mut s.profile))]));
    }
    if let Some((pct, charging)) = ctx.sys.battery {
        let state = if ctx.sys.usb_c { "On USB-C power (limited)" } else if pct >= 100 { "Fully charged" } else if charging { "Charging" } else { "On battery" };
        let bar = layout::custom(0.0, 8.0, move |ui, r, _: &mut S| {
            let colour = if pct < 15 && !charging { ui.tone(chebrium::style::Tone::Danger) } else if pct < 30 && !charging { ui.tone(chebrium::style::Tone::Warning) } else if ui.controls.multi { ui.tone(chebrium::style::Tone::Success) } else { ui.accent };
            let ink = ui.ink;
            ui.fill(r, 4.0, ink, 0.14);
            ui.fill([r[0], r[1], (r[2] * pct as f32 / 100.0).max(8.0), r[3]], 4.0, colour, 1.0);
        });
        let mut lines = vec![layout::row(vec![layout::label(state).fill(), layout::name(format!("{pct}%"))]), bar];
        if let Some(h) = ctx.sys.health {
            lines.push(layout::hint(format!("{}: {h}%", crate::i18n::tr("Battery health"))));
        }
        if ctx.sys.charge_types.len() > 1 {
            let names: Vec<(usize, &str)> = order.iter().map(|k| crate::sysctl::charge_label(k)).enumerate().collect();
            lines.push(layout::form_row("Charging", layout::pick(&names, |s: &mut S| &mut s.charge)));
            lines.push(layout::note(crate::sysctl::charge_note(&cur_charge)));
        }
        groups.push(layout::group("BATTERY", lines));
    }
    // maximum efficiency: square windows, nothing see-through, no blur, shadows or animations (the theme itself is kept)
    groups.push(layout::group("EFFICIENCY", vec![layout::switch_row("Maximum efficiency", |s: &mut S| &mut s.efficient), layout::note("Square windows, no transparency, blur, shadows or animations. Your theme comes back when it is off.")]));
    // the graphics cards of a hybrid laptop, and which one programs start on
    if graphics {
        let mut lines: Vec<Node<S>> = gpus
            .iter()
            .map(|g| {
                let state = match g.power.as_deref() {
                    Some("suspended") => "powered down",
                    Some("active") => "active",
                    _ => "",
                };
                let role = if g.integrated { "integrated" } else { "dedicated" };
                layout::label(format!("{}  ({role}{}{state})", g.name, if state.is_empty() { "" } else { ", " }))
            })
            .collect();
        let modes: Vec<(usize, &str)> = gpu::Mode::ALL.iter().map(|m| m.label()).enumerate().collect();
        lines.push(layout::form_row("Programs run on", layout::pick(&modes, |s: &mut S| &mut s.mode)));
        lines.push(layout::note(gpu::Mode::ALL[st.mode].describe()));
        lines.push(layout::form_row("The shell draws on", layout::pick(&[(0usize, "Integrated"), (1, "Dedicated")], |s: &mut S| &mut s.shell)));
        lines.push(layout::note("Takes effect at the next login. Dedicated can be faster, and keeps the card awake."));
        // the card itself: off, it is unloaded and removed from the bus and draws nothing; on, it wakes when a program asks for it
        lines.push(if gpu::switching() { layout::form_row("Dedicated card", layout::hint("working...")) } else { layout::switch_row("Dedicated card", |s: &mut S| &mut s.card_on) });
        lines.push(layout::note(match gpu::switch_error() {
            Some(e) => format!("Not switched: {e}."),
            None if !st.card_on => "Switched off: the card is removed from the system and uses no power. Switch it on to play or render on it.".to_string(),
            None => "Switch it off to save the most battery. It cannot be switched off while a program is using it.".to_string(),
        }));
        groups.push(layout::group("GRAPHICS", lines));
    }
    groups.push(layout::group(
        "WHEN THE COMPUTER IS NOT USED",
        vec![
            layout::form_row("Lock screen after", layout::slider_unit(0.0..=60.0, " min", |s: &mut S| &mut s.power.lock_min)),
            layout::form_row("Screen off after", layout::slider_unit(0.0..=60.0, " min", |s: &mut S| &mut s.power.screen_off_min)),
            layout::form_row("Suspend after", layout::slider_unit(0.0..=60.0, " min", |s: &mut S| &mut s.power.suspend_min)),
            layout::switch_row("Lock the screen before sleeping", |s: &mut S| &mut s.power.lock_on_sleep),
            layout::note("0 means never. Anything that keeps the screen awake (a video) postpones all three."),
        ],
    ));
    show(ui, x, y, cw, "Power & Battery", groups, &mut st);

    for v in [&mut st.power.lock_min, &mut st.power.screen_off_min, &mut st.power.suspend_min] {
        *v = v.round();
    }
    if st.profile != was.0 {
        actions.push(SettingsAction::Sys(Cmd::SetProfile(profiles[st.profile].clone())));
    }
    if st.charge != was.1 {
        actions.push(SettingsAction::Sys(Cmd::SetCharge(order[st.charge].clone())));
    }
    if st.efficient != was.2 {
        crate::efficiency::set(st.efficient);
    }
    if st.mode != was.3 {
        gpu::save_mode(gpu::Mode::ALL[st.mode]);
    }
    if st.shell != was.4 {
        gpu::save_shell_dedicated(st.shell == 1);
    }
    if st.card_on != was.5 {
        gpu::switch_dedicated(st.card_on, |_| {});
    }
}

/// The installed programs, read once when the Programs page is first shown.
fn installed_apps() -> &'static [crate::apps::AppEntry] {
    static APPS: std::sync::OnceLock<Vec<crate::apps::AppEntry>> = std::sync::OnceLock::new();
    APPS.get_or_init(|| crate::apps::scan().into_iter().filter(|a| a.id != crate::apps::SETTINGS_ID).collect())
}

/// A program's icon read from its own file, for a painter that has no atlas of them (Settings as its own program). Read
/// once; None where the program or a readable picture is not there.
pub(super) fn app_picture(id: &str) -> Option<std::sync::Arc<chebrium::picture::Pic>> {
    type Cache = std::collections::HashMap<String, Option<std::sync::Arc<chebrium::picture::Pic>>>;
    thread_local!(static CACHE: std::cell::RefCell<Cache> = Default::default());
    CACHE.with(|c| {
        c.borrow_mut()
            .entry(id.to_string())
            .or_insert_with(|| {
                let icon = &installed_apps().iter().find(|a| a.id == id)?.icon;
                // a path as it is, or a name looked up in our own theme
                let theme = crate::iconrender::theme_dir();
                let named = ["128x128", "256x256", "64x64"].iter().map(|s| theme.join(s).join("apps").join(format!("{icon}.png")));
                let path = std::iter::once(std::path::PathBuf::from(icon)).filter(|p| p.is_absolute()).chain(named).find(|p| p.is_file())?;
                let img = image::open(path).ok()?.into_rgba8();
                Some(std::sync::Arc::new(chebrium::picture::Pic::from_rgba(img.width(), img.height(), &img)))
            })
            .clone()
    })
}

/// How many installed programs the search offers at once.
const PICK_ROWS: usize = 6;

/// What the Programs page remembers between frames.
#[derive(Default)]
pub(super) struct ProgramsState {
    /// what is typed into "Add a program"
    query: String,
    /// the program whose settings are open, by its rule's name
    open: Option<String>,
    advanced: bool,
    /// a click changed what the page holds: it wants drawing again
    pub(super) redraw: bool,
}

/// What a frame of the page edits; the clicks that change the list are applied after it is drawn.
struct ProgramsEdit {
    popup: f32,
    slide: bool,
    open: Option<String>,
    advanced: bool,
    /// the open program's rule, and its opacity as a plain number
    rule: Option<crate::apprules::Rule>,
    opacity: f32,
    font: String,
    add: Option<String>,
    remove: Option<String>,
}

/// What is set for a program, in a few words.
fn summary(r: &crate::apprules::Rule) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(dark) = r.dark {
        out.push(if dark { "Dark" } else { "Light" }.into());
    }
    if let Some(o) = r.opacity {
        out.push(format!("{}% opaque", (o * 100.0).round()));
    }
    if let Some(frost) = r.frost {
        out.push(if frost { "Blurred background" } else { "No blur" }.into());
    }
    if let Some(gpu) = r.gpu {
        out.push(if gpu { "Performance" } else { "Battery saver" }.into());
    }
    if r.x11.is_some() || r.font.is_some() {
        out.push("Advanced".into());
    }
    if out.is_empty() {
        "Default settings".into()
    } else {
        out.join(" · ")
    }
}

/// The picture of the installed program a rule is about, or a plain window where there is none.
fn program_icon<'a, 'c: 'a>(key: &str, ctx: &mut SettingsCtx<'c>) -> Node<'a, ProgramsEdit> {
    let app = installed_apps().iter().find(|a| a.wm_class.to_lowercase() == key || a.id.to_lowercase() == key).or_else(|| installed_apps().iter().find(|a| a.id.to_lowercase().contains(key)));
    let cell = app.and_then(|a| {
        let cell = (ctx.app_icon)(&a.id);
        if cell.is_none() {
            ctx.want_icons.push(a.id.clone());
        }
        cell
    });
    let pic = if cell.is_none() { app.and_then(|a| app_picture(&a.id)) } else { None };
    layout::custom(28.0, 28.0, move |ui, r, _| match (cell, &pic) {
        (Some(cell), _) => ui.d.image(r, 0.0, cell),
        (None, Some(pic)) => ui.d.picture(r, pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0),
        (None, None) => ui.glyph(r[0] + 14.0, r[1] + 14.0, 18.0, "app-window", ui.ink, 0.6),
    })
}

/// Programs: a list of the programs that are treated their own way, each opening on a click, and how the popups and
/// lists of other programs look.
pub(super) fn page_programs(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, rules: &mut crate::apprules::Rules, st: &mut ProgramsState) {
    title(ui, x, y, "Programs");
    let before: Vec<crate::apprules::Rule> = rules.rules().to_vec();
    // the open one first: it is what gets edited
    let rule = before.iter().find(|r| st.open.as_deref() == Some(r.name.as_str())).cloned();
    let mut edit = ProgramsEdit { popup: ctx.theme.ui.popup_opacity, slide: ctx.theme.ui.slide, open: st.open.clone(), advanced: st.advanced, opacity: rule.as_ref().and_then(|r| r.opacity).unwrap_or(1.0), font: rule.as_ref().and_then(|r| r.font.clone()).unwrap_or_default(), rule, add: None, remove: None };

    let query = ui.edit_text("rule-new").map(str::to_string).unwrap_or_else(|| st.query.clone());
    let q = query.trim().to_lowercase();
    let mut body: Vec<Node<ProgramsEdit>> = Vec::new();
    let typed = &mut st.query;
    body.push(layout::custom(0.0, 36.0, move |ui, r, e: &mut ProgramsEdit| {
        if ui.search_field(r, "rule-new", typed, "Add a program…") && !typed.trim().is_empty() {
            e.add = Some(typed.clone());
        }
    }));

    // what fits the typed letters
    if !q.is_empty() {
        let finder = chebrium::find::Finder::new(&q).sound_from(2);
        let found: Vec<Node<ProgramsEdit>> = installed_apps()
            .iter()
            .filter(|a| a.name.to_lowercase().contains(&q) || a.id.to_lowercase().contains(&q) || finder.matches(&a.name))
            .take(PICK_ROWS)
            .map(|a| {
                let key = if a.wm_class.is_empty() { a.id.clone() } else { a.wm_class.clone() };
                let have = before.iter().any(|r| r.name == key.to_lowercase());
                let icon = program_icon(&a.id.to_lowercase(), ctx);
                layout::tap(layout::row(vec![icon, layout::name(a.name.clone()).fill(), layout::hint(if have { "Added" } else { "Add" })]), move |e: &mut ProgramsEdit| e.add = Some(key.clone())).pad(6.0)
            })
            .collect();
        if !found.is_empty() {
            body.push(layout::card(layout::column(found).gap(2.0)).pad(6.0));
        }
    }

    for r in &before {
        let key = r.name.clone();
        let open = edit.open.as_deref() == Some(key.as_str());
        let shown = if open { edit.rule.as_ref().unwrap_or(r) } else { r };
        let icon = program_icon(&key, ctx);
        let toggle_key = key.clone();
        let chevron = layout::custom(18.0, 18.0, move |ui, c, _| ui.glyph(c[0] + 9.0, c[1] + 9.0, 15.0, if open { "chevron-down" } else { "chevron-right" }, ui.ink, 0.6));
        let head = layout::tap(layout::row(vec![icon, layout::name(key.clone()), layout::hint(summary(shown)).fill(), chevron]), move |e: &mut ProgramsEdit| {
            e.open = if e.open.as_deref() == Some(toggle_key.as_str()) { None } else { Some(toggle_key.clone()) };
        })
        .pad(6.0);
        let mut lines = vec![head];
        if open {
            let pick = |options: &[(Option<bool>, &'static str)], at: fn(&mut crate::apprules::Rule) -> &mut Option<bool>| layout::pick(options, move |e: &mut ProgramsEdit| at(e.rule.as_mut().expect("the open rule")));
            lines.push(layout::form_row("Appearance", pick(&[(None, "Auto"), (Some(false), "Light"), (Some(true), "Dark")], |r| &mut r.dark)));
            lines.push(layout::form_row("Opacity", layout::slider(0.2..=1.0, |e: &mut ProgramsEdit| &mut e.opacity)));
            lines.push(layout::form_row("Blur the background", pick(&[(None, "Auto"), (Some(true), "On"), (Some(false), "Off")], |r| &mut r.frost)));
            let advanced = edit.advanced;
            let arrow = layout::custom(18.0, 18.0, move |ui, c, _| ui.glyph(c[0] + 9.0, c[1] + 9.0, 14.0, if advanced { "chevron-down" } else { "chevron-right" }, ui.ink, 0.6));
            lines.push(layout::tap(layout::row(vec![arrow, layout::label("Advanced").fill()]), |e: &mut ProgramsEdit| e.advanced = !e.advanced).pad(6.0));
            if advanced {
                lines.push(layout::form_row("Graphics", pick(&[(None, "Auto"), (Some(true), "Performance"), (Some(false), "Battery saver")], |r| &mut r.gpu)));
                lines.push(layout::form_row("Compatibility mode", pick(&[(None, "Auto"), (Some(true), "On (X11)"), (Some(false), "Off (Wayland)")], |r| &mut r.x11)));
                lines.push(layout::form_row("Font", layout::field(format!("rule-font-{key}"), None, "The system font", |e: &mut ProgramsEdit| &mut e.font)));
                lines.push(layout::note("Opacity and blur apply at once; appearance and font when the program is started from the shell."));
            }
            let gone = key.clone();
            lines.push(layout::row(vec![layout::spacer(), layout::danger_button("Remove", move |e: &mut ProgramsEdit| e.remove = Some(gone.clone()))]));
        }
        body.push(layout::card(layout::column(lines).gap(8.0)).pad(10.0));
    }
    if before.is_empty() {
        body.push(layout::note("Every program looks the way the system does. Search above to treat one its own way."));
    }

    body.push(layout::section("POPUPS AND LISTS OF OTHER PROGRAMS"));
    body.push(layout::card(layout::column(vec![
        layout::form_row("Popup density", layout::slider(0.0..=1.0, |e: &mut ProgramsEdit| &mut e.popup)),
        layout::form_row("Sliding highlight", layout::toggle(|e: &mut ProgramsEdit| &mut e.slide)),
        layout::note("Density 0 follows the windows. Qt programs, GTK ones and Kate take these in a Memrium session."),
    ])));

    let mut page = layout::column(body);
    page.show(ui, x, y + 70.0, cw, &mut edit);
    drop(page);

    (ctx.theme.ui.popup_opacity, ctx.theme.ui.slide) = (edit.popup, edit.slide);
    if let Some(mut r) = edit.rule {
        r.opacity = if edit.opacity >= 0.999 { None } else { Some((edit.opacity * 100.0).round() / 100.0) };
        r.font = Some(edit.font.trim().to_string()).filter(|f| !f.is_empty());
        if let Some(to) = rules.rules_mut().iter_mut().find(|o| o.name == r.name) {
            *to = r;
        }
    }
    st.redraw |= edit.open != st.open || edit.advanced != st.advanced || edit.add.is_some() || edit.remove.is_some();
    (st.open, st.advanced) = (edit.open, edit.advanced);
    if let Some(key) = edit.add {
        rules.add(&key);
        st.open = Some(key.trim().to_lowercase());
        st.query.clear();
    }
    if let Some(key) = edit.remove {
        if let Some(i) = rules.rules().iter().position(|r| r.name == key) {
            rules.remove(i);
        }
        st.open = None;
    }
    // saved when something changed; a program that is already running keeps what it was started with
    if rules.rules() != before.as_slice() {
        rules.save();
    }
}

/// Privacy: the camera, which gestures the desktop reacts to, and the dot that shows when the camera is in use.
pub(super) fn page_privacy(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, actions: &mut Vec<SettingsAction>) {
    struct S<'s> {
        p: &'s mut crate::privacy::PrivacyPrefs,
        acts: &'s mut Vec<SettingsAction>,
    }
    let camera = if !ctx.cfg.privacy.gestures {
        "Camera: off".to_string()
    } else if ctx.camera_status.is_empty() {
        "Camera: starting…".to_string()
    } else {
        format!("Camera: {}", ctx.camera_status)
    };
    let search = if !ctx.cfg.privacy.semantic_search {
        "Off".to_string()
    } else if ctx.search_status.is_empty() {
        "Starting…".to_string()
    } else {
        ctx.search_status.to_string()
    };
    let index_left = !ctx.cfg.privacy.semantic_search && crate::semsearch::index_path().exists();
    let mut st = S { p: &mut ctx.cfg.privacy, acts: actions };
    let tries = [("Try thumbs up", "like"), ("Try thumbs down", "dislike"), ("Try confetti", "peace")];
    let mut buttons: Vec<Node<S>> = tries.into_iter().map(|(label, word)| layout::button(label, move |s: &mut S| s.acts.push(SettingsAction::TestGesture(word)))).collect();
    buttons.push(layout::spacer());
    let mut meaning = vec![
        layout::switch_row("Find pictures and files by what is in them", |s: &mut S| &mut s.p.semantic_search),
        layout::separator(),
        layout::note("Super+S then finds \"cat on a sofa\" in photos, and words in screenshots and documents. Pictures, Documents, Desktop and Downloads are indexed here, plugged in and idle only."),
        layout::note("Nothing leaves this computer. The models are downloaded once (about 225 MB)."),
        layout::hint(search),
    ];
    if index_left {
        meaning.push(lone(layout::danger_button("Delete the index", |s: &mut S| s.acts.push(SettingsAction::ForgetSearchIndex))));
    }
    let groups = vec![
        layout::group(
            "CAMERA",
            vec![
                layout::switch_row("Hand gestures", |s: &mut S| &mut s.p.gestures),
                layout::separator(),
                layout::note("The camera is used only while this is on. Pictures stay on this computer and are not saved. Turning it off closes the camera at once."),
                layout::hint(camera),
            ],
        ),
        layout::group(
            "REACTIONS",
            vec![
                layout::switch_row("Thumbs up", |s: &mut S| &mut s.p.like),
                layout::separator(),
                layout::switch_row("Thumbs down", |s: &mut S| &mut s.p.dislike),
                layout::separator(),
                layout::switch_row("Peace sign (confetti)", |s: &mut S| &mut s.p.peace),
                layout::row(buttons),
            ],
        ),
        layout::group("INDICATOR", vec![layout::switch_row("Show a dot while the camera is in use", |s: &mut S| &mut s.p.indicator), layout::separator(), layout::note("A small camera mark at the top of the screen, so it is never on without you seeing it.")]),
        layout::group("SEARCH BY MEANING", meaning),
    ];
    show(ui, x, y, cw, "Privacy", groups, &mut st);
}
