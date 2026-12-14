//! A computer's folder and a phone's store exchanging messages, as the daemon and the app do, without a network.

use memrium_web_core::desk::{Desk, Talk};
use memrium_web_core::files::{read, write};
use memrium_web_core::phone::Phone;
use memrium_web_core::wire::Known;
use memrium_web_core::{Bookmark, Saved, Session, Visited};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

struct Both {
    root: PathBuf,
    desk: Desk,
    phone: Phone,
    talk: Talk,
    known: Known,
}

impl Drop for Both {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Both {
    fn new() -> Both {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!("memrium-web-both-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("desk")).unwrap();
        let desk = Desk::new(&root.join("desk"));
        let phone = Phone::open(&root.join("phone"));
        Both { desk, phone, talk: Talk::new("ab01", "Redmi"), known: Known::default(), root }
    }

    fn on(&self) {
        self.desk.set_on(true).unwrap();
        self.phone.set_sync(true);
    }

    /// Returns (calls made, pages new on the computer, pages new on the phone).
    fn sync(&mut self) -> (usize, Vec<String>, Vec<String>) {
        let (mut calls, mut there) = (0, Vec::new());
        let (phone, known) = (&self.phone, &mut self.known);
        let here = self
            .talk
            .sync(&self.desk, true, |bytes| {
                calls += 1;
                Ok::<_, String>(phone.answer("PC", known, &bytes).map(|a| {
                    there.extend(a.arrived.iter().map(|s| s.url.clone()));
                    a.bytes
                }))
            })
            .unwrap();
        (calls, here.into_iter().map(|s| s.url).collect(), there)
    }

    /// What the desktop browser does with its inbox.
    fn browser_takes(&self) -> Vec<String> {
        let web = self.root.join("desk");
        let mut opened = Vec::new();
        self.desk
            .take_inbox(|inbox| {
                let mut marks: Vec<Bookmark> = read(&web.join("bookmarks.json"));
                let mut history: Vec<Visited> = read(&web.join("history.json"));
                memrium_web_core::merge::bookmarks(&mut marks, &inbox.bookmarks);
                memrium_web_core::merge::history(&mut history, &inbox.history, self.desk.cleared());
                opened.extend(inbox.sends.iter().map(|s| s.url.clone()));
                write(&web.join("bookmarks.json"), &marks).is_ok() && write(&web.join("history.json"), &history).is_ok()
            })
            .unwrap();
        opened
    }

    fn desk_has(&self, marks: &[Bookmark], history: &[Visited], tabs: &[&str]) {
        let web = self.root.join("desk");
        write(&web.join("bookmarks.json"), &marks).unwrap();
        write(&web.join("history.json"), &history).unwrap();
        write(&web.join("session.json"), &Session { current: 0, tabs: tabs.iter().map(|u| Saved { url: u.to_string(), title: "T".into(), desk: None }).collect() }).unwrap();
    }

    fn desk_marks(&self) -> Vec<Bookmark> {
        read(&self.root.join("desk/bookmarks.json"))
    }

    fn desk_history(&self) -> Vec<Visited> {
        read(&self.root.join("desk/history.json"))
    }
}

fn page(url: &str, last: u64) -> Visited {
    Visited { url: url.into(), title: url.into(), last, visits: 1 }
}

#[test]
fn nothing_moves_unless_both_switches_are_on() {
    let mut b = Both::new();
    b.desk_has(&[], &[page("https://secret.example/", 5)], &["https://secret.example/"]);
    b.phone.visit("https://phone.example/");
    // computer off: the phone is not even asked
    b.phone.set_sync(true);
    assert_eq!(b.sync().0, 0);
    assert!(b.phone.history("secret", 10).is_empty());
    // phone off: it is asked once, with nothing of the computer's, and tells nothing
    b.desk.set_on(true).unwrap();
    b.phone.set_sync(false);
    let mut asked = Vec::new();
    b.talk.sync(&b.desk, true, |bytes| {
        asked.push(bytes);
        Ok::<_, String>(None)
    })
    .unwrap();
    assert!(asked.len() == 1 && memrium_web_core::wire::Message::decode(&asked[0]).unwrap().is_empty());
    assert_eq!(b.sync().0, 1);
    assert!(b.phone.history("secret", 10).is_empty());
    assert!(b.browser_takes().is_empty());
    assert_eq!(b.desk_history().len(), 1);
    assert!(b.desk.peers().is_empty());
    assert!(!b.phone.send("https://a.example/", ""));
    // both on
    b.phone.set_sync(true);
    b.sync();
    assert_eq!(b.phone.history("secret", 10).len(), 1);
    b.browser_takes();
    assert_eq!(b.desk_history().len(), 2);
}

#[test]
fn bookmarks_history_and_tabs_go_both_ways() {
    let mut b = Both::new();
    b.on();
    b.desk_has(&[Bookmark { url: "https://desk.example/".into(), title: "Desk".into(), changed: 10, removed: false }], &[page("https://desk.example/", 10), page("file:///home/me/x", 11)], &["https://desk.example/", "file:///home/me/x"]);
    b.phone.toggle_bookmark("https://phone.example/", "Phone");
    b.phone.visit("https://phone.example/");
    b.phone.keep_session(Session { current: 0, tabs: vec![Saved { url: "https://phone.example/".into(), title: "P".into(), desk: None }] });
    b.sync();
    // the phone has the computer's, but no local file of it
    assert!(b.phone.bookmarked("https://desk.example/"));
    assert_eq!(b.phone.history("", 10).len(), 2);
    let state: serde_json::Value = serde_json::from_str(&b.phone.call(r#"{"op":"sync"}"#)).unwrap();
    assert_eq!(state["computer"], "PC");
    assert_eq!(state["tabs"].as_array().unwrap().len(), 1);
    // the computer has the phone's, waiting for the browser and then taken
    assert_eq!(b.desk.peers()[0].tabs[0].url, "https://phone.example/");
    assert_eq!(b.desk.peers()[0].name, "Redmi");
    assert_eq!(b.desk_marks().len(), 1);
    b.browser_takes();
    assert_eq!(b.desk_marks().len(), 2);
    assert_eq!(b.desk_history().len(), 3);
    // removing on one side removes on the other, and a new connection (nothing remembered) does not bring it back
    assert!(!b.phone.toggle_bookmark("https://desk.example/", "Desk"));
    b.talk = Talk::new("ab01", "Redmi");
    b.known = Known::default();
    b.sync();
    b.browser_takes();
    assert!(b.desk_marks().iter().find(|m| m.url == "https://desk.example/").unwrap().removed);
    assert!(!b.phone.bookmarked("https://desk.example/"));
    // and nothing is left to take once both agree
    b.sync();
    assert!(!b.root.join("desk/sync/inbox.json").exists());
}

#[test]
fn clearing_history_is_local_and_final() {
    let mut b = Both::new();
    b.on();
    b.desk_has(&[], &[page("https://a.example/", 100)], &[]);
    b.sync();
    b.phone.clear_history();
    assert!(b.phone.history("", 10).is_empty());
    b.known = Known::default();
    b.talk = Talk::new("ab01", "Redmi");
    b.sync();
    // not taken back by the phone, and still on the computer
    assert!(b.phone.history("", 10).is_empty());
    b.browser_takes();
    assert_eq!(b.desk_history().len(), 1);
    // the same on the computer
    std::thread::sleep(std::time::Duration::from_millis(3));
    b.phone.visit("https://b.example/");
    std::thread::sleep(std::time::Duration::from_millis(3));
    b.desk.clear_history().unwrap();
    b.desk_has(&[], &[], &[]);
    b.known = Known::default();
    b.talk = Talk::new("ab01", "Redmi");
    b.sync();
    b.browser_takes();
    assert!(b.desk_history().is_empty());
    assert_eq!(b.phone.history("", 10).len(), 1);
}

#[test]
fn a_sent_tab_arrives_once_each_way() {
    let mut b = Both::new();
    b.on();
    assert!(b.phone.send("https://from-phone.example/", "P"));
    assert!(b.desk.send("https://from-desk.example/", "D", Some("ab01")));
    assert!(b.desk.send("https://for-another.example/", "O", Some("ff99")));
    assert!(!b.desk.send("file:///etc/passwd", "", None));
    let (_, here, there) = b.sync();
    assert_eq!(here, ["https://from-phone.example/"]);
    assert_eq!(there, ["https://from-desk.example/"]);
    // acknowledged both ways within the same sync
    assert_eq!(b.desk.waiting(), 1);
    assert_eq!(serde_json::from_str::<serde_json::Value>(&b.phone.call(r#"{"op":"sync"}"#)).unwrap()["waiting"], 0);
    assert_eq!(b.browser_takes(), ["https://from-phone.example/"]);
    assert_eq!(b.phone.take_arrived()[0].from, "PC");
    let (_, here, there) = b.sync();
    assert!(here.is_empty() && there.is_empty() && b.browser_takes().is_empty() && b.phone.take_arrived().is_empty());
}

#[test]
fn a_lost_answer_repeats_without_doubling() {
    let mut b = Both::new();
    b.on();
    b.phone.send("https://once.example/", "");
    b.desk.send("https://back.example/", "", None);
    b.phone.visit("https://seen.example/");
    // the phone gets the computer's page, but its answer never arrives
    let (phone, known) = (&b.phone, &mut b.known);
    let mut calls = 0;
    let lost = b.talk.sync(&b.desk, true, |bytes| {
        calls += 1;
        let answer = phone.answer("PC", known, &bytes).map(|a| a.bytes);
        if calls == 1 { Ok(answer) } else { Err("the cable came out") }
    });
    assert!(lost.is_err() && calls == 2);
    b.known = Known::default();
    let (_, here, there) = b.sync();
    // (the phone's page came with the answer that did arrive)
    assert!(here.is_empty(), "taken twice on the computer");
    assert!(there.is_empty(), "opened twice on the phone");
    assert_eq!(b.phone.take_arrived().len(), 1);
    assert_eq!(b.browser_takes().len(), 1);
    assert_eq!(b.desk_history().len(), 1);
    assert_eq!(b.desk.waiting(), 0);
}

#[test]
fn a_big_history_arrives_whole() {
    let mut b = Both::new();
    b.on();
    let long = "x".repeat(600);
    let many: Vec<Visited> = (0..3000).map(|i| page(&format!("https://a.example/{i}?{long}"), 1000 + i)).collect();
    b.desk_has(&[], &many, &[]);
    let (calls, ..) = b.sync();
    assert!(calls > 1);
    assert_eq!(b.phone.history("", 10000).len(), 3000);
}

#[test]
fn forgetting_a_phone_drops_its_things() {
    let mut b = Both::new();
    b.on();
    b.sync();
    b.desk.send("https://a.example/", "", Some("ab01"));
    assert_eq!(b.desk.peers().len(), 1);
    b.desk.forget("ab01").unwrap();
    b.desk.forget("../../etc").unwrap();
    assert!(b.desk.peers().is_empty() && b.desk.waiting() == 0);
}

#[test]
fn the_screens_questions() {
    let b = Both::new();
    b.phone.call(r#"{"op":"visit","url":"https://nixos.org/"}"#);
    b.phone.call(r#"{"op":"title","url":"https://nixos.org/","title":"NixOS"}"#);
    assert_eq!(b.phone.call(r#"{"op":"toggle","url":"https://nixos.org/","title":"NixOS"}"#), "true");
    let s: serde_json::Value = serde_json::from_str(&b.phone.call(r#"{"op":"suggest","typed":"nix","n":5}"#)).unwrap();
    assert_eq!(s[0]["bookmark"], true);
    assert_eq!(b.phone.call(r#"{"op":"address","typed":"nixos.org","search":"duckduckgo"}"#), "\"https://nixos.org\"");
    assert_eq!(b.phone.call("not json"), "null");
    b.phone.flush();
    let again = Phone::open(&b.root.join("phone"));
    assert_eq!(again.history("nix", 5)[0].title, "NixOS");
    assert_eq!(again.offered(8)[0].1, "NixOS");
}

#[test]
fn waiting_for_a_change() {
    let b = Both::new();
    let n = b.phone.changes();
    let short = std::time::Duration::from_millis(20);
    assert_eq!(b.phone.wait_change(n, short, short), None);
    b.phone.visit("https://a.example/");
    assert_eq!(b.phone.wait_change(n, short, short), Some(n + 1));
}

#[test]
fn followers_hear_of_changes_only_while_sync_is_on() {
    let b = Both::new();
    let short = std::time::Duration::from_millis(20);
    let mut heard = Vec::new();
    b.phone.follow(short, short, |news| {
        heard.push(news);
        match heard.len() {
            1 => b.phone.visit("https://a.example/"),
            2 => b.phone.set_sync(true),
            _ => {}
        }
        heard.len() < 4
    });
    assert_eq!(heard, [false, false, true, false]);
}
