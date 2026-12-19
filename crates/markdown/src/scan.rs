//! The small recognisers both halves of the parser share: character classes, escapes and entities, links' addresses,
//! and the shapes of raw HTML.

use crate::entities::ENTITIES;

/// ASCII punctuation: what a backslash may escape.
pub fn is_escapable(c: char) -> bool {
    c.is_ascii_punctuation()
}

/// Unicode whitespace as the specification means it (spaces, tab, line ends, form feed, category Zs).
pub fn is_unicode_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

/// Punctuation and symbols (categories P and S). The standard library has no categories: past ASCII, what is neither a
/// letter, a digit, a space, a control nor a combining mark is taken for one.
pub fn is_punctuation(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_punctuation();
    }
    !c.is_alphanumeric() && !is_unicode_whitespace(c) && !c.is_control() && !matches!(c, '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{2028}' | '\u{2029}' | '\u{feff}') && !is_mark(c)
}

fn is_mark(c: char) -> bool {
    matches!(c, '\u{483}'..='\u{489}' | '\u{591}'..='\u{5bd}' | '\u{64b}'..='\u{65f}' | '\u{900}'..='\u{903}' | '\u{93a}'..='\u{94f}' | '\u{e31}' | '\u{e34}'..='\u{e3a}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe00}'..='\u{fe0f}' | '\u{fe20}'..='\u{fe2f}')
}

/// A space, tab or line end (what the specification calls whitespace in the middle of a line).
pub fn is_space_or_tab(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// Appends `text` with `& < > "` made safe for HTML.
pub fn escape_html(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

/// The text a numeric or named reference stands for; `reference` is what lies between `&` and `;`.
pub fn decode_entity(reference: &str) -> Option<String> {
    if let Some(num) = reference.strip_prefix('#') {
        let value = match num.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse::<u32>().ok()?,
        };
        let c = char::from_u32(value).filter(|&c| c != '\0').unwrap_or('\u{fffd}');
        return Some(c.to_string());
    }
    let at = ENTITIES.binary_search_by(|(name, _)| name.cmp(&reference)).ok()?;
    Some(ENTITIES[at].1.to_string())
}

/// A reference `&…;` at the start of `s`: how long it is, and what it stands for.
pub fn entity_at(s: &str) -> Option<(usize, String)> {
    let b = s.as_bytes();
    if b.first() != Some(&b'&') {
        return None;
    }
    let end = s.find(';')?;
    let body = &s[1..end];
    let ok = if let Some(num) = body.strip_prefix('#') {
        match num.strip_prefix(['x', 'X']) {
            Some(hex) => (1..=6).contains(&hex.len()) && hex.bytes().all(|c| c.is_ascii_hexdigit()),
            None => (1..=7).contains(&num.len()) && num.bytes().all(|c| c.is_ascii_digit()),
        }
    } else {
        (2..=32).contains(&body.len()) && body.as_bytes()[0].is_ascii_alphabetic() && body.bytes().all(|c| c.is_ascii_alphanumeric())
    };
    if !ok {
        return None;
    }
    decode_entity(body).map(|text| (end + 1, text))
}

/// Backslash escapes and character references of a destination, a title or an info string replaced by what they mean.
pub fn unescape_string(s: &str) -> String {
    if !s.contains(['\\', '&']) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(['\\', '&']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with('\\') {
            match rest[1..].chars().next() {
                Some(c) if is_escapable(c) => {
                    out.push(c);
                    rest = &rest[2..];
                }
                _ => {
                    out.push('\\');
                    rest = &rest[1..];
                }
            }
        } else if let Some((len, text)) = entity_at(rest) {
            out.push_str(&text);
            rest = &rest[len..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// An address made fit for an `href`: what is not allowed is written as `%XX`, what is already so is left.
pub fn normalize_uri(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let keep = c.is_ascii_alphanumeric() || b";/?:@&=+$,-_.!~*'()#".contains(&c);
        if keep {
            out.push(c as char);
        } else if c == b'%' && i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
            out.push('%');
        } else {
            out.push_str(&format!("%{c:02X}"));
        }
        i += 1;
    }
    out
}

/// The label of a link, as it is looked up: its edges trimmed, runs of white space one space, case folded.
pub fn normalize_reference(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut space = false;
    for c in label.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r')).chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\r') {
            space = true;
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
    }
    out.to_lowercase().to_uppercase()
}

// ---- raw HTML ---------------------------------------------------------------------------------------------------

fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && is_ws(b[i]) {
        i += 1;
    }
    i
}

fn tag_name(b: &[u8], mut i: usize) -> Option<usize> {
    if !b.get(i)?.is_ascii_alphabetic() {
        return None;
    }
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-') {
        i += 1;
    }
    Some(i)
}

