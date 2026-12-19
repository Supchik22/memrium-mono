//! A snapshot: the picture of a page, taken once. The engine is started, the page is loaded, and when it has stopped
//! drawing for a moment the picture is taken and the engine goes away. For widgets that show a piece of the web and
//! need not keep it alive.

use crate::engine::{Engine, Profile, Said};
use chebrium::app::Waker;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

/// The page as it looked: premultiplied BGRA, `w` × `h` pixels.
#[derive(Debug)]
pub struct Snapshot {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

/// The page the one snapshot is of is this one for the engine.
const PAGE: u32 = 1;

/// How long the page may be quiet before its picture is thought final.
const QUIET: Duration = Duration::from_millis(1200);

/// Loads `url` in a view of `w` × `h` pixels (`scale` times larger on the screen) and takes its picture. `patience` is
/// for the whole of it: a page that has not loaded by then is shown as far as it came. The engine is started for this
/// one picture and goes away; a program that takes pictures again and again keeps a [`crate::session::Session`].
pub fn take(url: &str, w: u32, h: u32, scale: f64, patience: Duration) -> Result<Snapshot, String> {
    // (a page of a widget meets nothing of the browser, and leaves nothing)
    let mut engine = Engine::start_in(Waker::detached(), Profile::temporary())?;
    take_in(&mut engine, PAGE, url, w, h, scale, patience)
}

/// The same in an engine that is running: page number `page` is opened for it (and left shut again), so the next
/// picture needs a number that was not used before in this engine.
pub fn take_in(engine: &mut Engine, page: u32, url: &str, w: u32, h: u32, scale: f64, patience: Duration) -> Result<Snapshot, String> {
    if w == 0 || h == 0 || !(scale > 0.0) {
        return Err("the view has no size".into());
    }
    let end = Instant::now() + patience;
    // (what an earlier page said and was not heard is of no use now)
    while engine.said.try_recv().is_ok() {}
    engine.tell(format_args!("size {w} {h} {scale}"));
    engine.tell(format_args!("open {page}"));
    engine.tell(format_args!("load {url}"));
    let result = wait_and_snap(engine, page, url, end, patience);
    engine.tell(format_args!("close {page}"));
    result
}

fn wait_and_snap(engine: &mut Engine, page: u32, url: &str, end: Instant, patience: Duration) -> Result<Snapshot, String> {
    let (mut loaded, mut drawn, mut quiet_since) = (false, false, Instant::now());
    // (the page is final when it has loaded, has drawn, and has been quiet for a while)
    while Instant::now() < end && !(loaded && drawn && quiet_since.elapsed() >= QUIET) {
        match engine.said.recv_timeout(Duration::from_millis(100)) {
            Ok(Said::Frame { tab, slot, w, h }) if tab == page => {
                // (taken, so that the engine goes on: the picture itself is asked for later)
                let _ = engine.take_frame(slot, w, h);
                drawn = true;
                quiet_since = Instant::now();
            }
            Ok(Said::Loading(tab, now)) if tab == page => loaded = loaded || !now,
            Ok(Said::Ended) | Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
        }
    }
    if !drawn {
        return Err(format!("{url} did not draw in {patience:?}"));
    }
    engine.tell(format_args!("snap"));
    let answered = Instant::now() + Duration::from_secs(5);
    loop {
        match engine.said.recv_timeout(Duration::from_millis(100)) {
            Ok(Said::Snapped(w, h)) => {
                let bgra = engine.snapshot().filter(|d| w > 0 && h > 0 && d.len() == w as usize * h as usize * 4);
                return bgra.map(|bgra| Snapshot { w, h, bgra }).ok_or_else(|| "the picture could not be taken".into());
            }
            Ok(Said::Ended) | Err(RecvTimeoutError::Disconnected) => return Err("the engine stopped".into()),
            Ok(_) | Err(RecvTimeoutError::Timeout) if Instant::now() < answered => {}
            _ => return Err("the engine did not answer".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the engine to be built (`web/nix/engine.nix`), so it is asked for: `cargo test -p plumule -- --ignored`.
    #[test]
    #[ignore]
    fn a_local_page_is_taken_as_it_is_drawn() {
        let dir = std::env::temp_dir().join(format!("plumule-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("page.html");
        std::fs::write(&file, "<body style='margin:0;background:#fff'><div style='width:200px;height:100px;background:#ff0000'></div></body>").unwrap();
        let shot = take(&format!("file://{}", file.display()), 400, 300, 1.0, Duration::from_secs(30)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((shot.w, shot.h), (400, 300));
        let at = |x: usize, y: usize| &shot.bgra[(y * shot.w as usize + x) * 4..][..4];
        // BGRA: red inside the square, white outside it
        assert_eq!(at(50, 50), [0, 0, 255, 255]);
        assert_eq!(at(300, 200), [255, 255, 255, 255]);
    }
}
