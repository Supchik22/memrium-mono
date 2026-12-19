//! The CommonMark 0.31.2 specification's 652 examples (`spec.json`, from spec.commonmark.org): each Markdown text must
//! come out as exactly the HTML it is given with.

#[test]
fn every_example_of_the_specification() {
    let spec: serde_json::Value = serde_json::from_str(include_str!("spec.json")).unwrap();
    let mut failed = Vec::new();
    let all = spec.as_array().unwrap();
    for e in all {
        let (md, want) = (e["markdown"].as_str().unwrap(), e["html"].as_str().unwrap());
        let got = std::panic::catch_unwind(|| memrium_markdown::to_html(md)).unwrap_or_else(|_| "PANIC".into());
        if got != want {
            failed.push((e["example"].as_u64().unwrap(), e["section"].as_str().unwrap().to_string(), md.to_string(), want.to_string(), got));
        }
    }
    for (n, section, md, want, got) in failed.iter().take(12) {
        eprintln!("--- example {n} ({section})\nmarkdown: {md:?}\nwant:     {want:?}\ngot:      {got:?}");
    }
    let mut by_section = std::collections::BTreeMap::new();
    for f in &failed {
        *by_section.entry(f.1.as_str()).or_insert(0) += 1;
    }
    eprintln!("{} of {} failed: {by_section:?}", failed.len(), all.len());
    assert_eq!(all.len(), 652, "the whole specification is there");
    assert!(failed.is_empty());
}
