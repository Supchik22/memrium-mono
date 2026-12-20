//! Downloads through `curl` (no HTTP client in the build): always on a worker thread, always with the program's own
//! User-Agent, as the OpenStreetMap services ask. Also the on-disk cache paths and the age check.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

/// Identifies the program to the tile, Overpass and Nominatim servers (their usage policies want one; no e-mail in it).
pub const USER_AGENT: &str = "MemriumMaps/0.1 (+https://github.com/Supchik22)";

/// What went wrong with a request: `busy` = the server asked us to slow down (429/503/504), back off for a while.
#[derive(Debug, Clone)]
pub struct NetError {
    pub msg: String,
    pub busy: bool,
}

/// The public Overpass servers, in the order they are tried. They are volunteers' machines: one is often down, over its
/// limit, or answers 200 with an error page, so a request goes to the next when the answer is not a real one.
pub const OVERPASS: [&str; 4] = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.openstreetmap.fr/api/interpreter",
    "https://overpass.private.coffee/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
];

/// An Overpass query: tried on each server in turn (starting with the one that last worked) until `ok` accepts the
/// answer. The error is that of the last server tried; `busy` when any said so.
pub fn overpass(query: &str, timeout: Duration, ok: impl Fn(&[u8]) -> bool) -> Result<Vec<u8>, NetError> {
    static GOOD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let start = GOOD.load(std::sync::atomic::Ordering::Relaxed);
    let mut last = NetError { msg: "no Overpass server".into(), busy: false };
    let mut busy = false;
    for i in 0..OVERPASS.len() {
        let which = (start + i) % OVERPASS.len();
        match fetch(OVERPASS[which], Some(("data", query)), timeout) {
            Ok(body) if ok(&body) => {
                GOOD.store(which, std::sync::atomic::Ordering::Relaxed);
                return Ok(body);
            }
            Ok(_) => last = NetError { msg: "the server's answer was not data".into(), busy: false },
            Err(e) => {
                busy |= e.busy;
                last = e;
            }
        }
    }
    last.busy = busy;
    Err(last)
}

/// GET `url` (with `--data-urlencode` pairs turned into a POST when `form` is given). Returns the body.
pub fn fetch(url: &str, form: Option<(&str, &str)>, timeout: Duration) -> Result<Vec<u8>, NetError> {
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-L", "--compressed", "--max-time"]).arg(timeout.as_secs().max(1).to_string());
    cmd.args(["-A", USER_AGENT, "-w", "\n%{http_code}"]);
    if let Some((name, _)) = form {
        // the body comes on stdin, so long queries never show up in the process list
        cmd.arg("--data-urlencode").arg(format!("{name}@-"));
    }
    cmd.arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| NetError { msg: format!("curl: {e}"), busy: false })?;
    if let Some(mut stdin) = child.stdin.take() {
        if let Some((_, value)) = form {
            let _ = stdin.write_all(value.as_bytes());
        }
    }
    let out = child.wait_with_output().map_err(|e| NetError { msg: format!("curl: {e}"), busy: false })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(NetError { msg: if err.is_empty() { "network error".into() } else { err }, busy: false });
    }
    let mut body = out.stdout;
    // the status code is the last line `-w` added
    let cut = body.iter().rposition(|&b| b == b'\n').unwrap_or(0);
    let code: u32 = String::from_utf8_lossy(&body[cut..]).trim().parse().unwrap_or(0);
    body.truncate(cut);
    match code {
        200..=299 => Ok(body),
        429 | 502 | 503 | 504 => Err(NetError { msg: format!("server busy (HTTP {code})"), busy: true }),
        _ => Err(NetError { msg: format!("HTTP {code}"), busy: false }),
    }
}

