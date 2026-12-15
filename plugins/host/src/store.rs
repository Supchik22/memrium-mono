//! An extension's own storage: one file a key, in a folder of its own, only the host's hand on it.

use std::path::PathBuf;

/// All of one extension's keys and values together.
const QUOTA: u64 = 10 * 1024 * 1024;

#[derive(Clone)]
pub struct Store {
    pub dir: PathBuf,
}

/// The key as a file name: its bytes in hex, so that no key can name anything outside.
fn name(key: &str) -> Option<String> {
    (1..=100).contains(&key.len()).then(|| key.bytes().map(|b| format!("{b:02x}")).collect())
}

fn key(name: &str) -> Option<String> {
    let bytes: Option<Vec<u8>> = (0..name.len()).step_by(2).map(|i| u8::from_str_radix(name.get(i..i + 2)?, 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}

impl Store {
    pub fn get(&self, k: &str) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join(name(k)?)).ok()
    }

    fn used_besides(&self, skip: &str) -> u64 {
        let Ok(files) = std::fs::read_dir(&self.dir) else { return 0 };
        files.flatten().filter(|f| f.file_name() != skip).filter_map(|f| f.metadata().ok()).map(|m| m.len() + 512).sum()
    }

    /// False: the key is too long or there is no room.
    pub fn set(&self, k: &str, value: &[u8]) -> bool {
        let Some(n) = name(k) else { return false };
        if self.used_besides(&n) + value.len() as u64 > QUOTA {
            return false;
        }
        std::fs::create_dir_all(&self.dir).is_ok() && std::fs::write(self.dir.join(n), value).is_ok()
    }

    pub fn remove(&self, k: &str) {
        if let Some(n) = name(k) {
            let _ = std::fs::remove_file(self.dir.join(n));
        }
    }

    pub fn keys(&self, prefix: &str) -> Vec<String> {
        let Ok(files) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        let mut out: Vec<String> = files.flatten().filter_map(|f| key(f.file_name().to_str()?)).filter(|k| k.starts_with(prefix)).collect();
        out.sort();
        out
    }
}
