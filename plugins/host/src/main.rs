//! `memrium_plugins`: the host of extensions.
//!
//! memrium_plugins serve            answer programs over the socket (they start it themselves); leaves after idling
//! memrium_plugins install <dir>    take a package (plugin.toml and plugin.wasm) in
//! memrium_plugins list             what is installed

mod assistant;
mod host;
mod manifest;
mod net;
mod run;
mod store;
#[cfg(test)]
mod tests;

use host::Host;
use memrium_core::plugins::{socket, Answer, Ask};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const IDLE: u64 = 600;

fn share() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")).join("memrium")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

static LAST: AtomicU64 = AtomicU64::new(0);
/// questions still with the assistant
static BUSY: AtomicU64 = AtomicU64::new(0);

fn one(host: &mut Host, stream: UnixStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut line = String::new();
    BufReader::new((&stream).take(1 << 20)).read_line(&mut line)?;
    let answer = match serde_json::from_str::<Ask>(&line) {
        // the assistant takes minutes: it answers from a thread of its own, the others go on being served
        Ok(Ask::Assist { plugin, question, picture, page }) => match host.may_assist(&plugin) {
            Ok(commands) => {
                std::thread::spawn(move || {
                    BUSY.fetch_add(1, Ordering::Relaxed);
                    let said = assistant::answer(&question, &picture, page.as_deref(), commands);
                    BUSY.fetch_sub(1, Ordering::Relaxed);
                    LAST.store(now(), Ordering::Relaxed);
                    let mut out = &stream;
                    let _ = writeln!(out, "{}", serde_json::to_string(&Answer::Said(said)).unwrap_or_default());
                });
                return Ok(());
            }
            Err(e) => Answer::Said(Err(e)),
        },
        Ok(ask) => host.answer(ask),
        Err(e) => Answer::Failed(e.to_string()),
    };
    let mut out = &stream;
    writeln!(out, "{}", serde_json::to_string(&answer)?)
}

fn serve() -> Result<(), String> {
    let path = socket().ok_or("there is no runtime folder")?;
    if UnixStream::connect(&path).is_ok() {
        return Ok(());
    }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).map_err(|e| e.to_string())?;
    let mut host = Host::new(share().join("plugins"), share().join("plugin-data"))?;
    LAST.store(now(), Ordering::Relaxed);
    let at = path.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(30));
        if BUSY.load(Ordering::Relaxed) == 0 && now().saturating_sub(LAST.load(Ordering::Relaxed)) > IDLE {
            let _ = std::fs::remove_file(&at);
            std::process::exit(0);
        }
    });
    for stream in listener.incoming().flatten() {
        LAST.store(now(), Ordering::Relaxed);
        if let Err(e) = one(&mut host, stream) {
            eprintln!("memrium_plugins: {e}");
        }
    }
    Ok(())
}

fn install(dir: &Path) -> Result<String, String> {
    let read = |name: &str| std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let toml = read("plugin.toml")?;
    let m = manifest::parse(&String::from_utf8_lossy(&toml))?;
    let wasm = read("plugin.wasm")?;
    let to = share().join("plugins").join(&m.id);
    let put = |name: &str, bytes: &[u8]| std::fs::write(to.join(name), bytes).map_err(|e| e.to_string());
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    put("plugin.toml", &toml)?;
    put("plugin.wasm", &wasm)?;
    let asks: Vec<String> = m.permissions.iter().map(|p| format!("\n  {} — {}", p.name, p.why)).collect();
    Ok(format!("{} {} is installed{}{}", m.name, m.version, if asks.is_empty() { "" } else { "; it may:" }, asks.concat()))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["serve"] => serve().map(|()| String::new()),
        ["install", dir] => install(Path::new(dir)),
        ["list"] => Host::new(share().join("plugins"), share().join("plugin-data")).map(|h| h.installed().iter().map(|m| format!("{} {}", m.id, m.version)).collect::<Vec<_>>().join("\n")),
        _ => Err("memrium_plugins serve | install <dir> | list".into()),
    };
    match done {
        Ok(said) if said.is_empty() => {}
        Ok(said) => println!("{said}"),
        Err(e) => {
            eprintln!("memrium_plugins: {e}");
            std::process::exit(1);
        }
    }
}
