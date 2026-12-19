use super::*;
use catalog::{Cat, Set};
use chebrium::canvas::Canvas;
use chebrium::soft::{Gfx, SoftDraw};
use chebrium::style::Style;
use chebrium::ui::State;

const SEARCH_JSON: &str = r#"{
 "legacyPackages.x86_64-linux.firefox":{"description":"Web browser built from Firefox source tree","pname":"firefox","version":"151.0.2"},
 "legacyPackages.x86_64-linux.firefox-esr":{"description":"Web browser built from Firefox Extended Support Release source tree","pname":"firefox-esr","version":"140.4.0esr"},
 "legacyPackages.x86_64-linux.gimp":{"description":"GNU Image Manipulation Program","pname":"gimp","version":"2.10.38"},
 "legacyPackages.x86_64-linux.AMB-plugins":{"description":"Set of ambisonics ladspa plugins","pname":"AMB-plugins","version":"0.8.1"},
 "legacyPackages.x86_64-linux.python312Packages.requests":{"description":"HTTP library for Python","pname":"requests","version":"2.32.5"},
 "legacyPackages.x86_64-linux.python313Packages.requests":{"description":"HTTP library for Python","pname":"requests","version":"2.32.5"},
 "legacyPackages.x86_64-linux.perl538Packages.TestExit":{"description":"Test exit codes","pname":"perl5.38.2-Test-Exit","version":"0.11"},
 "legacyPackages.x86_64-linux.perlPackages.TestExit":{"description":"Test exit codes","pname":"perl5.40.0-Test-Exit","version":"0.11"},
 "legacyPackages.x86_64-linux.tests.hello":{"description":"","pname":"hello-test","version":"1"},
 "legacyPackages.x86_64-linux.noto-fonts":{"pname":"noto-fonts","version":"2025.09.01"}
}"#;

#[test]
fn the_search_answer_is_read_and_repeated_sets_are_left_out() {
    let (pkgs, system) = catalog::parse_search(SEARCH_JSON.as_bytes()).unwrap();
    assert_eq!(system, "x86_64-linux");
    let attrs: Vec<&str> = pkgs.iter().map(|p| &*p.attr).collect();
    // programs first (by name, case aside), then the sets; python312 and perl538 repeat others, tests are not packages
    assert_eq!(attrs, ["AMB-plugins", "firefox", "firefox-esr", "gimp", "noto-fonts", "python313Packages.requests", "perlPackages.TestExit"]);
    let req = pkgs.iter().find(|p| p.name() == "requests").unwrap();
    assert_eq!((req.prefix(), req.set, &*req.version), ("python313Packages", Set::Python, "2.32.5"));
    let noto = pkgs.iter().find(|p| p.name() == "noto-fonts").unwrap();
    assert_eq!((&*noto.desc, noto.cat), ("", Cat::Fonts));
    assert_eq!(pkgs.iter().find(|p| p.name() == "gimp").unwrap().cat, Cat::Graphics);
    assert_eq!(pkgs.iter().find(|p| p.name() == "firefox").unwrap().cat, Cat::Internet);
}

#[test]
fn categories_are_guessed_from_words() {
    assert_eq!(catalog::guess_cat("supertuxkart", "Free 3D kart racing game"), Cat::Games);
    assert_eq!(catalog::guess_cat("vlc", "Cross-platform media player and streaming server"), Cat::Multimedia);
    assert_eq!(catalog::guess_cat("htop", "Interactive process viewer"), Cat::System);
    assert_eq!(catalog::guess_cat("libreoffice", "Comprehensive, professional-quality productivity suite, a variant of openoffice.org"), Cat::Office);
    assert_eq!(catalog::guess_cat("ripgrep", "Utility that combines the usability of The Silver Searcher with the raw speed of grep"), Cat::System);
    // a word inside another word does not count: "endgame" is no game
    assert_eq!(catalog::guess_cat("x", "Tablebase for chess endgames"), Cat::Games);
    assert_eq!(catalog::guess_cat("x", "Something about sendgame"), Cat::Other);
}

