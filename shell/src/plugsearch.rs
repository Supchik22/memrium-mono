//! Launcher results from extensions (see ../../PLUGINS.md). The host is asked in the background, off the drawing
//! thread: the list is redone when the answer is there, as it is for search by meaning.

use memrium_core::plugins::{self, Answer, Ask, Hit, Outcome};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct State {
    query: String,
    hits: Vec<Hit>,
    done: bool,
}

pub struct PlugSearch {
    state: Arc<Mutex<State>>,
    generation: Arc<AtomicU64>,
    tx: Sender<String>,
}

/// Whether any extension is installed: the host is never started otherwise.
fn any_installed() -> bool {
    let base = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| crate::fsops::home().join(".local/share"));
    std::fs::read_dir(base.join("memrium/plugins")).is_ok_and(|mut d| d.next().is_some())
}

impl PlugSearch {
    pub fn new() -> PlugSearch {
        let state = Arc::new(Mutex::new(State::default()));
        let generation = Arc::new(AtomicU64::new(0));
        let (tx, rx) = channel::<String>();
        let (st, gen) = (state.clone(), generation.clone());
        std::thread::spawn(move || {
            while let Ok(mut q) = rx.recv() {
                // typing goes on: wait a moment and take the last query
                std::thread::sleep(Duration::from_millis(120));
                while let Ok(newer) = rx.try_recv() {
                    q = newer;
                }
                let hits = match plugins::ask(&Ask::Search { query: q.clone() }) {
                    Ok(Answer::Hits(h)) => h,
                    _ => Vec::new(),
                };
                let mut s = st.lock().unwrap();
                if s.query == q {
                    s.hits = hits;
                    s.done = true;
                    gen.fetch_add(1, Ordering::Relaxed);
                }
            }
        });
        PlugSearch { state, generation, tx }
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    /// The answer for `q`, when it has come; asks for it when it has not been asked.
    pub fn results(&self, q: &str) -> Vec<Hit> {
        let mut s = self.state.lock().unwrap();
        if s.query == q {
            return if s.done { s.hits.clone() } else { Vec::new() };
        }
        if !any_installed() {
            return Vec::new();
        }
        s.query = q.to_string();
        s.done = false;
        s.hits.clear();
        let _ = self.tx.send(q.to_string());
        Vec::new()
    }
}

/// What picking a hit does. Blocks: call it off the drawing thread.
pub fn activate(plugin: &str, id: &str) -> Outcome {
    match plugins::ask(&Ask::Activate { plugin: plugin.into(), id: id.into() }) {
        Ok(Answer::Outcome(o)) => o,
        _ => Outcome::Nothing,
    }
}
