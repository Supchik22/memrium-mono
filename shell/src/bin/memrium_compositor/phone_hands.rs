//! The mouse and keyboard on the phone: pushed past the edge of the screen the phone lies beside, the pointer leaves
//! the computer, and what the mouse and keyboard do goes to Memrium Link (see `link/daemon/src/hands.rs`, which makes
//! virtual devices of them on the phone) until it is pushed back or Ctrl+Alt+Esc is pressed.
//!
//! The switch is the phone's in the tray: while it is on, a socket in the runtime directory says so, and on which side.
//! Where the phone's own cursor is cannot be asked, so it is reckoned from the motion sent; coming back takes a push
//! past the reckoned edge. Nothing may ever hold the computer's input: any trouble with the socket gives it back.

use crate::state::State;
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Logical px of pushing against the edge that take the pointer over.
const OUT: f32 = 90.0;
/// Motion past the reckoned near edge of the phone that brings it back.
const BACK: f32 = 140.0;

const ESC: u32 = 1;
const CTRL: [u32; 2] = [29, 97];
const ALT: [u32; 2] = [56, 100];
const SHIFT: [u32; 2] = [42, 54];

struct Away {
    to: UnixStream,
    left: bool,
    width: f32,
    /// how far from the near edge of the phone the cursor is reckoned to be
    at: f32,
    back: f32,
    /// fractions of motion and of wheel notches not sent yet
    rest: [f32; 2],
    wheel: [f64; 2],
}

#[derive(Default)]
pub struct PhoneHands {
    away: Option<Away>,
    push: f32,
    tried: Option<Instant>,
    /// keys and buttons whose press went to the phone: their release is not the computer's either
    keys: HashSet<u32>,
    buttons: HashSet<u32>,
    /// Ctrl and Alt keys held, and buttons held on the computer
    held: HashSet<u32>,
    dragging: HashSet<u32>,
}

impl PhoneHands {
    pub fn away(&self) -> bool {
        self.away.is_some()
    }

    fn send(&mut self, line: std::fmt::Arguments<'_>) -> bool {
        let Some(a) = &mut self.away else { return false };
        let ok = writeln!(a.to, "{line}").is_ok();
        if !ok {
            self.away = None;
        }
        ok
    }
}

fn socket(left: bool) -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    let path = PathBuf::from(dir).join(if left { "memrium-phone-left.sock" } else { "memrium-phone-right.sock" });
    path.exists().then_some(path)
}

/// The service answers `ok <width of the phone's screen>`. It is waited for only briefly: this is the shell's loop.
fn connect(left: bool) -> Option<Away> {
    let to = UnixStream::connect(socket(left)?).ok()?;
    to.set_read_timeout(Some(Duration::from_millis(250))).ok()?;
    to.set_write_timeout(Some(Duration::from_millis(50))).ok()?;
    let mut hello = String::new();
    BufReader::new(&to).read_line(&mut hello).ok()?;
    let width: f32 = hello.trim().strip_prefix("ok ")?.parse().ok()?;
    Some(Away { to, left, width, at: 0.0, back: 0.0, rest: [0.0; 2], wheel: [0.0; 2] })
}

