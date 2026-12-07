//! The desktop's own icons for the names programs draw: the `-symbolic` pictures of the freedesktop icon theme in use,
//! taken as shapes (their colour is the caller's). A name with no counterpart there, or a theme that lacks it, is drawn
//! with the bundled Lucide icon, so nothing is ever missing.
//!
//! The theme is the desktop's: `[Icons] Theme` of kdeglobals or `gtk-icon-theme-name` of GTK's settings, then what it
//! inherits, Adwaita, breeze and hicolor. `CHEBRIUM_ICON_THEME` names another; `lucide` keeps to the bundled set.

use resvg::usvg;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Our name, and the names of the freedesktop theme that say the same, best first (without `-symbolic`).
const NAMES: &[(&str, &[&str])] = &[
    ("folder", &["folder"]),
    ("folder-open", &["folder-open", "document-open"]),
    ("folder-plus", &["folder-new"]),
    ("file", &["text-x-generic"]),
    ("file-text", &["text-x-generic", "x-office-document"]),
    ("file-image", &["image-x-generic"]),
    ("file-music", &["audio-x-generic"]),
    ("file-archive", &["package-x-generic"]),
    ("file-code", &["text-x-script"]),
    ("file-plus", &["document-new"]),
    ("image", &["image-x-generic"]),
    ("video", &["video-x-generic", "camera-video"]),
    ("music", &["audio-x-generic", "emblem-music"]),
    ("globe", &["globe", "applications-internet", "web-browser"]),
    // (no "minus": `list-remove` is a red cross in Breeze; "plus" stays its pair)
    ("x", &["window-close"]),
    ("window-close", &["window-close"]),
    ("window-minimize", &["window-minimize"]),
    ("window-maximize", &["window-maximize"]),
    ("window-restore", &["window-restore"]),
    ("check", &["object-select", "dialog-ok"]),
    ("search", &["system-search", "edit-find"]),
    ("settings", &["preferences-system", "emblem-system", "configure"]),
    ("settings-2", &["configure"]),
    ("info", &["help-about", "dialog-information"]),
    ("triangle-alert", &["dialog-warning"]),
    ("arrow-left", &["go-previous"]),
    ("arrow-right", &["go-next"]),
    ("arrow-up", &["go-up"]),
    ("arrow-down", &["go-down"]),
    ("house", &["go-home", "user-home"]),
    ("refresh-cw", &["view-refresh"]),
    ("rotate-cw", &["view-refresh", "object-rotate-right"]),
    ("rotate-ccw", &["object-rotate-left"]),
    ("undo-2", &["edit-undo"]),
    ("redo-2", &["edit-redo"]),
    ("copy", &["edit-copy"]),
    ("scissors", &["edit-cut"]),
    ("clipboard-paste", &["edit-paste"]),
    ("clipboard", &["edit-paste"]),
    ("trash-2", &["user-trash", "edit-delete"]),
    ("trash", &["user-trash", "edit-delete"]),
    ("pencil", &["document-edit", "edit"]),
    ("save", &["document-save"]),
    ("download", &["folder-download", "document-save"]),
    ("upload", &["document-send"]),
    ("external-link", &["external-link", "window-new"]),
    ("link", &["insert-link"]),
    ("menu", &["open-menu", "application-menu"]),
    ("ellipsis", &["view-more-horizontal", "view-more"]),
    ("ellipsis-vertical", &["view-more", "open-menu"]),
    ("list", &["view-list"]),
    ("layout-grid", &["view-grid", "view-app-grid"]),
    ("grid-2x2", &["view-grid"]),
    ("panel-left", &["sidebar-show"]),
    ("sidebar", &["sidebar-show"]),
    ("panel-right", &["sidebar-show-right"]),
    ("star", &["non-starred", "starred"]),
    ("bookmark", &["user-bookmarks", "bookmark-new"]),
    ("tag", &["tag"]),
    ("history", &["document-open-recent"]),
    ("clock", &["preferences-system-time"]),
    ("alarm-clock", &["alarm"]),
    ("calendar", &["x-office-calendar", "view-calendar"]),
    ("lock", &["system-lock-screen", "changes-prevent"]),
    ("lock-open", &["changes-allow"]),
    ("shield", &["security-high"]),
    ("shield-check", &["security-high"]),
    ("eye", &["view-reveal", "view-visible"]),
    ("eye-off", &["view-conceal", "view-hidden"]),
    ("pin", &["view-pin", "pin"]),
    ("user", &["avatar-default", "user-identity"]),
    ("user-round", &["avatar-default"]),
    ("users", &["system-users"]),
    ("mail", &["mail-unread", "mail-message-new"]),
    ("bell", &["notifications", "preferences-system-notifications"]),
    ("bell-off", &["notifications-disabled"]),
    ("power", &["system-shutdown"]),
    ("terminal", &["utilities-terminal"]),
    ("monitor", &["video-display", "computer"]),
    ("laptop", &["computer-laptop", "computer"]),
    ("smartphone", &["phone", "smartphone"]),
    ("tablet", &["tablet", "computer-apple-ipad"]),
    ("keyboard", &["input-keyboard"]),
    ("mouse-pointer-2", &["input-mouse"]),
    ("hard-drive", &["drive-harddisk"]),
    ("server", &["network-server"]),
    ("cpu", &["cpu"]),
    ("camera", &["camera-photo"]),
    ("mic", &["audio-input-microphone"]),
    ("headphones", &["audio-headphones"]),
    ("phone", &["call-start", "phone"]),
    ("play", &["media-playback-start"]),
    ("pause", &["media-playback-pause"]),
    ("skip-back", &["media-skip-backward"]),
    ("skip-forward", &["media-skip-forward"]),
    ("repeat", &["media-playlist-repeat"]),
    ("volume-2", &["audio-volume-high"]),
    ("volume-1", &["audio-volume-medium"]),
    ("volume-x", &["audio-volume-muted"]),
    ("wifi", &["network-wireless"]),
    ("wifi-off", &["network-wireless-offline", "network-wireless-disabled"]),
    ("bluetooth", &["bluetooth-active", "bluetooth"]),
    ("bluetooth-off", &["bluetooth-disabled"]),
    ("battery-full", &["battery-full"]),
    ("battery-medium", &["battery-good"]),
    ("battery-low", &["battery-low"]),
    ("battery-charging", &["battery-good-charging"]),
    ("sun", &["weather-clear", "display-brightness"]),
    ("moon", &["weather-clear-night", "night-light"]),
    ("cloud", &["weather-overcast"]),
    ("zoom-in", &["zoom-in"]),
    ("zoom-out", &["zoom-out"]),
    ("maximize", &["view-fullscreen"]),
    ("fullscreen", &["view-fullscreen"]),
    ("minimize", &["view-restore"]),
    ("crop", &["transform-crop"]),
    ("package", &["package-x-generic"]),
    ("archive", &["package-x-generic"]),
    ("heart", &["emblem-favorite"]),
    ("map-pin", &["mark-location"]),
    ("message-square", &["chat-message-new"]),
    ("filter", &["view-filter"]),
    ("arrow-down-a-z", &["view-sort-ascending"]),
    ("arrow-up-down", &["view-sort-descending"]),
];