fn sample() -> Vec<Pkg> {
    let list = [
        ("firefox", "firefox", "151.0.2", "Web browser built from Firefox source tree"),
        ("firefox-esr", "firefox-esr", "140.4.0esr", "Web browser built from Firefox Extended Support Release source tree"),
        ("firefoxpwa", "firefoxpwa", "2.15.0", "Tool to install, manage and use Progressive Web Apps in Mozilla Firefox"),
        ("librewolf", "librewolf", "143.0", "Fork of Firefox, focused on privacy, security and freedom"),
        ("python313Packages.firefox-tools", "firefox-tools", "1.0", "Helpers"),
        ("gimp", "gimp", "2.10.38", "GNU Image Manipulation Program"),
        ("inkscape", "inkscape", "1.4.2", "Vector graphics editor"),
        ("vlc", "vlc", "3.0.21", "Cross-platform media player and streaming server"),
        ("blender", "blender", "4.5.3", "3D Creation/Animation/Publishing System"),
        ("git", "git", "2.51.0", "Distributed version control system"),
        ("neovim", "neovim", "0.11.4", "Vim text editor fork focused on extensibility and agility"),
        ("htop", "htop", "3.4.1", "Interactive process viewer"),
        ("supertuxkart", "supertuxkart", "1.4", "Free 3D kart racing game"),
        ("libreoffice", "libreoffice", "25.2.6.2", "Comprehensive, professional-quality productivity suite"),
        ("telegram-desktop", "telegram-desktop", "6.1.3", "Telegram Desktop messaging app"),
        ("obs-studio", "obs-studio", "31.1.2", "Free and open source software for video recording and live streaming"),
        ("krita", "krita", "5.2.11", "Free and open source painting application"),
        ("thunderbird", "thunderbird", "140.4.0esr", "Full-featured e-mail client"),
        ("noto-fonts", "noto-fonts", "2025.09.01", "Beautiful and free fonts for many languages"),
        ("python313Packages.requests", "requests", "2.32.5", "HTTP library for Python"),
        ("haskellPackages.pandoc", "pandoc", "3.7.0.2", "Conversion between markup formats"),
        ("kdePackages.dolphin", "dolphin", "25.08.3", "KDE file manager"),
    ];
    catalog::tidy(list.iter().map(|(a, p, v, d)| Pkg::new(a, p, v, d)).collect())
}

fn names(pkgs: &[Pkg], ids: &[u32]) -> Vec<String> {
    ids.iter().map(|&i| pkgs[i as usize].attr.to_string()).collect()
}

#[test]
fn the_search_puts_the_very_name_first_then_names_that_start_with_it() {
    let pkgs = sample();
    let hits = names(&pkgs, &catalog::filter(&pkgs, View::All, "Firefox", None));
    assert_eq!(hits[0], "firefox", "{hits:?}");
    // shorter names first among those that start with it
    assert_eq!(&hits[1..3], ["firefoxpwa", "firefox-esr"]);
    // then the set's package whose name holds it, then those that only mention it
    assert_eq!(hits[3], "python313Packages.firefox-tools");
    assert!(hits[4..].contains(&"librewolf".to_string()));
    // several words: each somewhere
    let hits = names(&pkgs, &catalog::filter(&pkgs, View::All, "open source video", None));
    assert_eq!(hits, ["obs-studio"]);
    // a view narrows it
    let hits = names(&pkgs, &catalog::filter(&pkgs, View::Set(Set::Python), "", None));
    assert_eq!(hits, ["python313Packages.firefox-tools", "python313Packages.requests"]);
    assert!(catalog::filter(&pkgs, View::All, "zzzz-nothing", None).is_empty());
}

#[test]
fn a_query_that_grows_gives_the_same_answer_as_a_new_search() {
    let pkgs = sample();
    let first = catalog::filter(&pkgs, View::All, "fi", None);
    let grown = catalog::filter(&pkgs, View::All, "fire", Some(&first));
    assert_eq!(grown, catalog::filter(&pkgs, View::All, "fire", None));
    let mut app = PackagesApp::new();
    app.set_catalog(sample(), "x86_64-linux".into());
    app.query = "f".into();
    app.refilter();
    app.query = "fir".into();
    app.refilter();
    assert_eq!(app.pkgs[app.shown[0] as usize].attr.as_ref(), "firefox");
    assert_eq!(app.sel, Some(app.shown[0]), "the best match is selected");
}

#[test]
fn installed_packages_are_found_by_name_and_version() {
    let paths = [
        "/nix/store/005a5bl13pwc9y2zz6ysbpw00k9chzvp-firefox-151.0.2",
        "/nix/store/6s5jp0cchd4jjq474xkfymj18l6i5x95-git-2.51.0",
        "/nix/store/rginv55cfrv197ssnc3bckqml1kd75d3-htop-3.3.0",
        "/nix/store/rginv55cfrv197ssnc3bckqml1kd75d3-dolphin-25.08.3",
        "not a store path",
    ];
    let i = Installed::from_paths(paths.iter().copied());
    let mut pkgs = sample();
    i.mark(&mut pkgs);
    let on: Vec<&str> = pkgs.iter().filter(|p| p.installed).map(|p| &*p.attr).collect();
    // htop of another version still counts (a program by its name); dolphin by name and version
    assert_eq!(on, ["firefox", "git", "htop", "kdePackages.dolphin"]);
}

