//! Programs whose plugins are packages of a set of their own (`obs-studio-plugins.*`, `mpvScripts.*`...). Such a plugin
//! does nothing in the system's packages: the program has to be put together with it, each in its own way. Here are
//! the programs, their sets, and the line of `configuration.nix` that gives a program a list of plugins.

/// A program and the set of its plugins.
pub struct PluginHost {
    /// the program's attribute
    pub program: &'static str,
    /// the attribute set its plugins are in
    pub set: &'static str,
    /// what a plugin of it is called ("OBS plugins")
    pub label: &'static str,
    snippet: fn(&str, &[String]) -> String,
}

/// A name for a Nix list inside `with pkgs.<set>;`: as it is when it is a plain attribute path, else written whole.
fn elem(set: &str, rest: &str) -> String {
    let plain = rest.split('.').all(|w| w.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && w.chars().all(|c| c.is_ascii_alphanumeric() || "_-'".contains(c)));
    if plain {
        rest.to_string()
    } else {
        format!("pkgs.{set}.\"{rest}\"")
    }
}

fn list(set: &str, names: &[String]) -> String {
    names.iter().map(|n| elem(set, n)).collect::<Vec<_>>().join(" ")
}

pub const HOSTS: [PluginHost; 10] = [
    PluginHost { program: "obs-studio", set: "obs-studio-plugins", label: "OBS plugins", snippet: |s, n| format!("programs.obs-studio.plugins = with pkgs.{s}; [ {} ];", list(s, n)) },
    PluginHost { program: "gimp", set: "gimpPlugins", label: "GIMP plugins", snippet: |s, n| format!("environment.systemPackages = [ (pkgs.gimp-with-plugins.override {{ plugins = with pkgs.{s}; [ {} ]; }}) ];", list(s, n)) },
    PluginHost { program: "mpv", set: "mpvScripts", label: "mpv scripts", snippet: |s, n| format!("environment.systemPackages = [ (pkgs.mpv.override {{ scripts = with pkgs.{s}; [ {} ]; }}) ];", list(s, n)) },
    PluginHost { program: "kodi", set: "kodiPackages", label: "Kodi add-ons", snippet: |_, n| format!("environment.systemPackages = [ (pkgs.kodi.withPackages (p: with p; [ {} ])) ];", list("kodiPackages", n)) },
    PluginHost { program: "vscode", set: "vscode-extensions", label: "VS Code extensions", snippet: |s, n| format!("environment.systemPackages = [ (pkgs.vscode-with-extensions.override {{ vscodeExtensions = with pkgs.{s}; [ {} ]; }}) ];", list(s, n)) },
    PluginHost { program: "tmux", set: "tmuxPlugins", label: "tmux plugins", snippet: |s, n| format!("programs.tmux = {{ enable = true; plugins = with pkgs.{s}; [ {} ]; }};", list(s, n)) },
    PluginHost { program: "neovim", set: "vimPlugins", label: "Vim plugins", snippet: |s, n| format!("programs.neovim = {{ enable = true; configure.packages.mine.start = with pkgs.{s}; [ {} ]; }};", list(s, n)) },
    PluginHost { program: "fish", set: "fishPlugins", label: "fish plugins", snippet: |s, n| format!("environment.systemPackages = with pkgs.{s}; [ {} ];", list(s, n)) },
    PluginHost {
        program: "yazi",
        set: "yaziPlugins",
        label: "yazi plugins",
        snippet: |s, n| format!("programs.yazi = {{ enable = true; plugins = {{ {} }}; }};", n.iter().map(|x| format!("\"{x}\" = pkgs.{s}.{};", elem(s, x))).collect::<Vec<_>>().join(" ")),
    },
    PluginHost { program: "deadbeef", set: "deadbeefPlugins", label: "DeaDBeeF plugins", snippet: |s, n| format!("environment.systemPackages = [ (pkgs.deadbeef-with-plugins.override {{ plugins = with pkgs.{s}; [ {} ]; }}) ];", list(s, n)) },
];

impl PluginHost {
    /// The line of `configuration.nix` that gives the program these plugins (names inside the set).
    pub fn line(&self, names: &[String]) -> String {
        (self.snippet)(self.set, names)
    }

    /// The name of a plugin inside the set (`ms-python.python`), when `attr` is one of this program's plugins.
    pub fn plugin_name<'a>(&self, attr: &'a str) -> Option<&'a str> {
        attr.strip_prefix(self.set).and_then(|r| r.strip_prefix('.')).filter(|r| !r.is_empty())
    }
}

/// The program a package is a plugin of, and its name inside the set.
pub fn host_of(attr: &str) -> Option<(&'static PluginHost, &str)> {
    HOSTS.iter().find_map(|h| h.plugin_name(attr).map(|n| (h, n)))
}

/// The plugin set of a program, when it has one.
pub fn host_for(program: &str) -> Option<&'static PluginHost> {
    HOSTS.iter().find(|h| h.program == program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugins_find_their_program_and_its_line() {
        let (h, n) = host_of("obs-studio-plugins.obs-vaapi").unwrap();
        assert_eq!((h.program, n), ("obs-studio", "obs-vaapi"));
        assert_eq!(h.line(&["obs-vaapi".into(), "obs-pipewire-audio-capture".into()]), "programs.obs-studio.plugins = with pkgs.obs-studio-plugins; [ obs-vaapi obs-pipewire-audio-capture ];");
        let (v, n) = host_of("vscode-extensions.ms-python.python").unwrap();
        assert_eq!(n, "ms-python.python");
        assert!(v.line(&[n.to_string()]).contains("with pkgs.vscode-extensions; [ ms-python.python ]"));
        assert_eq!(host_for("mpv").unwrap().line(&["uosc".into()]), "environment.systemPackages = [ (pkgs.mpv.override { scripts = with pkgs.mpvScripts; [ uosc ]; }) ];");
        assert!(host_of("obs-studio").is_none() && host_of("gimp").is_none());
        // a name Nix cannot take bare is written whole
        assert_eq!(elem("vimPlugins", "2048-nvim"), "pkgs.vimPlugins.\"2048-nvim\"");
    }
}
