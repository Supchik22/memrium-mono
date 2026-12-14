//! Tabs that belong to the desktop they were opened on: switch the desktop, and the browser shows that one's tabs.
//! Those of the other desktops wait in `Tabs::away`, their pages alive.

use crate::tabs::Tab;
use crate::{newtab, Web};

impl Web {
    /// The desktop shown is now `desk`.
    pub(crate) fn go_desk(&mut self, desk: u8) {
        if !self.prefs.tabs_per_desktop || desk == self.desk {
            self.desk = desk;
            return;
        }
        if let Some(front) = self.tabs.peek().map(|t| t.id) {
            self.front_of.insert(self.desk, front);
        }
        self.leave_page();
        for mut t in std::mem::take(&mut self.tabs.list) {
            t.desk = self.desk;
            self.tabs.away.push(t);
        }
        self.desk = desk;
        let (here, away): (Vec<Tab>, Vec<Tab>) = std::mem::take(&mut self.tabs.away).into_iter().partition(|t| t.desk == desk);
        (self.tabs.list, self.tabs.away) = (here, away);
        let front = self.front_of.get(&desk).copied();
        self.tabs.at = self.tabs.list.iter().position(|t| Some(t.id) == front).unwrap_or(0);
        self.tabs.settle();
        if self.tabs.list.is_empty() {
            self.new_tab(newtab::ADDRESS);
        } else {
            self.shown_changed();
        }
    }

    /// Tab `id` goes to the desktop `desk`.
    pub(crate) fn move_to_desk(&mut self, id: u32, desk: u8) {
        if !self.prefs.tabs_per_desktop {
            return;
        }
        if let Some(i) = self.tabs.list.iter().position(|t| t.id == id) {
            if desk == self.desk {
                return;
            }
            let mut t = self.tabs.list.remove(i);
            t.desk = desk;
            self.tabs.away.push(t);
            self.tabs.at = self.tabs.at.min(self.tabs.list.len().saturating_sub(1));
            self.tabs.settle();
            if self.tabs.list.is_empty() {
                self.new_tab(newtab::ADDRESS);
            } else {
                self.shown_changed();
            }
        } else if let Some(i) = self.tabs.away.iter().position(|t| t.id == id) {
            if desk == self.desk {
                let mut t = self.tabs.away.remove(i);
                t.desk = desk;
                self.tabs.list.push(t);
                self.tabs.settle();
            } else {
                self.tabs.away[i].desk = desk;
            }
        }
    }

    /// The setting was turned off: all tabs are one row again.
    pub(crate) fn gather_desks(&mut self) {
        if !self.prefs.tabs_per_desktop && !self.tabs.away.is_empty() {
            let away = std::mem::take(&mut self.tabs.away);
            self.tabs.list.extend(away);
            self.tabs.settle();
        }
    }
}
