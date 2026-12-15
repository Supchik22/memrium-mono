//! The real Rozbir in the real sandbox: `plugins/rozbir/build.sh`, then `cargo test -p memrium-plugins`.

use crate::host::Host;
use memrium_core::plugins::{Answer, Ask, Content, Event, Line, Outcome};
use std::path::PathBuf;

#[test]
fn rozbir_is_run_shown_and_pressed() {
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rozbir/target/package");
    if !built.join("plugin.wasm").exists() {
        eprintln!("skipped: plugins/rozbir is not built");
        return;
    }
    let root = std::env::temp_dir().join(format!("memrium-plugins-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let to = root.join("plugins/rozbir");
    std::fs::create_dir_all(&to).unwrap();
    for name in ["plugin.toml", "plugin.wasm"] {
        std::fs::copy(built.join(name), to.join(name)).unwrap();
    }
    let mut host = Host::new(root.join("plugins"), root.join("data")).unwrap();
    let rozbir = || "rozbir".to_string();

    let Answer::Actions(actions) = host.answer(Ask::Actions) else { panic!() };
    assert_eq!(actions.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["members", "parts"]);
    let Answer::Block(block) = host.answer(Ask::Run { plugin: rozbir(), action: "members".into(), selection: "Дощ іде.".into() }) else { panic!() };

    // the brush is «підмет» at first: the first word takes it
    let pressed = |host: &mut Host, block: &str, event: Event| match host.answer(Ask::Handle { plugin: rozbir(), block: block.into(), event }) {
        Answer::Shown { block, view, .. } => (block, view),
        other => panic!("{other:?}"),
    };
    let (new, view) = pressed(&mut host, &block, Event::PiecePressed { node: 1, piece: 1 });
    let block = new.expect("the block changes");
    assert!(block.contains("1 Дощ: підмет"), "{block}");
    let Content::Annotated(pieces) = &view.nodes[1].content else { panic!() };
    assert_eq!((pieces[0].line, pieces[1].line, pieces[2].joined), (Line::Single, Line::Plain, true));

    // another brush is remembered, and choosing it does not touch the note
    let (new, _) = pressed(&mut host, &block, Event::Pressed(101));
    assert_eq!(new, None);
    let (new, _) = pressed(&mut host, &block, Event::PiecePressed { node: 1, piece: 2 });
    assert!(new.unwrap().contains("2 іде: присудок"));

    // a newer block is shown and left alone
    let newer = block.replace("v: 1", "v: 9");
    let (new, view) = pressed(&mut host, &newer, Event::PiecePressed { node: 1, piece: 2 });
    assert!(new.is_none() && view.read_only);

    // what it cannot read is said, and the note is not asked to change
    assert!(matches!(host.answer(Ask::Show { plugin: rozbir(), block: "щось".into() }), Answer::Failed(_)));
    assert!(matches!(host.answer(Ask::Show { plugin: "../x".into(), block: String::new() }), Answer::Absent(_)));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn emoji_answers_only_to_its_keyword_and_copies() {
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../emoji/target/package");
    if !built.join("plugin.wasm").exists() {
        eprintln!("skipped: plugins/emoji is not built");
        return;
    }
    let root = std::env::temp_dir().join(format!("memrium-plugins-test-emoji-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let to = root.join("plugins/emoji");
    std::fs::create_dir_all(&to).unwrap();
    for name in ["plugin.toml", "plugin.wasm"] {
        std::fs::copy(built.join(name), to.join(name)).unwrap();
    }
    let mut host = Host::new(root.join("plugins"), root.join("data")).unwrap();
    let search = |host: &mut Host, q: &str| match host.answer(Ask::Search { query: q.into() }) {
        Answer::Hits(h) => h,
        other => panic!("{other:?}"),
    };
    // without its keyword it sees nothing of what is typed
    assert!(search(&mut host, "cat").is_empty());
    assert!(search(&mut host, "emojicat").is_empty());
    let hits = search(&mut host, "Emoji cat");
    assert_eq!(hits[0].title, "🐱");
    assert_eq!(hits[0].plugin, "emoji");
    assert_eq!(host.answer(Ask::Activate { plugin: "emoji".into(), id: hits[0].id.clone() }), Answer::Outcome(Outcome::Copy("🐱".into())));
    assert_eq!(host.answer(Ask::Activate { plugin: "emoji".into(), id: "x".into() }), Answer::Outcome(Outcome::Nothing));
    // it is not a notes extension
    assert!(matches!(host.answer(Ask::Actions), Answer::Actions(a) if a.is_empty()));
    let _ = std::fs::remove_dir_all(&root);
}
