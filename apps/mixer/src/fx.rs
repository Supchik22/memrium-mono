//! Effects and the clean microphone: each is a PipeWire filter chain run by a `pipewire` of its own. It stays on when
//! the Mixer is closed; what runs is found again by the node's name, `memrium-fx.…`.

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The start of the name of every node a chain makes.
pub const PREFIX: &str = "memrium-fx.";
/// The microphone with the noise taken out.
pub const DENOISE: &str = "memrium-fx.denoise";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Bass,
    Treble,
    Phone,
    Muffled,
}

impl Effect {
    pub const ALL: [Effect; 4] = [Effect::Bass, Effect::Treble, Effect::Phone, Effect::Muffled];

    fn id(self) -> &'static str {
        match self {
            Effect::Bass => "bass",
            Effect::Treble => "treble",
            Effect::Phone => "phone",
            Effect::Muffled => "muffled",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Effect::Bass => "Bass",
            Effect::Treble => "Treble",
            Effect::Phone => "Phone",
            Effect::Muffled => "Muffled",
        }
    }

    fn graph(self) -> String {
        let one = |label: &str, freq: u32, gain: i32| format!("{{ type = builtin name = a label = {label} control = {{ \"Freq\" = {freq} \"Gain\" = {gain} }} }}");
        match self {
            Effect::Bass => format!("nodes = [ {} ]", one("bq_lowshelf", 140, 9)),
            Effect::Treble => format!("nodes = [ {} ]", one("bq_highshelf", 3500, 8)),
            Effect::Muffled => format!("nodes = [ {} ]", one("bq_lowpass", 700, 0)),
            Effect::Phone => "nodes = [ { type = builtin name = a label = bq_highpass control = { \"Freq\" = 400 } } { type = builtin name = b label = bq_lowpass control = { \"Freq\" = 3000 } } ] links = [ { output = \"a:Out\" input = \"b:In\" } ]".into(),
        }
    }
}

/// The name of the chain that plays `effect` on the device PipeWire calls `device`: its node's name too.
pub fn name(effect: Effect, device: &str) -> String {
    format!("{PREFIX}{}.{device}", effect.id())
}

/// The effect and the device of a node's name, if it is an effect's.
pub fn parse(node: &str) -> Option<(Effect, &str)> {
    let (id, device) = node.strip_prefix(PREFIX)?.split_once('.')?;
    Some((Effect::ALL.into_iter().find(|e| e.id() == id)?, device))
}

pub fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace(['\\', '"', '\n'], ""))
}

pub fn config(description: &str, graph: &str, capture: &str, playback: &str) -> String {
    format!(
        "context.spa-libs = {{ audio.convert.* = audioconvert/libspa-audioconvert support.* = support/libspa-support }}\n\
         context.modules = [\n\
         {{ name = libpipewire-module-rt args = {{ nice.level = -11 }} flags = [ ifexists nofail ] }}\n\
         {{ name = libpipewire-module-protocol-native }}\n\
         {{ name = libpipewire-module-client-node }}\n\
         {{ name = libpipewire-module-adapter }}\n\
         {{ name = libpipewire-module-filter-chain args = {{\n\
         node.description = {}\n\
         filter.graph = {{ {graph} }}\n\
         capture.props = {{ {capture} }}\n\
         playback.props = {{ {playback} }}\n\
         }} }}\n\
         ]\n",
        quoted(description)
    )
}

fn effect_config(effect: Effect, device: &str) -> String {
    let n = name(effect, device);
    let capture = format!("node.name = {} media.class = Audio/Sink priority.session = 0 audio.position = [ FL FR ]", quoted(&n));
    let playback = format!("node.name = {} node.passive = true target.object = {} audio.position = [ FL FR ]", quoted(&format!("{n}.out")), quoted(device));
    config(effect.label(), &effect.graph(), &capture, &playback)
}

