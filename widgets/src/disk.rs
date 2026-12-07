//! The Disk widget: how full the disk under `/` is. A desktop widget that is a program of its own, written on the toolkit alone.
//!
//! The shell starts it (the manifest `manifests/disk.toml`), recognises its window by the app id `memrium.widget.disk`, and
//! puts it on the desktop: under the windows, with the shell's glass card behind it and no frame. So the program paints only
//! what lies on the card, with a see-through background, and takes its colours from `ui.ink` / `ui.accent` as every program does.
//!
//! `MEMRIUM_WIDGET_DISK_PATH=/home` shows another disk.

use chebrium::app::{self, App, Config, Decorations, Host, Waker};
use chebrium::draw::Align;
use chebrium::theme::Appearance;
use chebrium::ui::Ui;
use std::time::{Duration, Instant};

/// How often the numbers are read again.
const EVERY: Duration = Duration::from_secs(30);
const SIZE: (u32, u32) = (270, 84);

/// (bytes in use, bytes in all) of the file system at `path`.
fn usage(path: &str) -> Option<(u64, u64)> {
    let c = std::ffi::CString::new(path).ok()?;
    // SAFETY: `c` is a valid C string and `st` is plain data the call fills in
    let st = unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut st) != 0 {
            return None;
        }
        st
    };
    let unit = st.f_frsize as u64;
    let total = st.f_blocks as u64 * unit;
    let free = st.f_bfree as u64 * unit;
    (total > 0).then(|| (total.saturating_sub(free), total))
}

/// "238 GB", "1.4 TB" (decimal units, as the file manager shows them).
fn size_text(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1000.0 {
        format!("{:.1} TB", gb / 1000.0)
    } else if gb >= 100.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}

struct Disk {
    path: String,
    used: u64,
    total: u64,
    read_at: Instant,
    /// the fill that is shown: it glides to the real one
    shown: f32,
}

impl Disk {
    fn new() -> Disk {
        let path = std::env::var("MEMRIUM_WIDGET_DISK_PATH").unwrap_or_else(|_| "/".into());
        let (used, total) = usage(&path).unwrap_or((0, 0));
        Disk { path, used, total, read_at: Instant::now(), shown: 0.0 }
    }

    fn fraction(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.used as f64 / self.total as f64) as f32
        }
    }
}

impl App for Disk {
    fn start(&mut self, waker: Waker) {
        // the program sleeps between readings; this wakes it for the next one
        std::thread::spawn(move || loop {
            std::thread::sleep(EVERY);
            waker.wake();
        });
    }

    fn tick(&mut self, host: &mut Host) {
        if self.read_at.elapsed() >= EVERY {
            self.read_at = Instant::now();
            if let Some((used, total)) = usage(&self.path) {
                self.used = used;
                self.total = total;
            }
            host.redraw = true;
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let (w, _) = (size[0], size[1]);
        let (ink, accent) = (ui.ink, ui.accent);
        let frac = self.fraction();
        // the bar fills in when the widget appears and follows a change
        self.shown = ui.ease(0xD15C, frac, 6.0);
        if (self.shown - frac).abs() > 0.002 {
            host.redraw = true;
        }
        let name = if self.path == "/" { "System disk".to_string() } else { self.path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("Disk").to_string() };
        ui.text_raw(20.0, 34.0, &name, 13.0, false, ink, 0.9, Align::Left);
        ui.text_raw(w - 20.0, 34.0, &format!("{}%", (frac * 100.0).round() as i32), 13.0, true, ink, 0.9, Align::Right);
        let bw = w - 40.0;
        ui.fill([20.0, 45.0, bw, 6.0], 3.0, ink, 0.15);
        ui.fill([20.0, 45.0, (bw * self.shown.clamp(0.0, 1.0)).max(6.0), 6.0], 3.0, accent, 1.0);
        let line = if self.total == 0 { "no reading".to_string() } else { format!("{} free of {}", size_text(self.total - self.used), size_text(self.total)) };
        ui.text_raw(20.0, 70.0, &line, 11.5, false, ink, 0.62, Align::Left);
    }

    /// Nothing behind the text: the card is the shell's.
    fn background(&self, _look: &Appearance) -> ([f32; 3], f32) {
        ([0.0; 3], 0.0)
    }
}

fn main() {
    app::run(
        Config::new("Disk", "memrium.widget.disk")
            .size(SIZE.0, SIZE.1)
            // one size, no resizing, no header: the shell puts it on the desktop and moves it
            .resizable(false)
            .decorations(Decorations::None),
        Disk::new(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_disk_can_be_read() {
        let (used, total) = usage("/").expect("statvfs of /");
        assert!(total > 0 && used <= total);
        assert!(usage("/no/such/place").is_none());
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(size_text(5_500_000_000), "5.5 GB");
        assert_eq!(size_text(238_000_000_000), "238 GB");
        assert_eq!(size_text(1_400_000_000_000), "1.4 TB");
    }
}
