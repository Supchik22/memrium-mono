//! Sets the Clear style kept in the icon tuning, and nothing else (the clear themes are not drawn again, as the Settings page does):
//! `set_clear_style <frost|contrast|ink|colour|auto>`. It writes `$XDG_CONFIG_HOME/memrium/icon-glass` (the real one when that is
//! not set), so a copy of the configuration can be given its own style to try.
use memrium_de::iconrender::{ClearStyle, load_tune};

fn main() {
    let name = std::env::args().nth(1).unwrap_or_default();
    let Some(style) = ClearStyle::ALL.iter().copied().find(|s| s.label().eq_ignore_ascii_case(&name)) else {
        eprintln!("usage: set_clear_style <{}>", ClearStyle::ALL.map(|s| s.label().to_lowercase()).join("|"));
        std::process::exit(2);
    };
    let mut t = load_tune();
    t.clear = style;
    t.colour_clear = style == ClearStyle::Colour;
    memrium_de::iconrender::save_tune(&t);
    println!("clear style: {}", style.label());
}
