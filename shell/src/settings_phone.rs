//! System Settings > Phone: what is done with each program's notifications of a paired phone, and its pair here.

use super::*;
use crate::phonerules::{Page as PhonePage, Rule, Show};
use chebrium::layout::{self, Node};

/// Programs offered at once while a pair is being chosen.
const OFFERED: usize = 8;
/// The narrowest a program's tile gets, and its height.
const TILE: f32 = 150.0;
const TILE_H: f32 = 104.0;

/// What a frame of the page edits.
struct Edit {
    hide: bool,
    open: Option<String>,
    picking: bool,
    /// the open program's rule
    rule: Option<Rule>,
}

fn summary(r: &Rule) -> String {
    let messages = match r.show {
        Show::Always => "Always",
        Show::Unpaired => "Unless open",
        Show::Never => "Never",
    };
    if r.calls {
        messages.to_string()
    } else {
        format!("{messages} · no calls")
    }
}

/// A program as a tile: its picture (or first letter), its name and what is done with it.
fn tile<'a>(package: String, label: String, note: String, icon: Option<u32>, pic: Option<std::sync::Arc<chebrium::picture::Pic>>, chosen: bool) -> Node<'a, Edit> {
    layout::custom(TILE, TILE_H, move |ui, r, e: &mut Edit| {
        let (ink, accent) = (ui.ink, ui.accent);
        let hov = ui.hit(r);
        ui.card(r, 14.0);
        if chosen || hov {
            ui.fill(r, ui.corner(14.0), if chosen { accent } else { ink }, if chosen { 0.16 } else { 0.05 });
        }
        if hov {
            ui.want_cursor(chebrium::ui::Cursor::Pointer);
            if ui.click {
                e.open = if chosen { None } else { Some(package.clone()) };
                e.picking = false;
            }
        }
        let cx = r[0] + r[2] / 2.0;
        let at = [cx - 20.0, r[1] + 12.0, 40.0, 40.0];
        match (icon, &pic) {
            (Some(cell), _) => ui.d.image(at, 0.0, cell),
            (None, Some(pic)) => ui.d.picture(at, pic, [0.0, 0.0, pic.w as f32, pic.h as f32], 1.0),
            (None, None) => {
                ui.fill([cx - 20.0, r[1] + 12.0, 40.0, 40.0], ui.corner(12.0), accent, 0.18);
                let first: String = label.chars().take(1).flat_map(char::to_uppercase).collect();
                ui.text_raw(cx, r[1] + 39.0, &first, 19.0, true, accent, 1.0, Align::Center);
            }
        }
        let name = chebrium::widgets::fit(ui, &label, 13.0, true, r[2] - 16.0);
        ui.text_raw(cx, r[1] + 72.0, &name, 13.0, true, ink, 0.95, Align::Center);
        let note = chebrium::widgets::fit(ui, &note, 11.0, false, r[2] - 16.0);
        ui.text(cx, r[1] + 90.0, &note, 11.0, false, ink, 0.55, Align::Center);
    })
}

