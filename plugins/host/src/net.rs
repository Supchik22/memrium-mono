//! The network an extension gets: https on port 443 to a host named in its `net:` permission, and nothing else. No
//! redirects, no cookies, no addresses of this computer or the home network, limited in size and in rate. `curl` does
//! the talking, pinned to the address that was checked.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Bytes of an answer, and of what is sent.
const ANSWER: usize = 1 << 20;
const SENT: usize = 64 << 10;
/// Seconds a request may take; less than a program waits for the host.
const PATIENCE: &str = "4";
/// Requests of one extension in a minute that go out.
const PER_MINUTE: usize = 20;
/// An address asked for again this soon gets the same answer: typing must not use up a service's limit.
const FRESH: Duration = Duration::from_secs(30);
const KEPT: usize = 32;

pub enum Refused {
    /// the address is not one the extension may reach
    Denied,
    OverLimit,
    TooLarge,
    Unavailable,
}

pub type Response = (u16, Vec<u8>);

#[derive(Default)]
struct Past {
    sent: HashMap<String, Vec<Instant>>,
    kept: Vec<(String, String, Instant, Response)>,
}

fn past() -> &'static Mutex<Past> {
    static PAST: OnceLock<Mutex<Past>> = OnceLock::new();
    PAST.get_or_init(Default::default)
}

/// The host of an https address on the usual port, with no name or password in it.
pub fn host_of(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let plain = !authority.is_empty() && authority.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    (plain && url.bytes().all(|b| b.is_ascii_graphic()) && !url.contains('\\')).then_some(authority)
}

/// Whether an address is out on the Internet: not this computer, the home network or anything of the kind.
fn outside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let [x, y, ..] = a.octets();
            !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_broadcast() || a.is_multicast() || a.is_documentation() || x == 0 || x >= 240 || (x == 100 && (64..128).contains(&y)) || (x == 198 && (y == 18 || y == 19)))
        }
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => outside(IpAddr::V4(v4)),
            // (only global unicast, 2000::/3)
            None => a.segments()[0] & 0xe000 == 0x2000,
        },
    }
}

/// `url` has already been checked against the extension's permissions.
pub fn fetch(plugin: &str, url: &str, post: Option<&[u8]>, content_type: Option<&str>) -> Result<Response, Refused> {
    let host = host_of(url).ok_or(Refused::Denied)?;
    if post.is_some_and(|p| p.len() > SENT) {
        return Err(Refused::TooLarge);
    }
    if content_type.is_some_and(|t| t.len() > 100 || !t.bytes().all(|b| b == b' ' || b.is_ascii_graphic())) {
        return Err(Refused::Denied);
    }
    {
        let mut past = past().lock().unwrap();
        past.kept.retain(|k| k.2.elapsed() < FRESH);
        if post.is_none() {
            if let Some(k) = past.kept.iter().find(|k| k.0 == plugin && k.1 == url) {
                return Ok(k.3.clone());
            }
        }
        let sent = past.sent.entry(plugin.to_string()).or_default();
        sent.retain(|t| t.elapsed() < Duration::from_secs(60));
        if sent.len() >= PER_MINUTE {
            return Err(Refused::OverLimit);
        }
        sent.push(Instant::now());
    }
    let got = send(host, url, post, content_type)?;
    if post.is_none() && got.0 == 200 {
        let mut past = past().lock().unwrap();
        if past.kept.len() >= KEPT {
            past.kept.remove(0);
        }
        past.kept.push((plugin.to_string(), url.to_string(), Instant::now(), got.clone()));
    }
    Ok(got)
}

fn send(host: &str, url: &str, post: Option<&[u8]>, content_type: Option<&str>) -> Result<Response, Refused> {
    let addresses: Vec<IpAddr> = (host, 443).to_socket_addrs().map_err(|_| Refused::Unavailable)?.map(|a| a.ip()).collect();
    if addresses.iter().any(|a| !outside(*a)) {
        return Err(Refused::Denied);
    }
    // (IPv4 first: a computer often has no IPv6 route)
    let ip = addresses.iter().find(|a| a.is_ipv4()).or(addresses.first()).ok_or(Refused::Unavailable)?;
    let pinned = match ip {
        IpAddr::V4(a) => format!("{host}:443:{a}"),
        IpAddr::V6(a) => format!("{host}:443:[{a}]"),
    };
    let mut curl = Command::new("curl");
    // (-q first: the person's .curlrc has no say)
    curl.args(["-q", "--silent", "--globoff", "--proto", "=https", "--noproxy", "*", "--max-time", PATIENCE, "--user-agent", "memrium-extension"]);
    curl.arg("--max-filesize").arg(ANSWER.to_string()).arg("--resolve").arg(pinned).args(["--write-out", "\n%{http_code}"]);
    if let Some(t) = content_type {
        curl.arg("--header").arg(format!("Content-Type: {t}"));
    }
    if post.is_some() {
        curl.args(["--data-binary", "@-"]);
    }
    curl.arg("--url").arg(url);
    curl.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = curl.spawn().map_err(|_| Refused::Unavailable)?;
    let mut input = child.stdin.take().ok_or(Refused::Unavailable)?;
    let _ = input.write_all(post.unwrap_or_default());
    drop(input);
    let mut out = Vec::new();
    let read = child.stdout.take().ok_or(Refused::Unavailable)?.take(ANSWER as u64 + 8).read_to_end(&mut out);
    if out.len() > ANSWER + 4 {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|_| Refused::Unavailable)?;
    // (63: more than --max-filesize)
    if out.len() > ANSWER + 4 || status.code() == Some(63) {
        return Err(Refused::TooLarge);
    }
    if read.is_err() || !status.success() {
        return Err(Refused::Unavailable);
    }
    let at = out.iter().rposition(|b| *b == b'\n').ok_or(Refused::Unavailable)?;
    let code = std::str::from_utf8(&out[at + 1..]).ok().and_then(|s| s.parse().ok()).ok_or(Refused::Unavailable)?;
    out.truncate(at);
    Ok((code, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_internet_is_outside() {
        for no in ["127.0.0.1", "10.0.0.1", "192.168.1.1", "172.16.0.1", "169.254.1.1", "100.64.0.1", "0.0.0.0", "::1", "fe80::1", "fd00::1", "::ffff:192.168.0.1"] {
            assert!(!outside(no.parse().unwrap()), "{no}");
        }
        for yes in ["1.1.1.1", "104.18.0.1", "2606:4700::1111"] {
            assert!(outside(yes.parse().unwrap()), "{yes}");
        }
    }

    #[test]
    fn an_address_is_plain_https() {
        assert_eq!(host_of("https://api.example.org/a?b=1"), Some("api.example.org"));
        for no in ["http://example.org", "https://a@b.org/", "https://b.org:8080/", "https://b.org/a b", "https://b.org\\@evil.org", "https://"] {
            assert_eq!(host_of(no), None, "{no}");
        }
    }

    #[test]
    fn this_computer_is_refused() {
        assert!(matches!(fetch("t", "https://localhost/", None, None), Err(Refused::Denied)));
    }
}