impl State {
    /// The mouse moved from `from` by `d` (logical px, as the pointer would) and by `raw` (the device's own counts).
    /// True: the motion was the phone's, the computer's pointer stays.
    pub fn phone_motion(&mut self, from: [f32; 2], d: [f32; 2], raw: [f32; 2]) -> bool {
        if self.phone.away() {
            self.activity();
            if self.lock.is_some() {
                self.phone_back();
                return false;
            }
            let h = &mut self.phone;
            let Some(a) = &mut h.away else { return false };
            let toward = if a.left { -raw[0] } else { raw[0] };
            let at = a.at + toward;
            a.back = if at < 0.0 { a.back - at } else if toward > 0.0 { 0.0 } else { a.back };
            a.at = at.clamp(0.0, a.width);
            let back = a.back > BACK && h.buttons.is_empty();
            a.rest = [a.rest[0] + raw[0], a.rest[1] + raw[1]];
            let (x, y) = (a.rest[0].trunc(), a.rest[1].trunc());
            a.rest = [a.rest[0] - x, a.rest[1] - y];
            let sent = (x == 0.0 && y == 0.0) || h.send(format_args!("m {} {}", x as i32, y as i32));
            if back || !sent {
                self.phone_back();
            }
            return true;
        }
        let want = [from[0] + d[0], from[1] + d[1]];
        let over = want[0] - self.clamp_to_monitors(want)[0];
        let h = &mut self.phone;
        if over == 0.0 || !h.dragging.is_empty() {
            if d[0] != 0.0 {
                h.push = 0.0;
            }
            return false;
        }
        h.push += over;
        if h.push.abs() < OUT || self.lock.is_some() || h.tried.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return false;
        }
        let left = h.push < 0.0;
        h.push = 0.0;
        if socket(left).is_none() {
            return false;
        }
        h.tried = Some(Instant::now());
        match connect(left) {
            Some(away) => {
                h.away = Some(away);
                self.notice("smartphone", "Mouse on the phone · Ctrl+Alt+Esc returns");
                self.typing_hid_cursor = true;
                true
            }
            None => false,
        }
    }

    pub fn phone_back(&mut self) {
        self.phone.away = None;
        self.phone.push = 0.0;
        self.phone.tried = Some(Instant::now() - Duration::from_millis(700));
        self.typing_hid_cursor = false;
        self.invalidate();
    }

    /// True: the key was the phone's.
    pub fn phone_key(&mut self, evdev: u32, pressed: bool) -> bool {
        let modifier = CTRL.contains(&evdev) || ALT.contains(&evdev);
        if modifier {
            if pressed {
                self.phone.held.insert(evdev);
            } else {
                self.phone.held.remove(&evdev);
            }
        }
        // the computer hears Ctrl, Alt and Shift as well, so that its own chords (another terminal, ending the
        // session) work from the phone too
        let shared = modifier || SHIFT.contains(&evdev);
        if !pressed {
            if !self.phone.keys.remove(&evdev) {
                return false;
            }
            self.phone.send(format_args!("k {evdev} 0"));
            return !shared;
        }
        if !self.phone.away() {
            return false;
        }
        if self.lock.is_some() {
            self.phone_back();
            return false;
        }
        let held = &self.phone.held;
        if !modifier && CTRL.iter().any(|k| held.contains(k)) && ALT.iter().any(|k| held.contains(k)) {
            self.phone_back();
            if evdev == ESC {
                // (its release is swallowed too)
                self.phone.keys.insert(evdev);
                return true;
            }
            return false;
        }
        if !self.phone.send(format_args!("k {evdev} 1")) {
            self.phone_back();
            return false;
        }
        self.phone.keys.insert(evdev);
        !shared
    }

    /// True: the button was the phone's.
    pub fn phone_button(&mut self, button: u32, pressed: bool) -> bool {
        if !pressed {
            if self.phone.buttons.remove(&button) {
                self.phone.send(format_args!("b {button} 0"));
                return true;
            }
            self.phone.dragging.remove(&button);
            return false;
        }
        if self.phone.away() && self.lock.is_none() && self.phone.send(format_args!("b {button} 1")) {
            self.phone.buttons.insert(button);
            return true;
        }
        if self.phone.away() {
            self.phone_back();
        }
        self.phone.dragging.insert(button);
        false
    }

    /// True: the scrolling was the phone's. A notch is 15 of the compositor's units.
    pub fn phone_axis(&mut self, dx: f64, dy: f64) -> bool {
        if self.lock.is_some() {
            return false;
        }
        let Some(a) = &mut self.phone.away else { return false };
        a.wheel = [a.wheel[0] + dx / 15.0, a.wheel[1] + dy / 15.0];
        let (x, y) = (a.wheel[0].trunc(), a.wheel[1].trunc());
        a.wheel = [a.wheel[0] - x, a.wheel[1] - y];
        if (x != 0.0 || y != 0.0) && !self.phone.send(format_args!("w {} {}", y as i32, x as i32)) {
            self.phone_back();
        }
        true
    }
}