pub(super) fn page_phone(ui: &mut Ui, ctx: &mut SettingsCtx, x: f32, y: f32, cw: f32, st: &mut PhonePage) {
    ui.text(x, y + 52.0, "Phone", 22.0, true, ui.ink, 0.97, Align::Left);
    let seen = st.seen.clone();
    let rule = st.open.as_ref().map(|p| st.choices.of(p));
    let mut edit = Edit { hide: st.choices.hide_duplicates, open: st.open.clone(), picking: st.picking.is_some(), rule: rule.clone() };
    let was = (edit.hide, edit.open.clone(), edit.picking);

    let filter = ui.edit_text("phone-search").map(str::to_string).unwrap_or_else(|| st.filter.clone());
    let q = filter.trim().to_lowercase();
    let finder = chebrium::find::Finder::new(&q).sound_from(2);
    let pair_q = ui.edit_text("phone-pair").map(str::to_string).unwrap_or_else(|| st.query.clone()).to_lowercase();
    let pair_finder = chebrium::find::Finder::new(&pair_q).sound_from(2);
    // the name of the open program's pair, looked up before the page borrows parts of `st`
    let pair = st.open.as_ref().and_then(|p| {
        let (rule, app) = (st.choices.of(p), &seen.iter().find(|s| &s.0 == p)?.1);
        Some(match (&rule.twin, &app.auto) {
            (Some(t), _) if t.is_empty() => "No pair".to_string(),
            (Some(t), _) => st.name_of(t),
            (None, Some(a)) => format!("{} (found)", st.name_of(a)),
            (None, None) => "Automatic".to_string(),
        })
    });

    let mut body: Vec<Node<Edit>> = vec![layout::card(layout::form_row("Hide paired duplicates", layout::toggle(|e: &mut Edit| &mut e.hide))), layout::section("NOTIFICATIONS")];
    if seen.is_empty() {
        body.push(layout::card(layout::note("A program appears here after the phone's first notification from it.")));
    } else {
        let typed = &mut st.filter;
        body.push(layout::custom(0.0, 36.0, move |ui, r, _: &mut Edit| {
            ui.search_field(r, "phone-search", typed, "Search programs…");
        }));
    }

    let shown: Vec<_> = seen.iter().filter(|(p, a)| q.is_empty() || a.label.to_lowercase().contains(&q) || p.to_lowercase().contains(&q) || finder.matches(&a.label)).collect();
    let per_row = layout::columns(cw, TILE, 12.0);
    // (only the open program has the field; the loop can not know it runs once)
    let mut pair_typed = Some(&mut st.query);
    for chunk in shown.chunks(per_row) {
        let mut tiles = Vec::new();
        for (package, app) in chunk {
            let rule = st.choices.of(package);
            // the phone's own icon of the program; its pair's here when the phone has sent none
            let twin = rule.twin.clone().filter(|t| !t.is_empty()).or_else(|| app.auto.clone());
            let (mut icon, mut pic) = (None, None);
            for id in std::iter::once(format!("memrium_phone.{package}")).chain(twin) {
                icon = (ctx.app_icon)(&id);
                if icon.is_none() {
                    pic = more::app_picture(&id);
                    ctx.want_icons.push(id);
                }
                if icon.is_some() || pic.is_some() {
                    break;
                }
            }
            tiles.push(tile(package.clone(), app.label.clone(), summary(&rule), icon, pic, edit.open.as_deref() == Some(package.as_str())));
        }
        // (the last row keeps the width of the others)
        while tiles.len() < per_row {
            tiles.push(layout::custom(TILE, TILE_H, |_, _, _| {}));
        }
        body.push(layout::grid(TILE, tiles));

        // the settings of the open program, right under its row
        let Some((_, app)) = chunk.iter().find(|(p, _)| edit.open.as_deref() == Some(p.as_str())) else { continue };
        let Some(rule) = &rule else { continue };
        let Some(pair) = &pair else { continue };
        let mut lines: Vec<Node<Edit>> = vec![
            layout::name(app.label.clone()),
            layout::form_row("Messages", layout::pick(&[(Show::Always, "Always"), (Show::Unpaired, "Unless pair is open"), (Show::Never, "Never")], |e: &mut Edit| &mut e.rule.as_mut().expect("the open rule").show)),
            layout::form_row("Calls", layout::toggle(|e: &mut Edit| &mut e.rule.as_mut().expect("the open rule").calls)),
            layout::form_row("Pair on this computer", layout::row(vec![layout::spacer(), layout::button(pair, |e: &mut Edit| e.picking = !e.picking)])),
        ];
        if let Some(typed) = pair_typed.take().filter(|_| edit.picking) {
            lines.push(layout::custom(0.0, 32.0, move |ui, r, _: &mut Edit| {
                ui.search_field(r, "phone-pair", typed, "Search this computer's programs…");
            }));
            let offered = st.programs.iter().filter(|(i, n)| pair_q.is_empty() || n.to_lowercase().contains(&pair_q) || i.to_lowercase().contains(&pair_q) || pair_finder.matches(n)).take(OFFERED).map(|(i, n)| (Some(i.clone()), n.clone()));
            let fixed = [(None, "Find automatically".to_string()), (Some(String::new()), "No pair".to_string())];
            let choices = fixed
                .into_iter()
                .chain(offered)
                .map(|(twin, label)| {
                    layout::button(&label, move |e: &mut Edit| {
                        if let Some(r) = &mut e.rule {
                            r.twin = twin.clone();
                        }
                        e.picking = false;
                    })
                })
                .collect();
            lines.push(layout::grid(TILE + 40.0, choices).gap(6.0));
        }
        body.push(layout::card(layout::column(lines).gap(10.0)));
    }

    let mut page = layout::column(body);
    page.show(ui, x, y + 70.0, cw, &mut edit);
    drop(page);

    let mut changed = edit.hide != st.choices.hide_duplicates;
    st.choices.hide_duplicates = edit.hide;
    // (the rule belongs to the program that was open while the frame was drawn)
    if let (Some(package), Some(new), Some(old)) = (&was.1, edit.rule, rule) {
        if new != old {
            st.choices.set(package, new);
            changed = true;
        }
    }
    st.redraw |= changed || edit.open != was.1 || edit.picking != was.2;
    if edit.picking != was.2 || edit.open != was.1 {
        st.query.clear();
    }
    st.picking = edit.open.clone().filter(|_| edit.picking);
    st.open = edit.open;
    if changed {
        st.save();
    }
}
