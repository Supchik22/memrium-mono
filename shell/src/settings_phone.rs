//! System Settings > Phone: what is done with each program's notifications of a paired phone, and its pair here.

use super::*;
use crate::phonerules::{Page as PhonePage, Show};

const ROW: f32 = 112.0;
/// Programs offered at once while a pair is being chosen.
const OFFERED: usize = 8;

pub(super) fn page_phone(ui: &mut Ui, x: f32, y: f32, cw: f32, st: &mut PhonePage) {
    ui.text(x, y + 52.0, "Phone", 22.0, true, ui.ink, 0.97, Align::Left);
    let mut changed = false;
    let top = y + 70.0;
    ui.section(x + 4.0, top + 12.0, "LAUNCHERS");
    ui.card([x, top + 22.0, cw, 60.0], 12.0);
    let mut f = Form::new(x + 16.0, top + 52.0, cw - 32.0, 46.0);
    let before = st.choices.hide_duplicates;
    f.toggle(ui, "Hide phone programs that have a pair on this computer", &mut st.choices.hide_duplicates);
    changed |= st.choices.hide_duplicates != before;

    let mut at = top + 82.0 + 26.0;
    ui.section(x + 4.0, at + 12.0, "NOTIFICATIONS");
    at += 22.0;
    if st.seen.is_empty() {
        ui.card([x, at, cw, 60.0], 12.0);
        ui.text(x + 16.0, at + 35.0, "A program appears here after the phone's first notification from it.", 12.5, false, ui.ink, 0.6, Align::Left);
        if changed {
            st.save();
        }
        return;
    }
    let seen = st.seen.clone();
    for (package, app) in &seen {
        let picking = st.picking.as_deref() == Some(package.as_str());
        let offered: Vec<(String, String)> = if picking {
            let q = st.query.to_lowercase();
            let finder = chebrium::find::Finder::new(&st.query).sound_from(2);
            st.programs.iter().filter(|(i, n)| q.is_empty() || n.to_lowercase().contains(&q) || i.to_lowercase().contains(&q) || finder.matches(n)).take(OFFERED).cloned().collect()
        } else {
            Vec::new()
        };
        let extra = if picking { 44.0 + (offered.len() + 2) as f32 * 30.0 + 8.0 } else { 0.0 };
        ui.card([x, at, cw, ROW + extra], 12.0);
        let rule = st.choices.of(package);
        let mut new = rule.clone();
        ui.text_raw(x + 16.0, at + 27.0, &app.label, 14.0, true, ui.ink, 0.95, Align::Left);
        let pair = match (&rule.twin, &app.auto) {
            (Some(t), _) if t.is_empty() => "No pair".to_string(),
            (Some(t), _) => format!("Pair: {}", st.name_of(t)),
            (None, Some(a)) => format!("Pair: {} (found)", st.name_of(a)),
            (None, None) => "Pair: automatic".to_string(),
        };
        let w = (ui.measure_raw(&pair, 12.5, false) + 28.0).clamp(110.0, cw * 0.55);
        if ui.button([x + cw - 16.0 - w, at + 10.0, w, 26.0], &pair, false) {
            st.picking = if picking { None } else { Some(package.clone()) };
            st.query.clear();
        }
        let mut f = Form::new(x + 16.0, at + 60.0, cw - 32.0, 34.0);
        f.pick(ui, "Messages", &mut new.show, &[(Show::Always, "Always"), (Show::Unpaired, "Unless pair is open"), (Show::Never, "Never")]);
        f.toggle(ui, "Calls", &mut new.calls);
        if picking {
            let mut py = at + ROW + 4.0;
            ui.text_field([x + 16.0, py, cw - 32.0, 28.0], "phone-pair", &mut st.query);
            py += 40.0;
            let fixed = [(None, "Find automatically".to_string()), (Some(String::new()), "No pair".to_string())];
            let choices = fixed.into_iter().chain(offered.into_iter().map(|(id, n)| (Some(id), n)));
            for (twin, name) in choices {
                if ui.button([x + 16.0, py, cw - 32.0, 26.0], &name, rule.twin == twin) {
                    new.twin = twin;
                    st.picking = None;
                }
                py += 30.0;
            }
        }
        if new != rule {
            st.choices.set(package, new);
            changed = true;
        }
        at += ROW + extra + 10.0;
    }
    if changed {
        st.save();
    }
}
