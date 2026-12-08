//! Where Memrium programs keep their files.
//!
//! Every program on the desktop keeps its settings in one folder, `~/.config/memrium/` (or `$XDG_CONFIG_HOME/memrium/`),
//! next to the files the shell writes for them (`appearance.toml`). A program asks here instead of building the path
//! itself, so it needs nothing from the shell's own library.

use std::path::PathBuf;

/// `$XDG_CONFIG_HOME`, or `~/.config` when it is not set.
pub fn config_home() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
}

/// The desktop's config folder: `config_home()/memrium`. It may not exist yet; create it before writing into it.
pub fn config_dir() -> PathBuf {
    config_home().join("memrium")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_config_folder_is_memrium_under_the_config_home() {
        assert_eq!(super::config_dir(), super::config_home().join("memrium"));
    }
}
