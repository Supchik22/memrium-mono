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

#[test]
fn icalook_shows_a_calendar_and_only_what_it_names() {
    use memrium_core::plugins::Looked;
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../icalook/target/package");
    if !built.join("plugin.wasm").exists() {
        eprintln!("skipped: plugins/icalook is not built");
        return;
    }
    let root = std::env::temp_dir().join(format!("memrium-plugins-test-icalook-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let to = root.join("plugins/icalook");
    std::fs::create_dir_all(&to).unwrap();
    for name in ["plugin.toml", "plugin.wasm"] {
        std::fs::copy(built.join(name), to.join(name)).unwrap();
    }
    let files = root.join("files");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("plan.ics"), "BEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Lunch\nDTSTART:20261224T120000Z\nLOCATION:Cafe\nEND:VEVENT\nEND:VCALENDAR\n").unwrap();
    std::fs::write(files.join("empty.ics"), "nothing here").unwrap();
    std::fs::write(files.join("notes.txt"), "BEGIN:VEVENT").unwrap();
    let mut host = Host::new(root.join("plugins"), root.join("data")).unwrap();
    let look = |host: &mut Host, name: &str, mime: &str| host.answer(Ask::Look { path: files.join(name), mime: mime.into() });

    let Answer::Looked(Looked { plugin, markdown, facts, picture, .. }) = look(&mut host, "plan.ics", "text/calendar") else { panic!() };
    assert_eq!((plugin.as_str(), picture), ("icalook", None));
    let md = markdown.expect("a page");
    assert!(md.contains("## Lunch") && md.contains("**Where** Cafe") && md.contains("2026-12-24 12:00"), "{md}");
    assert!(facts.contains(&("Events".to_string(), "1".to_string())));
    // by its type alone, without the extension in the name
    std::fs::copy(files.join("plan.ics"), files.join("plan")).unwrap();
    assert!(matches!(look(&mut host, "plan", "text/calendar"), Answer::Looked(_)));
    // it says it has nothing: the program goes on with what it has itself
    assert!(matches!(look(&mut host, "empty.ics", "text/calendar"), Answer::Failed(_)));
    // a kind it does not name is not handed to it; nor is a folder, nor what is not there
    assert!(matches!(look(&mut host, "notes.txt", "text/plain"), Answer::Absent(_)));
    assert!(matches!(host.answer(Ask::Look { path: files.clone(), mime: "inode/directory".into() }), Answer::Failed(_)));
    assert!(matches!(look(&mut host, "gone.ics", "text/calendar"), Answer::Failed(_)));
    // it is not a notes or a launcher extension
    assert!(matches!(host.answer(Ask::Actions), Answer::Actions(a) if a.is_empty()));
    assert!(matches!(host.answer(Ask::Search { query: "plan".into() }), Answer::Hits(h) if h.is_empty()));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ask_claude_takes_an_area_asks_and_marks() {
    use memrium_core::plugins::{Effect, Input, Turn};
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ask-claude/target/package");
    if !built.join("plugin.wasm").exists() {
        eprintln!("skipped: plugins/ask-claude is not built");
        return;
    }
    let root = std::env::temp_dir().join(format!("memrium-plugins-claude-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let to = root.join("plugins/ask-claude");
    std::fs::create_dir_all(&to).unwrap();
    for name in ["plugin.toml", "plugin.wasm"] {
        std::fs::copy(built.join(name), to.join(name)).unwrap();
    }
    let mut host = Host::new(root.join("plugins"), root.join("data")).unwrap();
    let id = || "ask-claude".to_string();
    let Answer::Commands(commands) = host.answer(Ask::Commands) else { panic!() };
    assert_eq!(commands.iter().map(|c| (c.id.as_str(), c.commands_on)).collect::<Vec<_>>(), [("ask", false), ("again", false)]);

    let mut state = String::new();
    let mut turn = |host: &mut Host, input: Input| -> Turn {
        let Answer::Turn(t) = host.answer(Ask::Browser { plugin: id(), state: state.clone(), input }) else { panic!() };
        state = t.state.clone();
        t
    };
    assert_eq!(turn(&mut host, Input::Command("ask".into())).effects, [Effect::TakeArea]);
    assert!(turn(&mut host, Input::Area { title: "T".into(), url: "https://e.org/".into() }).view.is_some());
    let asked = turn(&mut host, Input::Event(Event::Typed { node: 1, value: "Mark it".into() }));
    assert!(matches!(&asked.effects[1], Effect::Ask(q) if q.with_page && q.message.contains("Mark it")));
    let answered = turn(&mut host, Input::Answer(Ok("Yes.\n```marks\n[{\"colour\":\"green\",\"text\":\"a\"}]\n```".into())));
    assert!(matches!(&answered.effects[0], Effect::Mark(m) if m.len() == 1));
    assert_eq!(turn(&mut host, Input::Event(Event::Pressed(10))).copied.as_deref(), Some("Yes."));

    assert_eq!(host.may_assist("ask-claude"), Ok(false));
    host.answer(Ask::AllowCommands { plugin: id(), on: true });
    assert_eq!(host.may_assist("ask-claude"), Ok(true));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "asks CoinGecko over the network"]
fn crypto_gets_a_price() {
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../crypto/target/package");
    let root = std::env::temp_dir().join(format!("memrium-plugins-test-crypto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let to = root.join("plugins/crypto");
    std::fs::create_dir_all(&to).unwrap();
    for name in ["plugin.toml", "plugin.wasm"] {
        std::fs::copy(built.join(name), to.join(name)).unwrap();
    }
    let mut host = Host::new(root.join("plugins"), root.join("data")).unwrap();
    let mut search = || match host.answer(Ask::Search { query: "crypto btc".into() }) {
        Answer::Hits(h) => h,
        other => panic!("{other:?}"),
    };
    let hits = search();
    println!("{} | {:?}", hits[0].title, hits[0].subtitle);
    assert!(hits[0].title.starts_with("BTC = $"));
    // (the second time within the host's memory: the same)
    assert_eq!(search()[0].title, hits[0].title);
    let _ = std::fs::remove_dir_all(&root);
}