#[test]
fn the_cache_keeps_the_list() {
    let dir = std::env::temp_dir().join(format!("memrium-packages-cache-{}", std::process::id()));
    let path = dir.join("packages.json");
    let pkgs = sample();
    catalog::write_cache(&path, &pkgs, "/nix/store/x-source", "x86_64-linux", 1234).unwrap();
    let back = catalog::read_cache(&path).unwrap();
    assert_eq!((back.time, back.source.as_str(), back.system.as_str()), (1234, "/nix/store/x-source", "x86_64-linux"));
    assert_eq!(back.pkgs.len(), pkgs.len());
    assert!(back.pkgs.iter().zip(&pkgs).all(|(a, b)| a.attr == b.attr && a.desc == b.desc && a.version == b.version));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn details_and_installables() {
    let m: Meta = serde_json::from_str(r#"{"homepage":"http://www.mozilla.com/en-US/firefox/","license":["MPL-2.0"],"free":true,"mainProgram":"firefox","long":null,"broken":false,"position":"/nix/store/cckbw1nrhmgbagsdbv976fb5wm3ssqcb-source/pkgs/applications/networking/browsers/firefox/packages/firefox.nix:22"}"#).unwrap();
    assert_eq!(m.main_program.as_deref(), Some("firefox"));
    assert_eq!(m.source_file().as_deref(), Some("pkgs/applications/networking/browsers/firefox/packages/firefox.nix"));
    assert_eq!(source::installable("x86_64-linux", "python313Packages.requests"), "nixpkgs#legacyPackages.x86_64-linux.python313Packages.requests");
    assert_eq!(source::installable("x86_64-linux", "gtk+3"), "nixpkgs#legacyPackages.x86_64-linux.\"gtk+3\"");
    let c = icons::candidates("telegram-desktop", "telegram-desktop", Some("Telegram"));
    assert!(c.contains(&"telegram".to_string()) && c.contains(&"Telegram".to_string()) && c.contains(&"org.gnome.Telegram-desktop".to_string()));
}

/// The search over a list as big as nixpkgs' is quick enough to run as the letters are typed.
#[test]
fn searching_a_hundred_thousand_packages_is_quick() {
    let words = ["tool", "library", "for", "the", "fast", "simple", "web", "image", "audio", "client", "server", "python", "bindings", "game"];
    let pkgs: Vec<Pkg> = (0..100_000u32)
        .map(|i| {
            let d: Vec<&str> = (0..8).map(|k| words[((i * 7 + k * 13) as usize) % words.len()]).collect();
            let attr = if i % 3 == 0 { format!("python313Packages.pkg{i}") } else { format!("pkg-{i}-x") };
            Pkg::new(&attr, &attr, "1.0", &d.join(" "))
        })
        .collect();
    let pkgs = catalog::tidy(pkgs);
    let t = Instant::now();
    let all = catalog::filter(&pkgs, View::All, "g", None);
    let first = t.elapsed();
    let t = Instant::now();
    let grown = catalog::filter(&pkgs, View::All, "ga", Some(&all));
    let second = t.elapsed();
    let t = Instant::now();
    let fresh = catalog::filter(&pkgs, View::All, "image audio", None);
    let words2 = t.elapsed();
    eprintln!("100k: 'g' {first:?} ({} hits), 'ga' within {second:?} ({} hits), 'image audio' {words2:?} ({} hits)", all.len(), grown.len(), fresh.len());
    assert!(first.as_millis() < 120 && second.as_millis() < 120 && words2.as_millis() < 120);
}

// ------------------------------------------------------------------------------------------------ drawn

const W: usize = 1120;
const H: usize = 720;

/// The program drawn without a window, fed with keys and a pointer the way the runtime does it.
struct Rig {
    app: PackagesApp,
    state: State,
    gfx: Gfx,
    host: Host,
    dark: bool,
    last: Vec<u8>,
    /// device pixels per logical pixel of the picture made (screenshots at HiDPI)
    scale: f32,
}

impl Rig {
    fn new(dark: bool, icons: bool) -> Rig {
        let mut app = PackagesApp::new();
        if icons {
            app.icons.start_now();
        } else {
            app.icons.sync = true;
        }
        let paths = ["/nix/store/005a5bl13pwc9y2zz6ysbpw00k9chzvp-firefox-151.0.2", "/nix/store/6s5jp0cchd4jjq474xkfymj18l6i5x95-git-2.51.0", "/nix/store/rginv55cfrv197ssnc3bckqml1kd75d3-htop-3.4.1", "/nix/store/1lr0hms368lx05nl0jw302lqka3ywqmx-telegram-desktop-6.1.3"];
        app.set_installed(Installed::from_paths(paths.iter().copied()));
        app.set_catalog(sample(), "x86_64-linux".into());
        app.status = Status::Ready;
        app.metas.insert(
            "firefox".into(),
            Ok(Meta {
                homepage: Some("http://www.mozilla.com/en-US/firefox/".into()),
                license: vec!["MPL-2.0".into()],
                free: true,
                main_program: Some("firefox".into()),
                long: None,
                broken: false,
                position: Some("/nix/store/cckbw1nrhmgbagsdbv976fb5wm3ssqcb-source/pkgs/applications/networking/browsers/firefox/packages/firefox.nix:22".into()),
            }),
        );
        let mut r = Rig { app, state: State::default(), gfx: Gfx::new(), host: Host::default(), dark, last: Vec::new(), scale: 1.0 };
        r.host.appearance.dark = dark;
        r.frame();
        r
    }

    /// The desktop behind the window: a wallpaper under the theme's glass (what the shell would frost).
    fn backdrop(&self) -> Vec<u8> {
        let (bg, a) = if self.dark { ([0.10, 0.13, 0.20], 0.78) } else { ([0.97, 0.98, 1.0], 0.82) };
        let (pw, ph) = ((W as f32 * self.scale) as usize, (H as f32 * self.scale) as usize);
        let mut buf = vec![0u8; pw * ph * 4];
        for y in 0..ph {
            for x in 0..pw {
                let (u, v) = (x as f32 / pw as f32, y as f32 / ph as f32);
                let wall = if self.dark { [0.10 + 0.25 * u, 0.12 + 0.10 * v, 0.30 + 0.25 * (1.0 - u)] } else { [0.45 + 0.4 * u, 0.55 + 0.25 * v, 0.95 - 0.3 * u] };
                // (dithered: the 8-bit steps of a gradient per axis would show as a grid of boxes)
                let noise = (((x * 7919 + y * 104_729) % 97) as f32 / 97.0 - 0.5) / 255.0 * 2.0;
                let px = [0, 1, 2].map(|k| ((wall[k] * (1.0 - a) + bg[k] * a + noise) * 255.0).clamp(0.0, 255.0) as u8);
                let o = (y * pw + x) * 4;
                buf[o] = px[2];
                buf[o + 1] = px[1];
                buf[o + 2] = px[0];
                buf[o + 3] = 255;
            }
        }
        buf
    }

    fn frame(&mut self) {
        let mut buf = self.backdrop();
        {
            let mut canvas = Canvas::new(&mut buf, (W as f32 * self.scale) as usize, (H as f32 * self.scale) as usize);
            let mut painter = SoftDraw::new(&mut canvas, &mut self.gfx).scaled(self.scale);
            let dt = self.state.begin_frame();
            let mut ui = Ui::new(&mut painter, &mut self.state, Style::new(self.dark, [0.23, 0.55, 1.0]), dt);
            self.app.draw(&mut ui, [W as f32, H as f32], &mut self.host);
            let seen = ui.edit_seen;
            self.state.end_frame(seen);
        }
        self.last = buf;
    }

    /// A few frames, so springs and eased washes settle.
    fn settle(&mut self) {
        for _ in 0..40 {
            self.frame();
        }
    }

    fn save(&self, path: &str) {
        let mut rgba = self.last.clone();
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        image::save_buffer(path, &rgba, (W as f32 * self.scale) as u32, (H as f32 * self.scale) as u32, image::ColorType::Rgba8).unwrap();
    }

    fn click(&mut self, p: [f32; 2]) {
        self.state.pointer_move(p);
        self.frame();
        self.state.pointer_down(p);
        self.frame();
        self.state.pointer_up();
        self.frame();
    }

    /// A key the way the runtime hands it over: raw first, then the field being edited, then `App::key`.
    fn key(&mut self, keysym: Keysym, text: &str, ctrl: bool) {
        let event = KeyEvent { time: 0, raw_code: 0, keysym, utf8: if text.is_empty() { None } else { Some(text.to_string()) } };
        let mods = Modifiers { ctrl, ..Modifiers::default() };
        if !self.app.raw_key(&event, &mods, 0, &mut self.host) {
            let km = KeyMods { ctrl, alt: false, shift: false };
            let key = match keysym {
                Keysym::Return => Some(Key::Enter),
                Keysym::Escape => Some(Key::Esc),
                Keysym::BackSpace => Some(Key::Backspace),
                _ => text.chars().next().map(Key::Char),
            };
            if let Some(k) = key {
                if !self.state.key(k, km) {
                    self.app.key(k, km, &mut self.host);
                }
            }
        }
        self.frame();
    }
}

/// The screenshots (with `TMP_SHOT=/path/name.png`: that file in light, `name-dark.png`, `name-search.png`,
/// `name-loading.png`).
#[test]
fn the_window_draws_in_light_and_dark() {
    let shot = std::env::var("TMP_SHOT").ok();
    let with = |suffix: &str| shot.as_ref().map(|s| s.replace(".png", &format!("{suffix}.png")));
    for dark in [false, true] {
        let mut rig = Rig::new(dark, shot.is_some());
        rig.settle();
        assert!(!rig.app.rows.is_empty(), "rows are drawn");
        // firefox is selected (programs come first, by name: blender, dolphin is a set, firefox...)
        let at = rig.app.rows.iter().find(|(i, _)| rig.app.pkgs[*i as usize].name() == "firefox").map(|(_, r)| *r).unwrap();
        rig.click([at[0] + 100.0, at[1] + 20.0]);
        rig.settle();
        assert_eq!(rig.app.selected().unwrap().name(), "firefox");
        if let Some(p) = with(if dark { "-dark" } else { "" }) {
            rig.save(&p);
        }
    }
    // a search typed from the list
    let mut rig = Rig::new(false, shot.is_some());
    for c in "fire".chars() {
        rig.key(Keysym::from_char(c), &c.to_string(), false);
    }
    rig.settle();
    assert_eq!(rig.app.query, "fire");
    assert_eq!(rig.app.selected().unwrap().name(), "firefox");
    if let Some(p) = with("-search") {
        rig.save(&p);
    }
    // the first start: nothing cached, nix is reading
    let mut rig = Rig::new(true, false);
    rig.app.pkgs.clear();
    rig.app.shown.clear();
    rig.app.sel = None;
    rig.app.status = Status::Evaluating { since: Instant::now(), at: "haskellPackages.pandoc".into() };
    rig.settle();
    if let Some(p) = with("-loading") {
        rig.save(&p);
    }
}

#[test]
fn keys_move_search_and_copy() {
    let mut rig = Rig::new(false, false);
    let first = rig.app.sel;
    rig.key(Keysym::Down, "", false);
    assert_ne!(rig.app.sel, first);
    assert_eq!(rig.app.cursor(), Some(1));
    rig.key(Keysym::Up, "", false);
    assert_eq!(rig.app.cursor(), Some(0));
    // Enter copies the line to try it
    rig.key(Keysym::Return, "", false);
    let attr = rig.app.selected().unwrap().attr.to_string();
    assert_eq!(rig.host.copy.take(), Some(format!("nix-shell -p {attr}")));
    // typing searches; the arrows still move the list while the field has the keyboard
    rig.key(Keysym::v, "v", false);
    rig.key(Keysym::l, "l", false);
    assert_eq!(rig.app.query, "vl");
    assert!(rig.app.editing);
    assert_eq!(rig.app.selected().unwrap().name(), "vlc");
    // Esc leaves the field, a second Esc clears the search
    rig.key(Keysym::Escape, "", false);
    assert!(!rig.app.editing);
    assert_eq!(rig.app.query, "vl");
    rig.key(Keysym::Escape, "", false);
    assert_eq!(rig.app.query, "");
    assert_eq!(rig.app.selected().unwrap().name(), "vlc", "the selection stays");
    // Ctrl+F puts the keyboard into the field
    rig.key(Keysym::f, "f", true);
    assert!(rig.app.editing);
    // the sidebar narrows the list
    let installed = rig.app.side_rows.iter().find(|(v, _)| *v == View::Installed).map(|(_, r)| *r).unwrap();
    rig.click([installed[0] + 40.0, installed[1] + 10.0]);
    assert_eq!(rig.app.view, View::Installed);
    let shown: Vec<&str> = rig.app.shown.iter().map(|&i| rig.app.pkgs[i as usize].name()).collect();
    assert_eq!(shown, ["firefox", "git", "htop", "telegram-desktop"]);
}

/// The real answer of `nix search nixpkgs ^ --json` saved to a file: `PKG_JSON=/path cargo test ... real_list -- --ignored`.
#[test]
#[ignore]
fn real_list() {
    let Ok(path) = std::env::var("PKG_JSON") else { return };
    let t = Instant::now();
    let (pkgs, system) = catalog::parse_search(std::fs::File::open(path).unwrap()).unwrap();
    eprintln!("parsed {} packages for {system} in {:?}", pkgs.len(), t.elapsed());
    let counts = catalog::counts(&pkgs);
    let mut c: Vec<_> = counts.iter().map(|(v, n)| (format!("{v:?}"), *n)).collect();
    c.sort();
    eprintln!("{c:?}");
    let mut app = PackagesApp::new();
    let t = Instant::now();
    app.set_installed(Installed::read());
    eprintln!("installed read in {:?}", t.elapsed());
    app.set_catalog(pkgs, system);
    eprintln!("installed: {}", app.pkgs.iter().filter(|p| p.installed).count());
    for q in ["f", "fi", "fir", "fire", "firefox", "video editor", "python"] {
        let t = Instant::now();
        app.query = q.into();
        app.refilter();
        let top: Vec<&str> = app.shown.iter().take(6).map(|&i| &*app.pkgs[i as usize].attr).collect();
        eprintln!("{q:>14}: {:>6} in {:>9.2?}  {top:?}", app.shown.len(), t.elapsed());
    }
    let t = Instant::now();
    let dir = std::env::temp_dir().join(format!("memrium-packages-real-{}", std::process::id()));
    catalog::write_cache(&dir.join("p.json"), &app.pkgs, "x", "x86_64-linux", 1).unwrap();
    let size = std::fs::metadata(dir.join("p.json")).unwrap().len();
    let w = t.elapsed();
    let t = Instant::now();
    let back = catalog::read_cache(&dir.join("p.json")).unwrap();
    eprintln!("cache: {size} bytes, written in {w:?}, read in {:?} ({} packages)", t.elapsed(), back.pkgs.len());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Runs the real `nix search` (needs nix and the system's nixpkgs): `cargo test ... real_nix -- --ignored`.
#[test]
#[ignore]
fn real_nix() {
    let t = Instant::now();
    let n = std::cell::Cell::new(0usize);
    let r = source::search_nixpkgs(&|a| {
        n.set(n.get() + 1);
        if n.get() % 20 == 0 {
            eprintln!("{:>6.1?} {a}", t.elapsed());
        }
    });
    let (pkgs, system) = r.unwrap();
    eprintln!("{} packages for {system} in {:?} ({} progress notes)", pkgs.len(), t.elapsed(), n.get());
    let t = Instant::now();
    let m = source::meta(&system, "firefox").unwrap();
    eprintln!("meta in {:?}: {m:?}", t.elapsed());
    assert!(pkgs.len() > 50_000);
}

/// With the real cache and icon theme: how many programs look graphical, and a few of them (`-- --ignored gui_guess --nocapture`).
#[test]
#[ignore]
fn gui_guess() {
    let c = catalog::read_cache(&catalog::cache_path()).expect("a cache");
    let t = std::time::Instant::now();
    let mut icons = crate::icons::Icons::new();
    icons.start_now();
    let hints = icons.gui_hints().expect("hints");
    println!("hints in {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let gui: Vec<&str> = c.pkgs.iter().filter(|p| crate::icons::is_gui(&hints, p.name(), &p.pname, &p.desc, p.set)).map(|p| p.name()).collect();
    println!("{} of {} look graphical, in {:?}", gui.len(), c.pkgs.len(), t.elapsed());
    for n in ["obs-studio", "firefox", "gimp", "git", "htop", "ffmpeg", "python3", "vlc", "krita", "curl", "telegram-desktop", "steam"] {
        println!("{n}: {}", gui.contains(&n));
    }
}

#[test]
fn each_kind_of_package_goes_into_the_configuration_its_own_way() {
    let modules: std::collections::HashSet<String> = ["obs-studio", "steam"].iter().map(|s| s.to_string()).collect();
    let line = |attr: &str| catalog::config_line(&Pkg::new(attr, "x", "1", ""), &modules);
    assert_eq!(line("obs-studio-plugins.obs-vaapi"), "programs.obs-studio.plugins = with pkgs.obs-studio-plugins; [ obs-vaapi ];");
    assert_eq!(line("obs-studio"), "programs.obs-studio.enable = true;");
    assert_eq!(line("python313Packages.requests"), "environment.systemPackages = [ (pkgs.python313.withPackages (ps: [ ps.requests ])) ];");
    assert_eq!(line("htop"), "environment.systemPackages = [ pkgs.htop ];");
    // a wrapped program and what it wraps count as installed
    let i = catalog::Installed::from_paths(["/nix/store/vc6x0kxg54vxbcdkb7cla0bi5gk4sd4n-wrapped-obs-studio-32.0.1", "/nix/store/adjd92rdhdzw0bm8si475rjfri14s9m2-obs-vaapi-0.4.2"].into_iter());
    let mut pkgs = vec![Pkg::new("obs-studio", "obs-studio", "32.0.1", ""), Pkg::new("obs-studio-plugins.obs-vaapi", "obs-vaapi", "0.4.2", "")];
    i.mark(&mut pkgs);
    assert!(pkgs[0].installed && pkgs[1].installed);
    assert!(catalog::is_wrapper("/nix/store/vc6x0kxg54vxbcdkb7cla0bi5gk4sd4n-wrapped-obs-studio-32.0.1"));
}

/// OBS with its plugins: the badge in the list, the button in the card, the plugins with the installed ones ticked
/// and the line made from them (`TMP_SHOT=/path/name.png` gives `name-plugins*.png`).
#[test]
fn a_program_shows_its_plugins() {
    let shot = std::env::var("TMP_SHOT").ok();
    let with = |suffix: &str| shot.as_ref().map(|s| s.replace(".png", &format!("{suffix}.png")));
    let mut rig = Rig::new(false, shot.is_some());
    let mut pkgs = sample();
    pkgs.push(Pkg::new("obs-studio", "obs-studio", "32.0.1", "Free and open source software for video recording and live streaming"));
    for (n, d) in [("obs-vaapi", "OBS Studio VAAPI support via GStreamer"), ("obs-pipewire-audio-capture", "Audio device and application capture for OBS Studio using PipeWire"), ("obs-backgroundremoval", "OBS plugin to replace the background in portrait images and video"), ("obs-move-transition", "Plugin for OBS Studio to move source to a new position during scene transition")] {
        pkgs.push(Pkg::new(&format!("obs-studio-plugins.{n}"), n, "1.0", d));
    }
    let pkgs = catalog::tidy(pkgs);
    rig.app.set_installed(Installed::from_paths(["/nix/store/vc6x0kxg54vxbcdkb7cla0bi5gk4sd4n-wrapped-obs-studio-32.0.1", "/nix/store/adjd92rdhdzw0bm8si475rjfri14s9m2-obs-vaapi-1.0"].into_iter()));
    rig.app.set_catalog(pkgs, "x86_64-linux".into());
    let obs = rig.app.pkgs.iter().position(|p| &*p.attr == "obs-studio").unwrap() as u32;
    assert_eq!(rig.app.plugin_map.get(&obs).map(Vec::len), Some(4));
    rig.app.query = "obs".into();
    rig.app.refilter();
    rig.app.sel = Some(obs);
    rig.settle();
    if let Some(p) = with("-plugins-card") {
        rig.save(&p);
    }
    rig.app.toggle_plugins();
    rig.settle();
    assert_eq!(rig.app.plugins_line(obs).as_deref(), Some("programs.obs-studio.plugins = with pkgs.obs-studio-plugins; [ obs-vaapi ];"));
    let bg = rig.app.pkgs.iter().position(|p| p.name() == "obs-backgroundremoval").unwrap() as u32;
    rig.app.picked.push(bg);
    rig.settle();
    assert_eq!(rig.app.plugins_line(obs).as_deref(), Some("programs.obs-studio.plugins = with pkgs.obs-studio-plugins; [ obs-backgroundremoval obs-vaapi ];"));
    if let Some(p) = with("-plugins") {
        rig.save(&p);
    }
}

/// With the real Flathub catalogue and one real screenshot (`-- --ignored real_flathub --nocapture`, TMP_SHOT for the
/// picture of OBS's card).
#[test]
#[ignore]
fn real_flathub() {
    let _ = std::fs::remove_file(std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".cache/memrium/flathub.json"));
    let t = Instant::now();
    let apps = crate::flathub::load();
    println!("{} apps read in {:?}", apps.len(), t.elapsed());
    let t = Instant::now();
    let again = crate::flathub::load();
    println!("from the cache in {:?} ({} apps)", t.elapsed(), again.len());
    let m = crate::flathub::Matcher::new(&apps);
    for n in ["obs-studio", "firefox", "gimp", "krita", "telegram-desktop", "vlc", "steam", "inkscape", "blender", "htop"] {
        println!("{n} -> {:?}", m.find(n, n).map(|i| apps[i].id.clone()));
    }
    let mut rig = Rig::new(false, true);
    rig.app.handle(crate::source::Msg::Flathub(apps, Default::default()));
    let obs = rig.app.pkgs.iter().position(|p| &*p.attr == "obs-studio").unwrap() as u32;
    rig.app.sel = Some(obs);
    let t = Instant::now();
    while t.elapsed() < std::time::Duration::from_secs(30) {
        rig.frame();
        let a = rig.app.flat_app(&rig.app.pkgs[obs as usize]).cloned().unwrap();
        if !rig.app.shots.waiting(&a.shots[0].0) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    rig.settle();
    if let Ok(p) = std::env::var("TMP_SHOT") {
        rig.save(&p.replace(".png", "-flathub-nix.png"));
    }
    // OBS is one entry: no separate Flathub one, its card turns to the Flathub side
    assert!(rig.app.pkgs[obs as usize].linked);
    assert!(!rig.app.pkgs.iter().any(|p| &*p.pname == "com.obsproject.Studio" && p.set == Set::Flathub));
    rig.app.use_flat = true;
    rig.settle();
    std::thread::sleep(std::time::Duration::from_millis(300));
    rig.settle();
    if let Ok(p) = std::env::var("TMP_SHOT") {
        rig.save(&p.replace(".png", "-flathub-app.png"));
    }
}

/// The installed fonts of this machine drawn in themselves (`-- --ignored real_fonts --nocapture`, TMP_SHOT for the
/// list and a card).
#[test]
#[ignore]
fn real_fonts() {
    let (tx, rx) = std::sync::mpsc::channel();
    crate::fonts::installed(tx, None);
    let mut keys = Vec::new();
    while let Ok(m) = rx.recv_timeout(std::time::Duration::from_secs(20)) {
        if let crate::source::Msg::FontReady(k, r) = m {
            println!("{k}: {r:?}");
            keys.push(k);
        }
    }
    let Some(c) = catalog::read_cache(&catalog::cache_path()) else { return };
    let mut rig = Rig::new(true, true);
    rig.app.set_catalog(c.pkgs, c.system);
    rig.app.set_installed(Installed::read());
    rig.app.view = View::Cat(Cat::Fonts);
    rig.app.query = "nerd fira".into();
    rig.app.answered = None;
    rig.app.refilter();
    let fira = rig.app.pkgs.iter().position(|p| &*p.attr == "nerd-fonts.fira-code").map(|i| i as u32);
    rig.app.sel = fira.or(rig.app.shown.first().copied());
    rig.settle();
    let fonts: Vec<String> = rig.app.pkgs.iter().filter(|p| p.cat == Cat::Fonts).take(5).map(|p| p.attr.to_string()).collect();
    println!("fonts: {} e.g. {fonts:?}", rig.app.pkgs.iter().filter(|p| p.cat == Cat::Fonts).count());
    for n in ["fontforge", "font-manager", "freetype", "noto-fonts", "fira-code"] {
        if let Some(p) = rig.app.pkgs.iter().find(|p| &*p.attr == n) {
            println!("{n}: {:?}", p.cat);
        }
    }
    if let Ok(p) = std::env::var("TMP_SHOT") {
        rig.save(&p.replace(".png", "-fonts.png"));
    }
}

/// A README in the card of a program whose homepage is on GitHub (`TMP_SHOT=/path/name.png` gives that file and
/// `name-dark.png`, drawn at `TMP_SCALE`, 2.5 by default).
#[test]
fn the_readme_opens_in_the_card() {
    const README: &str = "# Tool\n\n> [!TIP]\n> Press **Space** to pause.\n\nA small tool, see [the docs](https://tool.example/docs) or jump to [Install](#install).\n\n- [x] fast\n- [ ] finished\n\n| Key | Does |\n|:--|--:|\n| `q` | quit |\n| `p` | pause |\n\n## Install\n\n```sh\nnix run github:acme/tool\n```\n";
    let shot = std::env::var("TMP_SHOT").ok();
    let scale: f32 = std::env::var("TMP_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(2.5);
    for dark in [false, true] {
        let mut rig = Rig::new(dark, false);
        rig.app.metas.insert("firefox".into(), Ok(Meta { homepage: Some("https://github.com/acme/tool".into()), license: vec!["MIT".into()], free: true, main_program: Some("tool".into()), long: None, broken: false, position: None }));
        rig.settle();
        let at = rig.app.rows.iter().find(|(i, _)| rig.app.pkgs[*i as usize].name() == "firefox").map(|(_, r)| *r).unwrap();
        rig.click([at[0] + 100.0, at[1] + 20.0]);
        rig.settle();
        // nothing is fetched until the row is pressed: it is drawn closed
        assert!(rig.app.readmes.states.is_empty() && rig.app.readmes.open.is_empty());
        // (the README arrives as the fetch would bring it)
        rig.app.readmes.open.insert("acme/tool".into());
        rig.app.readme_arrived("acme/tool".into(), Some(README.into()));
        rig.scale = scale;
        rig.settle();
        // down to the second heading, as a press on `#install` would
        rig.app.detail_scroll = rig.app.detail_h * 0.55;
        rig.settle();
        let h = rig.app.detail_h;
        assert!(h > 500.0, "the card holds the README: {h}");
        if let Some(s) = &shot {
            rig.save(&s.replace(".png", if dark { "-dark.png" } else { ".png" }));
        }
    }
}
