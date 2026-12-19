//! The examples of GitHub's extensions, from cmark-gfm (`gfm_extensions.txt`, and the examples of `gfm_spec.txt` that
//! are marked as being of an extension). They are written in the specification's own format: a fence of 32 backticks
//! and `example`, the Markdown, a line with a dot, the HTML, the closing fence.

use memrium_markdown::{parse_with, Options};

struct Example {
    n: usize,
    info: String,
    markdown: String,
    html: String,
}

fn examples(text: &str) -> Vec<Example> {
    let fence = "`".repeat(32);
    let (mut out, mut state, mut cur) = (Vec::new(), 0, Example { n: 0, info: String::new(), markdown: String::new(), html: String::new() });
    let mut n = 0;
    for line in text.split('\n') {
        match state {
            0 => {
                if let Some(info) = line.strip_prefix(&format!("{fence} example")) {
                    n += 1;
                    cur = Example { n, info: info.trim().to_string(), markdown: String::new(), html: String::new() };
                    state = 1;
                }
            }
            1 => {
                if line == "." {
                    state = 2;
                } else {
                    cur.markdown.push_str(&line.replace('\u{2192}', "\t"));
                    cur.markdown.push('\n');
                }
            }
            _ => {
                if line == fence {
                    state = 0;
                    out.push(std::mem::replace(&mut cur, Example { n: 0, info: String::new(), markdown: String::new(), html: String::new() }));
                } else {
                    cur.html.push_str(&line.replace('\u{2192}', "\t"));
                    cur.html.push('\n');
                }
            }
        }
    }
    out
}

fn check(name: &str, all: Vec<Example>, wanted: impl Fn(&Example) -> bool) {
    let options = Options { heading_ids: false, ..Options::github() };
    let (mut ran, mut failed) = (0, Vec::new());
    for e in all.iter().filter(|e| wanted(e)) {
        ran += 1;
        let got = std::panic::catch_unwind(|| parse_with(&e.markdown, &options).to_html()).unwrap_or_else(|_| "PANIC".into());
        if e.html != "<IGNORE>\n" && got != e.html {
            failed.push((e.n, e.markdown.clone(), e.html.clone(), got));
        }
    }
    for (n, md, want, got) in failed.iter().take(8) {
        eprintln!("--- {name} example {n}\nmarkdown:\n{md}\nwant:\n{want}\ngot:\n{got}");
    }
    eprintln!("{name}: {} of {ran} failed", failed.len());
    assert!(ran > 0 && failed.is_empty());
}

#[test]
fn the_extensions_file() {
    let all = examples(include_str!("gfm_extensions.txt"));
    assert!(all.len() >= 30, "{} examples", all.len());
    check("extensions.txt", all, |e| e.info != "disabled");
}

#[test]
fn the_extension_examples_of_the_gfm_specification() {
    let all = examples(include_str!("gfm_spec.txt"));
    // (the plain ones are CommonMark 0.29's, which the other test file has in its newer form)
    check("spec.txt", all, |e| matches!(e.info.as_str(), "table" | "strikethrough" | "autolink" | "tagfilter"));
}
