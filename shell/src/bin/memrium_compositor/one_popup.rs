//! One popup at a time, as on other desktops: what opens (by a click, a key, a gesture or a corner) closes what was
//! open, and Escape closes what is open. The volume and brightness shown for a hardware key is not a popup.

use crate::state::State;
use smithay::input::keyboard::Keysym;

/// What is open, in the order Escape closes it.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Open {
    pub menu: bool,
    pub launcher: bool,
    pub card: bool,
    pub widgets: bool,
    pub flyout: bool,
    pub cc: bool,
}

/// What must close, given what was open a moment ago and what is open now. `under_pointer` is what the pointer is in:
/// a context menu opened inside a popup belongs to it.
pub fn closes(before: Open, now: Open, under_pointer: Open) -> Open {
    let new = |was: bool, is: bool| is && !was;
    // (the launcher's own context menu stands over it, and a menu never closes the launcher)
    if new(before.menu, now.menu) {
        return Open { card: now.card && !under_pointer.card, widgets: now.widgets && !under_pointer.widgets, flyout: now.flyout && !under_pointer.flyout, cc: now.cc && !under_pointer.cc, ..Open::default() };
    }
    let others = Open { menu: now.menu, ..now };
    if new(before.launcher, now.launcher) {
        Open { launcher: false, ..others }
    } else if new(before.card, now.card) {
        Open { card: false, ..others }
    } else if new(before.widgets, now.widgets) {
        Open { widgets: false, ..others }
    } else if new(before.flyout, now.flyout) {
        Open { flyout: false, ..others }
    } else if new(before.cc, now.cc) {
        Open { cc: false, ..others }
    } else {
        Open::default()
    }
}

impl State {
    fn popups_open(&self) -> Open {
        Open {
            menu: self.menu.open,
            launcher: self.launcher.open,
            card: self.card.as_ref().is_some_and(|p| !p.closing),
            widgets: self.widgets_open(),
            flyout: self.flyout.as_ref().is_some_and(|f| f.is_popup()),
            cc: self.scene.cc_open(),
        }
    }

    fn close_popups(&mut self, what: Open) {
        if what.menu {
            self.menu.close();
        }
        // (a pinned start menu stays, as in Plasma)
        if what.launcher && !self.launcher.is_pinned() {
            self.launcher.close();
        }
        if what.card {
            self.close_card();
        }
        if what.widgets && self.widgets_open() {
            self.toggle_widgets();
        }
        if what.flyout {
            self.close_flyout();
        }
        if what.cc {
            self.scene.set_cc_open(false);
        }
        if what != Open::default() {
            self.invalidate();
        }
    }

    /// Once a frame: whatever opened since the last one closes the rest.
    pub(crate) fn one_popup(&mut self) {
        let now = self.popups_open();
        let under = Open {
            card: self.card_hit(self.mouse),
            widgets: self.widgets_hit(self.mouse),
            flyout: self.flyout_hit(self.mouse),
            cc: self.scene.cc_open() && self.scene.shell_hit(),
            ..Open::default()
        };
        self.close_popups(closes(self.popups_seen, now, under));
        self.popups_seen = self.popups_open();
    }

    /// Escape for the popups the keyboard does not otherwise reach (the menu and the launcher take it themselves).
    pub(crate) fn escape_popup(&mut self, sym: Keysym) -> bool {
        let open = self.popups_open();
        if sym != Keysym::Escape || !(open.card || open.widgets || open.flyout) {
            return false;
        }
        self.close_popups(Open { card: open.card, widgets: !open.card && open.widgets, flyout: !open.card && !open.widgets, ..Open::default() });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{closes, Open};

    fn none() -> Open {
        Open::default()
    }

    #[test]
    fn the_newest_popup_is_the_only_one() {
        let card = Open { card: true, ..none() };
        let both = Open { card: true, launcher: true, ..none() };
        assert_eq!(closes(card, both, none()), card);
        assert_eq!(closes(Open { launcher: true, ..none() }, both, none()), Open { launcher: true, ..none() });
        assert_eq!(closes(both, both, none()), none());
    }

    #[test]
    fn a_menu_inside_a_popup_leaves_it_and_the_launcher() {
        let now = Open { menu: true, widgets: true, launcher: true, ..none() };
        let before = Open { menu: false, ..now };
        assert_eq!(closes(before, now, Open { widgets: true, ..none() }), none());
        assert_eq!(closes(before, now, none()), Open { widgets: true, ..none() });
    }
}
