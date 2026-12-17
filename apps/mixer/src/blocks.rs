//! Blocks of one's own for the patch board: a chain of steps (filters, loudness, delay) that becomes a node with an
//! input and an output. A block with no steps is a cable. Those the user makes are kept in
//! `~/.config/memrium/mixer-blocks.json`.

use crate::fx;
use serde_json::{json, Value};
use std::path::PathBuf;

/// The start of the name of every node a block makes; its output is the same name with `.out`.
pub const PREFIX: &str = "memrium-block.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Bass,
    Treble,
    LowPass,
    HighPass,
    Volume,
    Delay,
    Denoise,
}

impl Step {
    pub const ALL: [Step; 7] = [Step::Bass, Step::Treble, Step::LowPass, Step::HighPass, Step::Volume, Step::Delay, Step::Denoise];

    fn id(self) -> &'static str {
        match self {
            Step::Bass => "bass",
            Step::Treble => "treble",
            Step::LowPass => "lowpass",
            Step::HighPass => "highpass",
            Step::Volume => "volume",
            Step::Delay => "delay",
            Step::Denoise => "denoise",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Step::Bass => "Bass",
            Step::Treble => "Treble",
            Step::LowPass => "Cut highs",
            Step::HighPass => "Cut lows",
            Step::Volume => "Loudness",
            Step::Delay => "Delay",
            Step::Denoise => "Noise off",
        }
    }

    /// (least, most, at first, unit) of its one number.
    pub fn range(self) -> (f32, f32, f32, &'static str) {
        match self {
            Step::Bass | Step::Treble => (-20.0, 20.0, 8.0, "dB"),
            Step::LowPass => (100.0, 16000.0, 1500.0, "Hz"),
            Step::HighPass => (20.0, 8000.0, 300.0, "Hz"),
            Step::Volume => (0.0, 400.0, 150.0, "%"),
            Step::Delay => (0.0, 2000.0, 250.0, "ms"),
            Step::Denoise => (0.0, 95.0, 50.0, "%"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Template {
    pub name: String,
    pub steps: Vec<(Step, f32)>,
}

pub fn built_in() -> Vec<Template> {
    let t = |name: &str, steps: &[(Step, f32)]| Template { name: name.into(), steps: steps.to_vec() };
    vec![
        t("Cable", &[]),
        t("Bass boost", &[(Step::Bass, 9.0)]),
        t("Phone voice", &[(Step::HighPass, 400.0), (Step::LowPass, 3000.0)]),
        t("Muffled", &[(Step::LowPass, 700.0)]),
        t("Louder", &[(Step::Volume, 180.0)]),
        t("Delay", &[(Step::Delay, 300.0)]),
    ]
}

fn file() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("memrium").join("mixer-blocks.json"))
}

fn read(v: &Value) -> Option<Template> {
    let steps = v["steps"].as_array()?.iter().filter_map(|s| Some((Step::ALL.into_iter().find(|k| Some(k.id()) == s[0].as_str())?, s[1].as_f64()? as f32))).collect();
    Some(Template { name: v["name"].as_str()?.to_string(), steps })
}

/// The user's own blocks.
pub fn own() -> Vec<Template> {
    let text = file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    serde_json::from_str::<Value>(&text).ok().and_then(|v| Some(v.as_array()?.iter().filter_map(read).collect())).unwrap_or_default()
}

pub fn save(all: &[Template]) {
    let Some(f) = file() else { return };
    let list: Vec<Value> = all.iter().map(|t| json!({ "name": t.name, "steps": t.steps.iter().map(|(s, v)| json!([s.id(), v])).collect::<Vec<_>>() })).collect();
    if let Some(dir) = f.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(f, Value::Array(list).to_string());
}

/// The filter graph of the steps; `plugin` is the noise filter, a step of it is left out without one.
fn graph(steps: &[(Step, f32)], plugin: Option<&str>) -> String {
    let biquad = |label: &str, control: String| (format!("type = builtin label = {label} control = {{ {control} }}"), "In", "Out");
    let parts: Vec<(String, &str, &str)> = steps
        .iter()
        .filter_map(|&(step, v)| {
            let (least, most, ..) = step.range();
            let v = v.clamp(least, most);
            Some(match step {
                Step::Bass => biquad("bq_lowshelf", format!("\"Freq\" = 140 \"Gain\" = {v:.1}")),
                Step::Treble => biquad("bq_highshelf", format!("\"Freq\" = 3500 \"Gain\" = {v:.1}")),
                Step::LowPass => biquad("bq_lowpass", format!("\"Freq\" = {v:.0}")),
                Step::HighPass => biquad("bq_highpass", format!("\"Freq\" = {v:.0}")),
                Step::Volume => biquad("linear", format!("\"Mult\" = {:.3} \"Add\" = 0.0", v / 100.0)),
                Step::Delay => (format!("type = builtin label = delay config = {{ \"max-delay\" = 2.0 }} control = {{ \"Delay (s)\" = {:.3} }}", v / 1000.0), "In", "Out"),
                Step::Denoise => (format!("type = ladspa plugin = \"{}\" label = noise_suppressor_mono control = {{ \"VAD Threshold (%)\" = {v:.0} }}", plugin?), "Input", "Output"),
            })
        })
        .collect();
    if parts.is_empty() {
        return "nodes = [ { type = builtin name = s0 label = copy } ]".into();
    }
    let nodes: String = parts.iter().enumerate().map(|(i, p)| format!("{{ name = s{i} {} }} ", p.0)).collect();
    let links: String = parts.windows(2).enumerate().map(|(i, w)| format!("{{ output = \"s{i}:{}\" input = \"s{}:{}\" }} ", w[0].2, i + 1, w[1].1)).collect();
    format!("nodes = [ {nodes}] links = [ {links}]")
}

/// The name of a step's one number in the filter graph, and what it is set to for `v`.
fn control(i: usize, step: Step, v: f32) -> (String, f32) {
    let (least, most, ..) = step.range();
    let v = v.clamp(least, most);
    let (name, v) = match step {
        Step::Bass | Step::Treble => ("Gain", v),
        Step::LowPass | Step::HighPass => ("Freq", v),
        Step::Volume => ("Mult", v / 100.0),
        Step::Delay => ("Delay (s)", v / 1000.0),
        Step::Denoise => ("VAD Threshold (%)", v),
    };
    (format!("s{i}:{name}"), v)
}

/// The steps of a block that runs, as they are now.
pub fn steps(name: &str) -> Vec<(Step, f32)> {
    let text = fx::dir().and_then(|d| std::fs::read_to_string(d.join(format!("{name}.steps"))).ok()).unwrap_or_default();
    serde_json::from_str::<Value>(&text).ok().and_then(|v| read(&v)).map(|t| t.steps).unwrap_or_default()
}

fn keep_steps(name: &str, t: &Template) {
    if let Some(d) = fx::dir() {
        let text = json!({ "name": t.name, "steps": t.steps.iter().map(|(s, v)| json!([s.id(), v])).collect::<Vec<_>>() }).to_string();
        let _ = std::fs::write(d.join(format!("{name}.steps")), text);
    }
}

/// Changes a number of a block while it runs; `node` is its input's number.
pub fn tune(node: u32, name: &str, title: &str, steps: &[(Step, f32)], i: usize) {
    let Some(&(step, v)) = steps.get(i) else { return };
    let (control, v) = control(i, step, v);
    let params = format!("{{ params = [ \"{control}\" {v:.4} ] }}");
    let _ = std::process::Command::new("pw-cli").args(["set-param", &node.to_string(), "Props", &params]).stdout(std::process::Stdio::null()).status();
    keep_steps(name, &Template { name: title.to_string(), steps: steps.to_vec() });
}

/// Puts a block on the board under a number no other has; answers its input's node name.
pub fn add(t: &Template, taken: impl Fn(&str) -> bool) -> Option<String> {
    let name = (1..1000).map(|i| format!("{PREFIX}{i}")).find(|n| !taken(n) && !fx::runs(n))?;
    let rate = if t.steps.iter().any(|s| s.0 == Step::Denoise) { "audio.rate = 48000 " } else { "" };
    let said = fx::quoted(&t.name);
    let capture = format!("node.name = \"{name}\" node.description = {said} media.class = Audio/Sink priority.session = 0 {rate}audio.position = [ FL FR ]");
    // (nothing is wired to its output but what the user wires)
    let playback = format!("node.name = \"{name}.out\" node.description = {said} node.autoconnect = false node.passive = true {rate}audio.position = [ FL FR ]");
    let config = fx::config(&t.name, &graph(&t.steps, fx::noise_plugin().as_deref()), &capture, &playback);
    if !fx::start(&name, &config) {
        return None;
    }
    // (only the steps that are in the graph, so that their numbers match)
    let steps = t.steps.iter().copied().filter(|s| s.0 != Step::Denoise || fx::noise_plugin().is_some()).collect();
    keep_steps(&name, &Template { name: t.name.clone(), steps });
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_become_a_chain() {
        assert!(graph(&[], None).contains("label = copy"));
        let g = graph(&[(Step::HighPass, 400.0), (Step::Denoise, 50.0), (Step::Volume, 900.0)], Some("/x.so"));
        assert!(g.contains("output = \"s0:Out\" input = \"s1:Input\"") && g.contains("output = \"s1:Output\" input = \"s2:In\""), "{g}");
        assert!(g.contains("\"Mult\" = 4.000"), "{g}");
        let t = Template { name: "Мій".into(), steps: vec![(Step::Delay, 100.0)] };
        assert_eq!(read(&json!({ "name": "Мій", "steps": [["delay", 100.0]] })), Some(t));
    }
}
