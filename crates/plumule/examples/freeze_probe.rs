//! `cargo run -p plumule --example freeze_probe -- URL`: what a frozen engine still holds in memory (resident, in MB).
use chebrium::sleep::{descendants, Frozen};
use plumule::engine::Engine;
use plumule::snapshot::take_in;
use std::time::Duration;

fn rss(pids: &[i32]) -> f64 {
    pids.iter().filter_map(|p| std::fs::read_to_string(format!("/proc/{p}/statm")).ok()).filter_map(|s| s.split_whitespace().nth(1)?.parse::<f64>().ok()).sum::<f64>() * 4096.0 / 1e6
}

fn main() {
    let url = std::env::args().nth(1).unwrap_or_else(|| "https://example.com".into());
    let mut engine = Engine::start_in(chebrium::app::Waker::detached(), plumule::engine::Profile::temporary()).expect("engine");
    take_in(&mut engine, 1, &url, 800, 600, 1.0, Duration::from_secs(40)).expect("picture");
    let mut all = descendants(engine.pid());
    all.push(engine.pid());
    println!("running: {:.0} MB in {} processes", rss(&all), all.len());
    let frozen = Frozen::new(engine.pid());
    let asked = frozen.reclaim();
    std::thread::sleep(Duration::from_millis(500));
    println!("frozen:  {:.0} MB ({} MB given up)", rss(&all), asked / 1_000_000);
    frozen.thaw();
}
