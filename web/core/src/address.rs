//! What is typed into the address field, as an address (the same rules as the desktop browser, without its files and
//! own pages).

/// The search engines offered, as in the desktop's settings: what is kept, the name shown, where the words go.
pub const SEARCHES: [(&str, &str, &str); 4] = [
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("google", "Google", "https://www.google.com/search?q="),
    ("brave", "Brave", "https://search.brave.com/search?q="),
    ("startpage", "Startpage", "https://www.startpage.com/sp/search?query="),
];

pub fn search_url(kept: &str) -> &'static str {
    SEARCHES.iter().find(|s| s.0 == kept).unwrap_or(&SEARCHES[0]).2
}

/// A page, or a search for what was typed.
pub fn of(typed: &str, search: &str) -> Option<String> {
    let t = typed.trim();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if (lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("about:")) && !t.contains(' ') {
        return Some(t.to_string());
    }
    let host = t.split(['/', '?', '#']).next().unwrap_or(t);
    let local = host == "localhost" || host.starts_with("localhost:");
    if !t.contains(char::is_whitespace) && (local || host.contains('.') && !host.ends_with('.') && !host.starts_with('.') && !host.contains(':') || host.rsplit_once(':').is_some_and(|(h, p)| h.contains('.') && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))) {
        let scheme = if local || host.starts_with("127.") { "http" } else { "https" };
        return Some(format!("{scheme}://{t}"));
    }
    let mut q = String::new();
    for b in t.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => q.push(b as char),
            _ => q.push_str(&format!("%{b:02X}")),
        }
    }
    Some(format!("{search}{q}"))
}

/// The host of a web address, without "www.".
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |r| r.1);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_things_become_addresses() {
        let a = |t| of(t, search_url("google"));
        assert_eq!(a(" example.com/a ").unwrap(), "https://example.com/a");
        assert_eq!(a("localhost:8000").unwrap(), "http://localhost:8000");
        assert_eq!(a("192.168.1.1:80/x").unwrap(), "https://192.168.1.1:80/x");
        assert_eq!(a("how to nix").unwrap(), "https://www.google.com/search?q=how%20to%20nix");
        // a script or a file typed or shared in is only words to look for
        assert!(a("javascript:alert(1)").unwrap().starts_with("https://www.google.com/search?q=javascript"));
        assert!(a("file:///sdcard").unwrap().starts_with("https://www.google.com/search?q=file"));
        assert_eq!(a("  "), None);
        assert_eq!(search_url("nothing"), SEARCHES[0].2);
        assert_eq!(host("https://www.a.org/b"), "a.org");
    }
}