/// The settings value `key` of `group` in a file of `~/.config`.
pub(crate) fn setting(file: &str, group: &str, key: &str) -> Option<String> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    value_of(&std::fs::read_to_string(config.join(file)).ok()?, group, key)
}

fn value_of(text: &str, group: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with('[') {
            inside = l == group;
        } else if inside {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == key && !v.trim().is_empty() {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

fn wanted_theme() -> Option<String> {
    if let Ok(t) = std::env::var("CHEBRIUM_ICON_THEME") {
        return (t != "lucide").then_some(t);
    }
    let kde = || setting("kdeglobals", "[Icons]", "Theme");
    let gtk = || setting("gtk-3.0/settings.ini", "[Settings]", "gtk-icon-theme-name");
    let on_kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
    Some(if on_kde { kde().or_else(gtk) } else { gtk().or_else(kde) }.unwrap_or_else(|| "Adwaita".into()))
}

fn bases() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let data = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    let mut out = vec![data_home.join("icons"), home.join(".icons")];
    out.extend(data.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join("icons")));
    out.push("/run/current-system/sw/share/icons".into());
    out
}

/// The folders that may hold symbolic pictures, those of the theme in use first.
fn folders(theme: &str, bases: &[PathBuf]) -> Vec<PathBuf> {
    let mut themes = vec![theme.to_string()];
    let mut out = Vec::new();
    let mut i = 0;
    let mut rest = vec!["Adwaita", "breeze", "hicolor"];
    loop {
        if i == themes.len() {
            match rest.iter().position(|r| !themes.iter().any(|t| t == r)) {
                Some(n) => themes.push(rest.remove(n).to_string()),
                None => break,
            }
        }
        let name = themes[i].clone();
        i += 1;
        for base in bases {
            let root = base.join(&name);
            let Ok(index) = std::fs::read_to_string(root.join("index.theme")) else { continue };
            if let Some(parents) = value_of(&index, "[Icon Theme]", "Inherits") {
                for p in parents.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                    // (hicolor holds applications' own pictures: it comes last, whoever names it)
                    if p != "hicolor" && !themes.iter().any(|t| t == p) {
                        themes.push(p.to_string());
                    }
                }
            }
            let listed = value_of(&index, "[Icon Theme]", "Directories").unwrap_or_default();
            // symbolic folders, and the small sizes, where themes keep their one-colour pictures; the smallest first
            let mut here: Vec<&str> = listed.split(',').map(str::trim).filter(|d| d.contains("symbolic") || d.split(['/', 'x', '@']).any(|part| part == "16")).collect();
            here.sort_by_key(|d| (!d.contains("symbolic"), d.contains('@')));
            out.extend(here.into_iter().map(|d| root.join(d)).filter(|d| d.is_dir()));
        }
    }
    out
}

