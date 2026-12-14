//! A site as a program of its own (`memrium_web --site URL`): one page in a window with its own name in the Dock, and
//! the desktop entry that puts it there. The number some sites keep in their title, "(3) Inbox", is the Dock's badge.

use std::io::Write;
use std::path::PathBuf;

/// The window's app id, and the name of the desktop entry: what the Dock matches the two by.
pub fn app_id(url: &str) -> Option<String> {
    let host = crate::icons::site(url)?;
    let name: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    Some(format!("memrium-web.site.{name}"))
}

/// An argument of a desktop entry's `Exec`, quoted.
fn quoted(arg: &str) -> String {
    let mut out = String::from("\"");
    for c in arg.chars().filter(|c| !c.is_control()) {
        match c {
            '"' | '`' | '$' | '\\' => out.extend(['\\', c]),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn entry(name: &str, program: &str, url: &str, icon: &str, id: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    format!("[Desktop Entry]\nType=Application\nName={name}\nExec={} --site {}\nIcon={icon}\nStartupWMClass={id}\nCategories=Network;\n", quoted(program), quoted(url))
}

/// "(3) Inbox – Mail" → "Inbox – Mail": a program's name has no count in it.
pub fn plain_title(title: &str) -> &str {
    let counted = title.strip_prefix('(').and_then(|r| r.split_once(')')).filter(|(n, _)| !n.is_empty() && n.trim_end_matches('+').bytes().all(|b| b.is_ascii_digit()));
    counted.map_or(title, |(_, rest)| rest).trim()
}

fn data_home() -> Option<PathBuf> {
    let set = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    set.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
}

/// The site's icon as the browser keeps it, written as a picture a desktop entry can name.
fn icon(url: &str, id: &str) -> Option<String> {
    let bytes = std::fs::read(crate::engine::data_dir().join("icons").join(crate::icons::site(url)?)).ok()?;
    let w = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?);
    let h = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
    let mut rgba = bytes.get(8..)?.to_vec();
    for p in rgba.chunks_exact_mut(4) {
        // premultiplied BGRA → straight RGBA
        p.swap(0, 2);
        let a = u32::from(p[3]);
        for c in &mut p[..3] {
            *c = if a == 0 { 0 } else { (u32::from(*c) * 255 / a).min(255) as u8 };
        }
    }
    let file = crate::engine::data_dir().join("app-icons").join(format!("{id}.png"));
    std::fs::create_dir_all(file.parent()?).ok()?;
    image::RgbaImage::from_raw(w, h, rgba)?.save(&file).ok()?;
    Some(file.display().to_string())
}

/// Puts the site among the programs. The name it got.
pub fn install(url: &str, title: &str) -> std::io::Result<String> {
    let bad = || std::io::Error::other("only a web page can be a program");
    let id = app_id(url).ok_or_else(bad)?;
    let name = match plain_title(title) {
        "" => crate::icons::site(url).ok_or_else(bad)?,
        t => t,
    };
    let dir = data_home().ok_or_else(|| std::io::Error::other("no home folder"))?.join("applications");
    std::fs::create_dir_all(&dir)?;
    let program = std::env::current_exe()?;
    let picture = icon(url, &id).unwrap_or_else(|| "memrium-web".into());
    std::fs::File::create(dir.join(format!("{id}.desktop")))?.write_all(entry(name, &program.display().to_string(), url, &picture, &id).as_bytes())?;
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_desktop_entry_keeps_the_address_as_it_is() {
        assert_eq!(app_id("https://mail.example.com:8443/a").as_deref(), Some("memrium-web.site.mail.example.com_8443"));
        assert_eq!(app_id("about:blank"), None);
        assert_eq!(quoted("https://a.org/%20?x=\"$(id)`"), "\"https://a.org/%%20?x=\\\"\\$(id)\\`\"");
        let e = entry("Mail\nExec=evil", "/usr/bin/memrium_web", "https://a.org/", "/i.png", "memrium-web.site.a.org");
        assert_eq!(e.lines().filter(|l| l.starts_with("Exec=")).count(), 1);
        assert_eq!(plain_title("(3) Inbox"), "Inbox");
        assert_eq!(plain_title("(99+) Chat"), "Chat");
        assert_eq!(plain_title("(beta) Docs"), "(beta) Docs");
    }
}
