//! Writes the icon themes (every look) from all the saved documents, as the editor's "Build icon theme" does:
//! `build_icons [--force]`. Only what changed is drawn; `--force` draws everything anew. Fails when an icon could not be drawn.
use memrium_de::{icondoc, iconrender};

fn main() -> std::process::ExitCode {
    let force = std::env::args().skip(1).any(|a| a == "--force");
    let docs = icondoc::saved_docs();
    let begun = std::time::Instant::now();
    let shown = std::cell::Cell::new(0);
    let progress = |d: usize, t: usize| {
        if d == t || d >= shown.get() + 50 {
            shown.set(d);
            eprintln!("{d}/{t}");
        }
    };
    match iconrender::build_theme(&docs, "Papirus", &iconrender::theme_dir(), force, &|| false, &progress) {
        Ok(b) => {
            println!("{} documents in {:.2} s: {} pictures drawn, {} up to date, {} links made, {} removed", docs.len(), begun.elapsed().as_secs_f32(), b.drawn, b.kept, b.links, b.removed);
            for (name, why) in &b.failed {
                eprintln!("{name}: {why}");
            }
            if b.failed.is_empty() { std::process::ExitCode::SUCCESS } else { std::process::ExitCode::FAILURE }
        }
        Err(e) => {
            eprintln!("the theme was not built: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