/// GET several URLs with one `curl`, in parallel over one reused connection (HTTP/2 when the server has it), so a slow
/// network pays for the connection and the TLS handshake once instead of once per file. `each(i, answer)` is called for
/// the i-th URL **as soon as it is there**, not when the last one is: curl says so on its error stream (the output
/// stream is buffered until the end), and the file it wrote is whole by then. Whatever curl never reported (it died,
/// or timed out) is answered with its error when it ends.
pub fn fetch_stream(urls: &[String], timeout: Duration, parallel: usize, mut each: impl FnMut(usize, Result<Vec<u8>, NetError>)) {
    use std::io::{BufRead, BufReader, Read};
    if urls.is_empty() {
        return;
    }
    static BATCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = BATCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("memrium-maps-{}-{n}", std::process::id()));
    let mut answered = vec![false; urls.len()];
    if let Err(e) = std::fs::create_dir_all(&dir) {
        urls.iter().enumerate().for_each(|(i, _)| each(i, Err(NetError { msg: format!("temp folder: {e}"), busy: false })));
        return;
    }
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-L", "--compressed", "--parallel", "--parallel-max"]).arg(parallel.max(1).to_string()).arg("--max-time").arg(timeout.as_secs().max(1).to_string());
    // (`%{stderr}`: the line goes out at once; on the output stream it would wait for the end)
    cmd.args(["-A", USER_AGENT, "-w", "%{stderr}%{urlnum} %{http_code} %{size_download}\n"]);
    for (i, u) in urls.iter().enumerate() {
        cmd.arg("-o").arg(dir.join(i.to_string())).arg(u);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            urls.iter().enumerate().for_each(|(i, _)| each(i, Err(NetError { msg: format!("curl: {e}"), busy: false })));
            return;
        }
    };
    let mut errors = String::new();
    if let Some(err) = child.stderr.take() {
        for line in BufReader::new(err.take(1 << 20)).lines().map_while(Result::ok) {
            let mut it = line.split_whitespace();
            let parsed = match (it.next().and_then(|v| v.parse::<usize>().ok()), it.next().and_then(|v| v.parse::<u32>().ok()), it.next().and_then(|v| v.parse::<u64>().ok()), it.next()) {
                (Some(i), Some(code), Some(size), None) if i < urls.len() => Some((i, code, size)),
                _ => None,
            };
            let Some((i, code, size)) = parsed else {
                // (what curl says about a failure: kept for the ones it did not report)
                errors.push_str(line.trim());
                errors.push('\n');
                continue;
            };
            if std::mem::replace(&mut answered[i], true) {
                continue;
            }
            each(i, answer(&dir.join(i.to_string()), code, size));
        }
    }
    let _ = child.wait();
    let why = errors.trim().to_string();
    for (i, done) in answered.iter().enumerate() {
        if !done {
            each(i, Err(NetError { msg: if why.is_empty() { "network error".into() } else { why.clone() }, busy: false }));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// What one finished transfer is: the file it wrote when the code is good.
fn answer(file: &Path, code: u32, size: u64) -> Result<Vec<u8>, NetError> {
    match code {
        200..=299 => {
            let bytes = std::fs::read(file).map_err(|e| NetError { msg: e.to_string(), busy: false })?;
            if bytes.len() as u64 == size {
                Ok(bytes)
            } else {
                Err(NetError { msg: "the download ended short".into(), busy: false })
            }
        }
        429 | 502 | 503 | 504 => Err(NetError { msg: format!("server busy (HTTP {code})"), busy: true }),
        0 => Err(NetError { msg: "network error".into(), busy: false }),
        _ => Err(NetError { msg: format!("HTTP {code}"), busy: false }),
    }
}

/// The same, with all the answers together, in the order of `urls` (for what is used only when all of it is there).
pub fn fetch_many(urls: &[String], timeout: Duration) -> Vec<Result<Vec<u8>, NetError>> {
    let mut out: Vec<Option<Result<Vec<u8>, NetError>>> = urls.iter().map(|_| None).collect();
    fetch_stream(urls, timeout, 6, |i, r| out[i] = Some(r));
    out.into_iter().map(|r| r.unwrap_or_else(|| Err(NetError { msg: "network error".into(), busy: false }))).collect()
}

/// `$XDG_CACHE_HOME/memrium/maps` (or `~/.cache/...`).
pub fn cache_root() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".cache"));
    base.join("memrium").join("maps")
}

