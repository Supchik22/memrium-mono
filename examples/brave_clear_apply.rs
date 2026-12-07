//! Puts variant C of the Clear looks (see `clear_fix_brave`) into the saved `brave-browser` document: the face a light shade of
//! the backdrop (fill 1.0, shadow 0.7), the shield a deep one (fill 0.10 in Clear light, 0.22 in Clear dark, shadow 0.35). The old
//! file is copied to `~/.local/share/memrium/icons-backup/` first, and the looks that are not touched are checked to draw the same.
//! `brave_clear_apply` (dry run, nothing written) or `brave_clear_apply save`.
use memrium_de::icondoc::{self, Appearance, IconDoc};
use memrium_de::iconrender::{effective_props, set_node_props, GlassTune, Renderer};

fn patch(doc: &mut IconDoc, look: Appearance, layer: &str, fill: f32, shadow: f32) {
    for n in &mut doc.nodes {
        if n.name == layer {
            let mut p = effective_props(n, look);
            p.fill = Some([fill; 3]);
            p.glass.shadow_amount = shadow;
            set_node_props(n, look, p);
        }
    }
}

fn main() {
    let save = std::env::args().nth(1).is_some_and(|a| a == "save");
    let docs = icondoc::saved_docs();
    println!("documents with brave in the name: {:?}", docs.iter().filter(|d| d.name.to_lowercase().contains("brave")).map(|d| &d.name).collect::<Vec<_>>());
    let orig = docs.iter().find(|d| d.name == "brave-browser").expect("no brave-browser document").clone();
    let mut doc = orig.clone();
    for (look, shield) in [(Appearance::ClearLight, 0.10), (Appearance::ClearDark, 0.22)] {
        patch(&mut doc, look, "path 2", shield, 0.35);
        patch(&mut doc, look, "path 4", 1.0, 0.7);
    }
    // the looks that were not asked for must draw exactly as before
    let mut r = Renderer::new();
    r.tune = GlassTune::load();
    for look in [Appearance::Default, Appearance::Dark, Appearance::TintedLight, Appearance::TintedDark] {
        let (a, b) = (r.render(&orig, look, 128), r.render(&doc, look, 128));
        assert_eq!(a.as_raw(), b.as_raw(), "{} changed", look.label());
        println!("{:14} unchanged", look.label());
    }
    for look in [Appearance::ClearLight, Appearance::ClearDark] {
        let (a, b) = (r.render(&orig, look, 128), r.render(&doc, look, 128));
        println!("{:14} {}", look.label(), if a.as_raw() == b.as_raw() { "SAME (patch did nothing)" } else { "changed" });
    }
    if !save {
        println!("dry run: nothing written");
        return;
    }
    let path = icondoc::doc_path("brave-browser");
    let backups = icondoc::docs_dir().parent().unwrap().join("icons-backup");
    std::fs::create_dir_all(&backups).unwrap();
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let bk = backups.join(format!("brave-browser.memicon.{stamp}"));
    std::fs::copy(&path, &bk).unwrap();
    icondoc::save(&path, &doc).unwrap();
    // read it back: what is on disk draws as what was patched
    let back = icondoc::load(&path).unwrap();
    assert_eq!(r.render(&back, Appearance::ClearLight, 128).as_raw(), r.render(&doc, Appearance::ClearLight, 128).as_raw());
    println!("saved {} (backup {})", path.display(), bk.display());
}
