//! The trial's promise that Leoht only reads (ADR-0010 section 10): the size and modification
//! time of every file in the chosen folder are recorded the first time Leoht opens it, kept in
//! the trial's `data/` folder, and compared again when the user asks for the trial details.
//! Runs on a thread of its own, never on the drawing thread.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

/// Size in bytes and modification time (nanoseconds since 1970) of one file.
pub type Stamp = (u64, i128);

/// Every file under a folder, by `/`-separated relative path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The folder, as the operating system writes it.
    pub root: String,
    /// The files.
    pub files: BTreeMap<String, Stamp>,
}

/// How a folder compares with its first snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    /// Files compared.
    pub files: usize,
    /// Files whose size or date changed, that appeared or that went, in path order.
    pub changed: Vec<String>,
}

impl Comparison {
    /// True if nothing changed.
    #[must_use]
    pub fn unchanged(&self) -> bool {
        self.changed.is_empty()
    }
}

/// Records every file under `root` (hidden files too; symbolic links are not followed).
///
/// # Errors
/// If `root` or a folder inside it cannot be read.
pub fn snapshot(root: &Path) -> io::Result<Snapshot> {
    let mut files = BTreeMap::new();
    walk(root, "", &mut files)?;
    Ok(Snapshot {
        root: root.to_string_lossy().into_owned(),
        files,
    })
}

fn walk(dir: &Path, prefix: &str, files: &mut BTreeMap<String, Stamp>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(&entry.path(), &rel, files)?;
        } else if kind.is_file() {
            let meta = entry.metadata()?;
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| i128::try_from(d.as_nanos()).unwrap_or(i128::MAX));
            files.insert(rel, (meta.len(), modified));
        }
    }
    Ok(())
}

/// Compares `now` with `before`.
#[must_use]
pub fn compare(before: &Snapshot, now: &Snapshot) -> Comparison {
    let mut changed: Vec<String> = before
        .files
        .iter()
        .filter(|(path, stamp)| now.files.get(*path) != Some(stamp))
        .map(|(path, _)| path.clone())
        .collect();
    changed.extend(
        now.files
            .keys()
            .filter(|path| !before.files.contains_key(*path))
            .cloned(),
    );
    changed.sort();
    Comparison {
        files: before.files.len().max(now.files.len()),
        changed,
    }
}

/// The file the first snapshot of a folder is kept in, inside `data_dir`.
#[must_use]
pub fn snapshot_file(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("folder-check.json")
}

/// Reads the kept snapshot, if it is for `root`.
#[must_use]
pub fn read_kept(data_dir: &Path, root: &str) -> Option<Snapshot> {
    let text = std::fs::read_to_string(snapshot_file(data_dir)).ok()?;
    let kept: Snapshot = serde_json::from_str(&text).ok()?;
    (kept.root == root).then_some(kept)
}

/// Records `root` and keeps it, unless a snapshot of the same folder is already kept (so the
/// comparison covers every run since the first). Returns the kept snapshot.
///
/// # Errors
/// If the folder cannot be read or the snapshot cannot be written.
pub fn keep_first(data_dir: &Path, root: &Path) -> io::Result<Snapshot> {
    let root_text = root.to_string_lossy().into_owned();
    if let Some(kept) = read_kept(data_dir, &root_text) {
        return Ok(kept);
    }
    let first = snapshot(root)?;
    let text = serde_json::to_string(&first).map_err(io::Error::other)?;
    crate::system::write_atomically(&snapshot_file(data_dir), &text)?;
    Ok(first)
}

#[cfg(test)]
#[path = "folder_check_tests.rs"]
mod tests;