/// `$XDG_CONFIG_HOME/memrium` (or `~/.config/...`).
pub fn config_root() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".config"));
    base.join("memrium")
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

/// The file's age, None when it is not there.
pub fn age(path: &Path) -> Option<Duration> {
    let m = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(SystemTime::now().duration_since(m).unwrap_or_default())
}

/// Write a file whole or not at all (a temporary file renamed over it), making its folder.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("part{}", std::process::id()));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

/// Percent-encoding for a query parameter.
pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::time::Instant;

    /// A server on this computer: `/slow` answers after `delay`, `/missing` is a 404, the rest answer at once.
    fn serve(delay: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut line = String::new();
                    let _ = BufReader::new(&stream).read_line(&mut line);
                    let path = line.split_whitespace().nth(1).unwrap_or("/").to_string();
                    if path == "/slow" {
                        std::thread::sleep(delay);
                    }
                    let (code, body) = if path == "/missing" { ("404 Not Found", String::new()) } else { ("200 OK", format!("tile {path}")) };
                    let mut out = &stream;
                    let _ = write!(out, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                });
            }
        });
        at
    }

    #[test]
    fn a_tile_is_handed_over_when_it_comes_not_when_the_last_one_of_its_batch_does() {
        let at = serve(Duration::from_millis(900));
        // (the slow one last: for a server that speaks only HTTP/1.1 curl lets the first transfer go ahead of the others, and
        // the tile servers speak HTTP/2, where they all go at once on one connection)
        let urls: Vec<String> = ["/a", "/b", "/missing", "/c", "/slow"].iter().map(|p| format!("{at}{p}")).collect();
        let started = Instant::now();
        let mut got: Vec<(usize, Result<Vec<u8>, NetError>, Duration)> = Vec::new();
        fetch_stream(&urls, Duration::from_secs(10), 6, |i, r| got.push((i, r, started.elapsed())));
        assert_eq!(got.len(), 5, "every URL is answered once");
        let at_of = |i: usize| got.iter().find(|g| g.0 == i).unwrap();
        // the quick ones were not kept waiting for the slow one
        for i in [0, 1, 3] {
            assert_eq!(at_of(i).1.as_ref().unwrap(), format!("tile {}", ["/a", "/b", "", "/c", "/slow"][i]).as_bytes());
            assert!(at_of(i).2 < Duration::from_millis(600), "{i} came after {:?}", at_of(i).2);
        }
        assert!(at_of(4).2 >= Duration::from_millis(850) && at_of(4).1.is_ok());
        assert_eq!(at_of(2).1.as_ref().unwrap_err().msg, "HTTP 404");
        // (the order of the answers is the order they came in)
        assert_eq!(got.last().unwrap().0, 4);
        // fetch_many gives the same in the order of the URLs
        let all = fetch_many(&urls[0..2], Duration::from_secs(10));
        assert_eq!((all[0].as_ref().unwrap().as_slice(), all[1].as_ref().unwrap().as_slice()), (b"tile /a".as_slice(), b"tile /b".as_slice()));
    }

    #[test]
    fn a_server_that_is_not_there_answers_every_url_with_an_error() {
        // (a port that was open a moment ago and is not any more)
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let urls: Vec<String> = (0..3).map(|i| format!("http://127.0.0.1:{port}/{i}")).collect();
        let mut got = Vec::new();
        fetch_stream(&urls, Duration::from_secs(5), 6, |i, r| got.push((i, r.is_err())));
        got.sort_by_key(|g| g.0);
        assert_eq!(got, vec![(0, true), (1, true), (2, true)]);
    }

    #[test]
    fn query_text_is_percent_encoded() {
        assert_eq!(super::url_encode("Хрещатик 1, Kyiv&x"), "%D0%A5%D1%80%D0%B5%D1%89%D0%B0%D1%82%D0%B8%D0%BA%201%2C%20Kyiv%26x");
    }
}
