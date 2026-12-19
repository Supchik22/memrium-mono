//! Extended autolinks (extension): `www.example.com`, `https://…` and `name@host.tld` inside plain text, with the rules
//! of GitHub for where a link ends (no trailing punctuation, parentheses that are not its own, `&amp;`-like endings).

use crate::scan::normalize_uri;
use crate::tree::{Kind, NodeId, Tree, NIL};

/// Turns the links hidden in the text of `root`'s spans into links, except inside links and images.
pub fn linkify(tree: &mut Tree, root: NodeId) {
    let mut texts = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        let mut c = tree.nodes[n].first_child;
        while c != NIL {
            match &tree.nodes[c].kind {
                Kind::Text(_) => texts.push(c),
                Kind::Link { .. } | Kind::Image { .. } => {}
                _ => {
                    if tree.nodes[c].first_child != NIL {
                        stack.push(c);
                    }
                }
            }
            c = tree.nodes[c].next;
        }
    }
    for node in texts {
        let Kind::Text(text) = tree.nodes[node].kind.clone() else { continue };
        let found = find_links(&text);
        if found.is_empty() {
            continue;
        }
        let mut at = node;
        let mut from = 0;
        for (start, end, href) in found {
            if start > from {
                let t = tree.new_node(Kind::Text(text[from..start].to_string()));
                tree.insert_after(at, t);
                at = t;
            }
            let link = tree.new_node(Kind::Link { dest: normalize_uri(&href), title: String::new() });
            let t = tree.new_node(Kind::Text(text[start..end].to_string()));
            tree.append_child(link, t);
            tree.insert_after(at, link);
            at = link;
            from = end;
        }
        if from < text.len() {
            let t = tree.new_node(Kind::Text(text[from..].to_string()));
            tree.insert_after(at, t);
        }
        tree.unlink(node);
    }
}

/// A character that may be in a host name: not a space, not ASCII punctuation (`-`, `_` and `.` are asked for apart).
fn host_char(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphanumeric()
    } else {
        !c.is_whitespace() && !matches!(c, '\u{a1}'..='\u{bf}' | '\u{2000}'..='\u{206f}' | '\u{3000}'..='\u{303f}')
    }
}

/// The end of the host name that begins at `start`, if it is a valid one: segments of letters, digits, `-` and `_`
/// separated by dots, no `_` in the last two, and (unless `short`) at least one dot.
fn domain_end(s: &str, start: usize, short: bool) -> Option<usize> {
    let (mut dots, mut under_last, mut under_now, mut end) = (0, 0, 0, start);
    for (i, c) in s[start..].char_indices() {
        if c == '_' {
            under_now += 1;
        } else if c == '.' {
            under_last = under_now;
            under_now = 0;
            dots += 1;
        } else if !(host_char(c) || c == '-') {
            break;
        }
        end = start + i + c.len_utf8();
    }
    if under_last > 0 || under_now > 0 || end == start {
        return None;
    }
    (short || dots > 0).then_some(end)
}

/// Where a link that runs from `start` to `end` really ends: trailing punctuation, parentheses that close nothing, and
/// what looks like the end of a character reference are not part of it.
fn trim_end(s: &str, start: usize, mut end: usize) -> usize {
    let b = s.as_bytes();
    while end > start {
        match b[end - 1] {
            b')' => {
                let opening = b[start..end].iter().filter(|&&c| c == b'(').count();
                let closing = b[start..end].iter().filter(|&&c| c == b')').count();
                if closing <= opening {
                    return end;
                }
                end -= 1;
            }
            b'?' | b'!' | b'.' | b',' | b':' | b'*' | b'_' | b'~' | b'\'' | b'"' => end -= 1,
            b';' => {
                let mut at = end.saturating_sub(2);
                while at > start && b[at].is_ascii_alphabetic() {
                    at -= 1;
                }
                if at + 2 < end && b[at] == b'&' {
                    end = at;
                } else {
                    end -= 1;
                }
            }
            _ => return end,
        }
    }
    end
}