fn find(candidates: &[&str], folders: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find_map(|name| {
        let file = format!("{name}-symbolic.svg");
        folders.iter().map(|d| d.join(&file)).find(|p| p.is_file())
    })
}

/// The theme's picture for `name`, when it has one.
pub fn picture(name: &str) -> Option<Arc<usvg::Tree>> {
    static FOLDERS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    static KEPT: OnceLock<Mutex<HashMap<String, Option<Arc<usvg::Tree>>>>> = OnceLock::new();
    let mut kept = KEPT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = kept.get(name) {
        return found.clone();
    }
    let candidates = NAMES.iter().find(|n| n.0 == name).map(|n| n.1);
    let found = candidates.and_then(|c| {
        // (tests draw the same on every machine)
        if cfg!(test) {
            return None;
        }
        let folders = FOLDERS.get_or_init(|| wanted_theme().map_or_else(Vec::new, |t| folders(&t, &bases())));
        let data = std::fs::read(find(c, folders)?).ok()?;
        usvg::Tree::from_data(&data, &usvg::Options::default()).ok().map(Arc::new)
    });
    kept.insert(name.to_string(), found.clone());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_ours_and_listed_once() {
        for (i, (name, theirs)) in NAMES.iter().enumerate() {
            assert!(crate::lucide::ICONS.iter().any(|l| l.0 == *name), "{name} is no icon of ours");
            assert!(!theirs.is_empty() && !NAMES[..i].iter().any(|n| n.0 == *name), "{name} twice");
        }
    }

    #[test]
    fn a_theme_is_searched_with_what_it_inherits() {
        let base = std::env::temp_dir().join(format!("chebrium-icons-{}", std::process::id()));
        for (theme, index, file) in [("mine", "[Icon Theme]\nInherits=parent,hicolor\nDirectories=48x48/apps,symbolic/actions\n", "symbolic/actions/list-add-symbolic.svg"), ("parent", "[Icon Theme]\nDirectories=actions/16\n", "actions/16/go-home-symbolic.svg")] {
            let root = base.join(theme);
            std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            std::fs::write(root.join("index.theme"), index).unwrap();
            std::fs::write(root.join(file), "<svg/>").unwrap();
        }
        let f = folders("mine", std::slice::from_ref(&base));
        assert_eq!(f.len(), 2);
        assert!(find(&["list-add"], &f).is_some() && find(&["nothing", "go-home"], &f).is_some() && find(&["go-next"], &f).is_none());
        let _ = std::fs::remove_dir_all(&base);
    }
}
