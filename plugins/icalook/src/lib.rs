//! iCal Look: Space on a calendar file (.ics) shows its events as a page, soonest first. The first extension of Quick Look.

#[derive(Debug, Default, PartialEq)]
pub struct Event {
    pub summary: String,
    pub start: String,
    pub end: String,
    pub place: String,
    pub notes: String,
}

/// "20261224T180000Z" as "2026-12-24 18:00", "20261224" as "2026-12-24"; what it cannot read stays as it is.
pub fn when(v: &str) -> String {
    let v = v.trim();
    let digits = |r: std::ops::Range<usize>| v.get(r).filter(|s| s.bytes().all(|b| b.is_ascii_digit()));
    match (digits(0..4), digits(4..6), digits(6..8)) {
        (Some(y), Some(m), Some(d)) => match (v.get(8..9), digits(9..11), digits(11..13)) {
            (Some("T"), Some(h), Some(min)) => format!("{y}-{m}-{d} {h}:{min}"),
            _ => format!("{y}-{m}-{d}"),
        },
        _ => v.to_string(),
    }
}

fn unescape(v: &str) -> String {
    v.replace("\\n", "\n").replace("\\N", "\n").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\")
}

/// The events of a calendar, as written (folded lines are joined; the parameters of a property are dropped).
pub fn events(text: &str) -> Vec<Event> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        match raw.strip_prefix(' ').or_else(|| raw.strip_prefix('\t')) {
            Some(more) if !lines.is_empty() => lines.last_mut().unwrap().push_str(more),
            _ => lines.push(raw.trim_end().to_string()),
        }
    }
    let mut out = Vec::new();
    let mut now: Option<Event> = None;
    for l in lines {
        let Some((key, value)) = l.split_once(':') else { continue };
        let name = key.split(';').next().unwrap_or("").to_ascii_uppercase();
        match (name.as_str(), now.as_mut()) {
            ("BEGIN", _) if value.eq_ignore_ascii_case("VEVENT") => now = Some(Event::default()),
            ("END", Some(_)) if value.eq_ignore_ascii_case("VEVENT") => out.extend(now.take()),
            ("SUMMARY", Some(e)) => e.summary = unescape(value),
            ("DTSTART", Some(e)) => e.start = when(value),
            ("DTEND", Some(e)) => e.end = when(value),
            ("LOCATION", Some(e)) => e.place = unescape(value),
            ("DESCRIPTION", Some(e)) => e.notes = unescape(value),
            _ => {}
        }
    }
    // (the same form sorts the same way: year first)
    out.sort_by(|a, b| a.start.cmp(&b.start));
    out
}

/// The page: a heading for each event with when and where, and its notes under it.
pub fn page(events: &[Event]) -> String {
    let mut md = String::new();
    for e in events.iter().take(200) {
        let title = if e.summary.is_empty() { "(no title)" } else { &e.summary };
        md.push_str(&format!("## {}\n\n", title.replace(['#', '*', '_', '`', '[', ']'], " ")));
        let span = match (e.start.is_empty(), e.end.is_empty()) {
            (true, _) => String::new(),
            (false, true) => e.start.clone(),
            (false, false) => format!("{} – {}", e.start, e.end),
        };
        if !span.is_empty() {
            md.push_str(&format!("**When** {span}\n\n"));
        }
        if !e.place.is_empty() {
            md.push_str(&format!("**Where** {}\n\n", e.place));
        }
        if !e.notes.is_empty() {
            md.push_str(&e.notes.lines().map(|l| format!("> {l}\n")).collect::<String>());
            md.push('\n');
        }
    }
    md
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "../wit", world: "preview-extension" });

    use exports::memrium::plugin::preview::{Fact, File, Guest, Shown};

    struct ICalook;

    impl Guest for ICalook {
        fn show(file: File) -> Result<Shown, String> {
            let text = String::from_utf8_lossy(&file.head);
            let all = crate::events(&text);
            if all.is_empty() {
                return Err("no events in it".into());
            }
            let mut facts = vec![Fact { name: "Events".into(), value: all.len().to_string() }];
            if let (Some(first), Some(last)) = (all.iter().find(|e| !e.start.is_empty()), all.iter().rev().find(|e| !e.start.is_empty())) {
                facts.push(Fact { name: "From".into(), value: first.start.clone() });
                facts.push(Fact { name: "Until".into(), value: last.start.clone() });
            }
            Ok(Shown { picture: None, text: None, markdown: Some(crate::page(&all)), facts })
        }
    }

    export!(ICalook);
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Lunch\\, with Olha\r\nDTSTART:20261224T120000Z\r\nDTEND:20261224T130000Z\r\nLOCATION:Cafe\r\n  on Rynok\r\nDESCRIPTION:Bring the book\\nand the keys\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nSUMMARY:Call\r\nDTSTART;VALUE=DATE:20261201\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn events_are_read_folded_unescaped_and_sorted() {
        let e = events(ICS);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].summary, "Call");
        assert_eq!(e[0].start, "2026-12-01");
        assert_eq!(e[1].summary, "Lunch, with Olha");
        assert_eq!((e[1].start.as_str(), e[1].end.as_str()), ("2026-12-24 12:00", "2026-12-24 13:00"));
        assert_eq!(e[1].place, "Cafe on Rynok");
        assert_eq!(e[1].notes, "Bring the book\nand the keys");
    }

    #[test]
    fn the_page_has_a_heading_when_where_and_notes() {
        let md = page(&events(ICS));
        assert!(md.starts_with("## Call\n\n**When** 2026-12-01\n"), "{md}");
        assert!(md.contains("**When** 2026-12-24 12:00 – 2026-12-24 13:00"));
        assert!(md.contains("**Where** Cafe on Rynok"));
        assert!(md.contains("> Bring the book\n> and the keys"));
    }

    #[test]
    fn what_is_not_a_calendar_has_no_events() {
        assert!(events("just some text").is_empty());
        assert_eq!(when("later"), "later");
    }
}