/// From the end of a host name to the end of the path: up to a space or `<`.
fn path_end(s: &str, mut end: usize) -> usize {
    let b = s.as_bytes();
    while end < b.len() && !b[end].is_ascii_whitespace() && b[end] != b'<' {
        end += 1;
    }
    end
}

/// The links of a text: where each begins and ends, and its address.
pub fn find_links(s: &str) -> Vec<(usize, usize, String)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let (mut from, mut i) = (0, 0);
    while i < b.len() {
        let found = match b[i] {
            b'w' if b[i..].starts_with(b"www.") => www(s, from, i),
            b':' if b[i..].starts_with(b"://") => scheme(s, from, i),
            b'@' => email(s, from, i),
            _ => None,
        };
        match found {
            Some((start, end, href)) if start >= from && end > i => {
                out.push((start, end, href));
                from = end;
                i = end;
            }
            _ => i += 1,
        }
    }
    out
}

fn www(s: &str, from: usize, i: usize) -> Option<(usize, usize, String)> {
    if i > 0 {
        let before = s[..i].chars().next_back()?;
        if !(before.is_whitespace() || "*_~(".contains(before)) || i == from && from > 0 {
            return None;
        }
    }
    let dom = domain_end(s, i, false)?;
    let end = trim_end(s, i, path_end(s, dom));
    (end > dom.min(i + 4)).then(|| (i, end, format!("http://{}", &s[i..end])))
}

fn scheme(s: &str, from: usize, i: usize) -> Option<(usize, usize, String)> {
    let b = s.as_bytes();
    let mut start = i;
    while start > from && b[start - 1].is_ascii_alphabetic() {
        start -= 1;
    }
    let word = s[start..i].to_ascii_lowercase();
    if !matches!(word.as_str(), "http" | "https" | "ftp") {
        return None;
    }
    let dom = domain_end(s, i + 3, true)?;
    let end = trim_end(s, start, path_end(s, dom));
    (end > i + 3).then(|| (start, end, s[start..end].to_string()))
}

fn email(s: &str, from: usize, i: usize) -> Option<(usize, usize, String)> {
    let b = s.as_bytes();
    let mut start = i;
    while start > from && (b[start - 1].is_ascii_alphanumeric() || b".+-_".contains(&b[start - 1])) {
        start -= 1;
    }
    if start == i {
        return None;
    }
    let (mut j, mut ats, mut dots) = (i, 0, 0);
    while j < b.len() {
        let c = b[j];
        if c.is_ascii_alphanumeric() || c == b'-' || c == b'_' {
            j += 1;
        } else if c == b'@' {
            ats += 1;
            j += 1;
        } else if c == b'.' && j + 1 < b.len() && b[j + 1].is_ascii_alphanumeric() {
            dots += 1;
            j += 1;
        } else {
            break;
        }
    }
    if j - i < 2 || ats != 1 || dots == 0 || (!b[j - 1].is_ascii_alphabetic() && b[j - 1] != b'.') {
        return None;
    }
    let mut end = trim_end(s, start, j);
    // (`mailto:` and `xmpp:` before the address are part of the link; `xmpp:` may have a resource after it)
    let before = &s[from..start];
    let prefixed = |p: &str| before.ends_with(p) && !before[..before.len() - p.len()].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric());
    if prefixed("mailto:") {
        let st = start - 7;
        return Some((st, end, s[st..end].to_string()));
    }
    if prefixed("xmpp:") {
        let st = start - 5;
        if b.get(end) == Some(&b'/') {
            let mut k = end + 1;
            while k < b.len() && (b[k].is_ascii_alphanumeric() || b"@._-/".contains(&b[k])) {
                k += 1;
            }
            end = trim_end(s, start, k);
        }
        return Some((st, end, s[st..end].to_string()));
    }
    Some((start, end, format!("mailto:{}", &s[start..end])))
}