fn denoise_config(plugin: &str, microphone: &str) -> String {
    let graph = format!("nodes = [ {{ type = ladspa name = n plugin = {} label = noise_suppressor_mono control = {{ \"VAD Threshold (%)\" = 50 }} }} ]", quoted(plugin));
    let capture = format!("node.name = \"{DENOISE}.in\" node.passive = true target.object = {} audio.rate = 48000 audio.position = [ MONO ]", quoted(microphone));
    let playback = format!("node.name = \"{DENOISE}\" media.class = Audio/Source audio.rate = 48000 audio.position = [ MONO ]");
    config("Clean microphone", &graph, &capture, &playback)
}

/// The RNNoise plugin, where the desktop's package says it is or where systems keep such.
pub fn noise_plugin() -> Option<String> {
    let said = std::env::var("MEMRIUM_RNNOISE").ok().or_else(|| option_env!("MEMRIUM_RNNOISE").map(String::from));
    said.into_iter()
        .chain(["/run/current-system/sw/lib/ladspa", "/usr/lib/ladspa", "/usr/lib64/ladspa", "/usr/lib/x86_64-linux-gnu/ladspa"].iter().map(|d| format!("{d}/librnnoise_ladspa.so")))
        .find(|p| std::path::Path::new(p).is_file())
}

pub fn dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("memrium-fx"))
}

/// The process of a chain that runs, checked by its command line (a number may be another program's by now).
fn running(file: &std::path::Path) -> Option<i32> {
    let pid: i32 = std::fs::read_to_string(file.with_extension("pid")).ok()?.trim().parse().ok()?;
    let cmd = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    cmd.split(|b| *b == 0).any(|a| a == file.as_os_str().as_encoded_bytes()).then_some(pid)
}

/// Whether a chain of this name runs, seen on the board or not yet.
pub fn runs(name: &str) -> bool {
    dir().is_some_and(|d| running(&d.join(format!("{name}.conf"))).is_some())
}

pub fn start(name: &str, text: &str) -> bool {
    let Some(dir) = dir() else { return false };
    let file = dir.join(format!("{name}.conf"));
    if running(&file).is_some() {
        return true;
    }
    if std::fs::create_dir_all(&dir).is_err() || std::fs::write(&file, text).is_err() {
        return false;
    }
    use std::os::unix::process::CommandExt;
    // a group of its own: it is not taken down with the Mixer
    match Command::new("pipewire").arg("-c").arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn() {
        Ok(mut child) => {
            let _ = std::fs::write(file.with_extension("pid"), child.id().to_string());
            std::thread::spawn(move || child.wait());
            true
        }
        Err(e) => {
            eprintln!("memrium_mixer: pipewire: {e}");
            false
        }
    }
}

pub fn stop(name: &str) {
    let Some(dir) = dir() else { return };
    let file = dir.join(format!("{name}.conf"));
    if let Some(pid) = running(&file) {
        // SAFETY: a signal to a process just seen to be our chain
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    let _ = std::fs::remove_file(file.with_extension("pid"));
    // (the steps of a block go with it; a node's name may have dots of its own)
    let _ = std::fs::remove_file(dir.join(format!("{name}.steps")));
    let _ = std::fs::remove_file(file);
}

pub fn start_effect(effect: Effect, device: &str) -> bool {
    start(&name(effect, device), &effect_config(effect, device))
}

/// Starts the clean microphone on `microphone`, remembering which was the usual one.
pub fn start_denoise(plugin: &str, microphone: &str) -> bool {
    if let Some(dir) = dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("microphone"), microphone);
    }
    start(DENOISE, &denoise_config(plugin, microphone))
}

/// Stops it; answers the microphone that was the usual one before.
pub fn stop_denoise() -> Option<String> {
    stop(DENOISE);
    std::fs::read_to_string(dir()?.join("microphone")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_the_effect_and_the_device() {
        let n = name(Effect::Phone, "alsa_output.usb-x.analog-stereo");
        assert_eq!(parse(&n), Some((Effect::Phone, "alsa_output.usb-x.analog-stereo")));
        assert_eq!((parse(DENOISE), parse("alsa_output.x")), (None, None));
    }
}
