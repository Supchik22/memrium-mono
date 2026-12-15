//! Talking to `memrium_plugins`, the host of extensions (see ../../PLUGINS.md): what a program asks and what it draws.
//! One request and one answer a connection, each a line of JSON, over a socket in the runtime folder.

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Plain,
    Single,
    Double,
    Dashed,
    Wavy,
    DashDot,
}

/// Colours are the theme's.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Ink,
    Muted,
    Accent,
}

/// A word, or a part of one, with its marks.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Piece {
    pub id: u32,
    pub text: String,
    pub line: Line,
    pub above: Option<String>,
    pub tint: Tint,
    /// no space before it
    pub joined: bool,
    pub clickable: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Content {
    Column,
    Row,
    Card,
    Heading(String),
    Text(String),
    Annotated(Vec<Piece>),
    Table(Vec<Vec<String>>),
    Button { label: String, enabled: bool, chosen: bool },
    Choice { label: String, items: Vec<(String, String)>, chosen: Option<String> },
    Field { label: String, value: String },
    Toggle { label: String, on: bool },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Node {
    pub id: u32,
    pub content: Content,
    /// places in `View::nodes`
    pub children: Vec<u32>,
}

/// The first node is the root.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct View {
    pub nodes: Vec<Node>,
    /// written by a newer version: shown, never changed
    #[serde(default)]
    pub read_only: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Event {
    Pressed(u32),
    PiecePressed { node: u32, piece: u32 },
    Chosen { node: u32, value: String },
    Typed { node: u32, value: String },
    Toggled { node: u32, on: bool },
}

/// Something an extension offers to do with a selection.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Action {
    pub plugin: String,
    pub id: String,
    pub label: String,
}

/// One line of a launcher extension's answer.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Hit {
    pub plugin: String,
    pub id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<String>,
}

/// What picking a hit does; the program does it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Outcome {
    Nothing,
    Copy(String),
    /// an address of a host the extension may reach
    Open(String),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Ask {
    /// what the launcher sources offer for what was typed
    Search { query: String },
    Activate { plugin: String, id: String },
    /// what can be done with a selection in a note
    Actions,
    Run { plugin: String, action: String, selection: String },
    Show { plugin: String, block: String },
    Handle { plugin: String, block: String, event: Event },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Answer {
    Actions(Vec<Action>),
    Hits(Vec<Hit>),
    Outcome(Outcome),
    /// the text of a new block
    Block(String),
    /// `block`: the whole new text of the block; none: the note stays as it is
    Shown { block: Option<String>, view: View, copied: Option<String> },
    /// there is no such extension, or it is switched off
    Absent(String),
    Failed(String),
}

pub fn socket() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("memrium-plugins.sock"))
}

fn exchange(stream: UnixStream, ask: &Ask) -> Result<Answer, String> {
    let said = |e: std::io::Error| e.to_string();
    stream.set_read_timeout(Some(Duration::from_secs(20))).map_err(said)?;
    let mut out = &stream;
    let line = serde_json::to_string(ask).map_err(|e| e.to_string())?;
    writeln!(out, "{line}").map_err(said)?;
    let mut answer = String::new();
    BufReader::new(&stream).read_line(&mut answer).map_err(said)?;
    serde_json::from_str(&answer).map_err(|e| e.to_string())
}

/// Asks the host listening at `path`.
pub fn ask_at(path: &std::path::Path, ask: &Ask) -> Result<Answer, String> {
    exchange(UnixStream::connect(path).map_err(|e| e.to_string())?, ask)
}

/// Asks the host, starting it when it is not running. It blocks: call it off the drawing thread.
pub fn ask(ask: &Ask) -> Result<Answer, String> {
    let path = socket().ok_or("there is no runtime folder")?;
    if let Ok(s) = UnixStream::connect(&path) {
        return exchange(s, ask);
    }
    std::process::Command::new(crate::fsops::own_program("memrium_plugins")).arg("serve").stdin(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())?;
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(30));
        if let Ok(s) = UnixStream::connect(&path) {
            return exchange(s, ask);
        }
    }
    Err("the extension host did not start".into())
}