/// An opening tag at the start of `s`: its length.
fn open_tag(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if b.first() != Some(&b'<') {
        return None;
    }
    let mut i = tag_name(b, 1)?;
    loop {
        let after_space = skip_ws(b, i);
        let named = after_space > i && b.get(after_space).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_' || *c == b':');
        if !named {
            break;
        }
        let mut j = after_space;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || matches!(b[j], b'_' | b':' | b'.' | b'-')) {
            j += 1;
        }
        // (a value, if there is one that is well formed)
        let eq = skip_ws(b, j);
        if b.get(eq) == Some(&b'=') {
            let v = skip_ws(b, eq + 1);
            match b.get(v) {
                Some(&q) if q == b'"' || q == b'\'' => {
                    if let Some(end) = b[v + 1..].iter().position(|&c| c == q) {
                        j = v + 1 + end + 1;
                    }
                }
                Some(_) => {
                    let mut k = v;
                    while k < b.len() && !is_ws(b[k]) && !matches!(b[k], b'"' | b'\'' | b'=' | b'<' | b'>' | b'`') && b[k] > 0x20 {
                        k += 1;
                    }
                    if k > v {
                        j = k;
                    }
                }
                None => {}
            }
        }
        i = j;
    }
    i = skip_ws(b, i);
    if b.get(i) == Some(&b'/') {
        i += 1;
    }
    (b.get(i) == Some(&b'>')).then_some(i + 1)
}

fn close_tag(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if !s.starts_with("</") {
        return None;
    }
    let i = skip_ws(b, tag_name(b, 2)?);
    (b.get(i) == Some(&b'>')).then_some(i + 1)
}

/// An opening or closing tag alone on its line (the seventh kind of HTML block): whether `s` is one.
pub fn is_lone_tag(s: &str) -> bool {
    let len = open_tag(s).or_else(|| close_tag(s));
    len.is_some_and(|len| s.as_bytes()[len..].iter().all(|&c| is_ws(c)))
}

/// Raw HTML inside a line (a tag, a comment, an instruction, a declaration or CDATA) at the start of `s`: its length.
pub fn html_tag(s: &str) -> Option<usize> {
    if let Some(n) = open_tag(s).or_else(|| close_tag(s)) {
        return Some(n);
    }
    if s.starts_with("<!-->") {
        return Some(5);
    }
    if s.starts_with("<!--->") {
        return Some(6);
    }
    if let Some(rest) = s.strip_prefix("<!--") {
        return rest.find("-->").map(|at| 4 + at + 3);
    }
    if let Some(rest) = s.strip_prefix("<?") {
        return rest.find("?>").map(|at| 2 + at + 2);
    }
    if let Some(rest) = s.strip_prefix("<![CDATA[") {
        return rest.find("]]>").map(|at| 9 + at + 3);
    }
    if let Some(rest) = s.strip_prefix("<!") {
        let b = rest.as_bytes();
        let letters = b.iter().take_while(|c| c.is_ascii_alphabetic()).count();
        if letters == 0 {
            return None;
        }
        let sp = skip_ws(b, letters);
        if sp == letters {
            return None;
        }
        return rest[sp..].find('>').map(|at| 2 + sp + at + 1);
    }
    None
}

const BLOCK_TAGS: [&str; 62] = [
    "address", "article", "aside", "base", "basefont", "blockquote", "body", "caption", "center", "col", "colgroup", "dd", "details", "dialog", "dir", "div", "dl", "dt", "fieldset",
    "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hr", "html", "iframe", "legend", "li", "link", "main", "menu",
    "menuitem", "nav", "noframes", "ol", "optgroup", "option", "p", "param", "search", "section", "summary", "table", "tbody", "td", "tfoot", "th", "thead", "title", "tr", "track", "ul",
];

fn starts_with_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// Whether a line begins an HTML block of kind `kind` (1 to 7).
pub fn html_block_start(kind: u8, s: &str) -> bool {
    let b = s.as_bytes();
    match kind {
        1 => ["<script", "<pre", "<textarea", "<style"].iter().any(|t| starts_with_ci(s, t) && matches!(b.get(t.len()), None | Some(b' ' | b'\t' | b'>' | b'\n' | b'\r' | 0x0b | 0x0c))),
        2 => s.starts_with("<!--"),
        3 => s.starts_with("<?"),
        4 => s.starts_with("<!") && b.get(2).is_some_and(|c| c.is_ascii_alphabetic()),
        5 => s.starts_with("<![CDATA["),
        6 => {
            let rest = s.strip_prefix("</").or_else(|| s.strip_prefix('<'));
            let Some(rest) = rest else { return false };
            let name_len = rest.bytes().take_while(|c| c.is_ascii_alphanumeric()).count();
            let name = &rest[..name_len];
            BLOCK_TAGS.iter().any(|t| t.eq_ignore_ascii_case(name)) && {
                let after = &rest.as_bytes()[name_len..];
                after.is_empty() || is_ws(after[0]) || after[0] == b'>' || after.starts_with(b"/>")
            }
        }
        7 => is_lone_tag(s),
        _ => false,
    }
}

/// Whether the rest of a line ends an HTML block of kind `kind` (1 to 5).
pub fn html_block_end(kind: u8, s: &str) -> bool {
    match kind {
        1 => {
            let lower = s.to_ascii_lowercase();
            ["</script>", "</pre>", "</textarea>", "</style>"].iter().any(|t| lower.contains(t))
        }
        2 => s.contains("-->"),
        3 => s.contains("?>"),
        4 => s.contains('>'),
        5 => s.contains("]]>"),
        _ => false,
    }
}
