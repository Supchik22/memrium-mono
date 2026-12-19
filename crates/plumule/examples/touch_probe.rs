//! `cargo run -p plumule --example touch_probe -- URL…`: the big icon the engine finds for each page.
use plumule::engine::{Engine, Profile, Said};
use std::time::{Duration, Instant};

fn main() {
    let mut engine = Engine::start_in(chebrium::app::Waker::detached(), Profile::temporary()).expect("engine");
    engine.tell(format_args!("size 800 600 1"));
    for (i, url) in std::env::args().skip(1).enumerate() {
        let page = i as u32 + 1;
        engine.tell(format_args!("open {page}"));
        engine.tell(format_args!("load {url}"));
        let end = Instant::now() + Duration::from_secs(25);
        let mut found = None;
        let mut finished = false;
        while Instant::now() < end && found.is_none() {
            match engine.said.recv_timeout(Duration::from_millis(200)) {
                Ok(Said::TouchIcon(t, u)) if t == page => found = Some(u),
                Ok(Said::Frame { tab, slot, w, h }) => {
                    let _ = engine.take_frame(slot, w, h);
                    let _ = tab;
                }
                Ok(Said::Loading(t, false)) if t == page => finished = true,
                _ => {}
            }
        }
        println!("{url}\n   -> {} (finished: {finished})", found.as_deref().unwrap_or("nothing"));
        engine.tell(format_args!("close {page}"));
    }
}
