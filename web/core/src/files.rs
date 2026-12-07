//! Small helpers for the JSON files: private to the user, written whole and then put in place.

use serde::{de::DeserializeOwned, Serialize};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// The file's value, or the empty one where there is no file or it cannot be read.
pub fn read<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Like [`read`], but a file that is damaged is kept aside rather than written over later.
pub fn read_or_keep_aside<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(text) = std::fs::read(path) else { return T::default() };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        eprintln!("memrium web: {}: {e}", path.display());
        let _ = std::fs::rename(path, path.with_extension("broken"));
        T::default()
    })
}

pub fn write<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    static N: AtomicU64 = AtomicU64::new(0);
    let tmp = path.with_extension(format!("new{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let bytes = serde_json::to_vec(value).map_err(std::io::Error::other)?;
    let done = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp).and_then(|mut f| f.write_all(&bytes)).and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}
