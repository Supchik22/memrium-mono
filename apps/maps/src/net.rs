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
        429 | 503 | 504 => Err(NetError { msg: format!("server busy (HTTP {code})"), busy: true }),
        _ => Err(NetError { msg: format!("HTTP {code}"), busy: false }),
    }
}

/// GET several URLs with one `curl`: in parallel over one reused connection (HTTP/2 when the server has it), so a
/// slow network pays for the connection and the TLS handshake once instead of once per file. The answers come in the
/// order of `urls`.
pub fn fetch_many(urls: &[String], timeout: Duration) -> Vec<Result<Vec<u8>, NetError>> {
    if urls.is_empty() {
        return Vec::new();
    }
    static BATCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = BATCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("memrium-maps-{}-{n}", std::process::id()));
    let fail = |msg: String| urls.iter().map(|_| Err(NetError { msg: msg.clone(), busy: false })).collect::<Vec<_>>();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return fail(format!("temp folder: {e}"));
    }
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-L", "--compressed", "--parallel", "--parallel-max", "6", "--max-time"]).arg(timeout.as_secs().max(1).to_string());
    cmd.args(["-A", USER_AGENT, "-w", "%{urlnum} %{http_code}\n"]);
    for (i, u) in urls.iter().enumerate() {
        cmd.arg("-o").arg(dir.join(i.to_string())).arg(u);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let out = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return fail(format!("curl: {e}"));
        }
    };
    let mut codes = vec![0u32; urls.len()];
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut it = line.split_whitespace();
        if let (Some(i), Some(c)) = (it.next().and_then(|v| v.parse::<usize>().ok()), it.next().and_then(|v| v.parse::<u32>().ok())) {
            if i < codes.len() {
                codes[i] = c;
            }
        }
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let result = codes
        .iter()
        .enumerate()
        .map(|(i, &code)| match code {
            200..=299 => std::fs::read(dir.join(i.to_string())).map_err(|e| NetError { msg: e.to_string(), busy: false }),
            429 | 503 | 504 => Err(NetError { msg: format!("server busy (HTTP {code})"), busy: true }),
            0 => Err(NetError { msg: if err.is_empty() { "network error".into() } else { err.clone() }, busy: false }),
            _ => Err(NetError { msg: format!("HTTP {code}"), busy: false }),
        })
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    result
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
    #[test]
    fn query_text_is_percent_encoded() {
        assert_eq!(super::url_encode("Хрещатик 1, Kyiv&x"), "%D0%A5%D1%80%D0%B5%D1%89%D0%B0%D1%82%D0%B8%D0%BA%201%2C%20Kyiv%26x");
    }
}
