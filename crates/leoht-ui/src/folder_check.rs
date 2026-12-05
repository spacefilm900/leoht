//! The trial's promise that Leoht only reads (ADR-0010 section 10): the size and modification
//! time of every file in the chosen folder are recorded the first time Leoht opens it, kept in
//! the trial's `data/` folder (one record per folder), and compared again when the user asks
//! for the trial details. Runs on a thread of its own, never on the drawing thread.

use std::collections::BTreeMap;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use camino::{Utf8Path, Utf8PathBuf};
use serde::{Deserialize, Serialize};

/// Size in bytes and modification time (signed nanoseconds since 1970) of one file.
pub type Stamp = (u64, i128);

/// Every file under a folder, by `/`-separated relative path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// The folder, as Leoht was given it.
    pub root: String,
    /// The files.
    pub files: BTreeMap<String, Stamp>,
}

/// Why the check could not be made.
#[derive(Debug)]
pub enum CheckError {
    /// A folder, a file's details or the record could not be read or written.
    Io(io::Error),
    /// A name in the folder is not UTF-8, so it cannot be recorded without changing it.
    NotUtf8(std::path::PathBuf),
    /// The kept record cannot be used.
    Damaged(Damage),
    /// The folder is, holds or lies inside Leoht's own working folder, so checking it would
    /// write into it.
    Overlaps,
}

/// What is wrong with a kept record.
#[derive(Debug)]
pub enum Damage {
    /// It is not a record.
    Unreadable(serde_json::Error),
    /// It is the record of another folder (named here).
    OtherFolder(String),
    /// It went between being found and being read.
    Vanished,
}

impl std::fmt::Display for CheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never shown to the user (the report says the check failed), so no strings table.
        std::fmt::Debug::fmt(self, f)
    }
}

impl std::error::Error for CheckError {}

impl From<io::Error> for CheckError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// How a folder compares with its first snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    /// Distinct paths compared (in either snapshot).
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

/// True if `root` is, holds or lies inside `data_dir` (Leoht's own working folder), or if
/// either cannot be resolved (so a link cannot hide an overlap: this fails closed).
#[must_use]
pub fn overlaps(root: &Utf8Path, data_dir: &Utf8Path) -> bool {
    match (resolved(root), resolved(data_dir)) {
        (Some(root), Some(data)) => data.starts_with(&root) || root.starts_with(&data),
        _ => true,
    }
}

/// `path` with every link resolved, even if its last parts do not exist yet: the nearest
/// existing folder above it is resolved and the rest added back. `None` if that fails.
fn resolved(path: &Utf8Path) -> Option<std::path::PathBuf> {
    let mut missing = Vec::new();
    let mut here = path;
    loop {
        if let Ok(real) = here.as_std_path().canonicalize() {
            return Some(missing.iter().rev().fold(real, |p, part| p.join(part)));
        }
        missing.push(here.file_name()?);
        here = here.parent()?;
    }
}

/// Records every file under `root` (hidden files too; symbolic links are not followed).
///
/// # Errors
/// If `root` or a folder inside it cannot be read, or a name in it is not UTF-8.
pub fn snapshot(root: &Utf8Path) -> Result<Snapshot, CheckError> {
    let mut files = BTreeMap::new();
    walk(root.as_std_path(), "", &mut files)?;
    Ok(Snapshot {
        root: root.as_str().to_owned(),
        files,
    })
}

fn walk(
    dir: &std::path::Path,
    prefix: &str,
    files: &mut BTreeMap<String, Stamp>,
) -> Result<(), CheckError> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| CheckError::NotUtf8(path.clone()))?;
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(&path, &rel, files)?;
        } else if kind.is_file() {
            let meta = entry.metadata()?;
            files.insert(rel, (meta.len(), nanos(meta.modified()?)));
        }
    }
    Ok(())
}

/// Signed nanoseconds since 1970, so times before 1970 stay apart.
fn nanos(time: std::time::SystemTime) -> i128 {
    let wide = |d: std::time::Duration| i128::try_from(d.as_nanos()).unwrap_or(i128::MAX);
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => wide(after),
        Err(before) => -wide(before.duration()),
    }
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
    let only_now: Vec<String> = now
        .files
        .keys()
        .filter(|path| !before.files.contains_key(*path))
        .cloned()
        .collect();
    let files = before.files.len() + only_now.len();
    changed.extend(only_now);
    changed.sort();
    Comparison { files, changed }
}

/// The file the first snapshot of `root` is kept in, inside `data_dir`: one file per folder,
/// named by a hash of its path (the record inside says which folder it is).
#[must_use]
pub fn baseline_file(data_dir: &Utf8Path, root: &Utf8Path) -> Utf8PathBuf {
    // FNV-1a: stable across Rust releases, unlike the standard library's hasher.
    let hash = root
        .as_str()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    data_dir
        .join("folder-check")
        .join(format!("{hash:016x}.json"))
}

/// Reads the kept snapshot of `root`; `Ok(None)` only if there is none.
///
/// # Errors
/// If the record exists but cannot be read, or holds another folder.
pub fn read_kept(data_dir: &Utf8Path, root: &Utf8Path) -> Result<Option<Snapshot>, CheckError> {
    let text = match std::fs::read_to_string(baseline_file(data_dir, root)) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let kept: Snapshot =
        serde_json::from_str(&text).map_err(|e| CheckError::Damaged(Damage::Unreadable(e)))?;
    if kept.root != root.as_str() {
        return Err(CheckError::Damaged(Damage::OtherFolder(kept.root)));
    }
    Ok(Some(kept))
}

/// Records `root` and keeps it, unless a snapshot of the same folder is already kept (so the
/// comparison covers every run since the first). The first writer wins, even across threads
/// and app instances: the record is linked into place, which fails if one is already there.
/// Returns the kept snapshot. Refuses a folder that overlaps `data_dir`, before writing.
///
/// # Errors
/// If the folder overlaps `data_dir` or cannot be read, or the record cannot be read or
/// written.
pub fn keep_first(data_dir: &Utf8Path, root: &Utf8Path) -> Result<Snapshot, CheckError> {
    static WRITER: AtomicU64 = AtomicU64::new(0);
    if overlaps(root, data_dir) {
        return Err(CheckError::Overlaps);
    }
    if let Some(kept) = read_kept(data_dir, root)? {
        return Ok(kept);
    }
    let first = snapshot(root)?;
    let file = baseline_file(data_dir, root);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let own = file.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        WRITER.fetch_add(1, Ordering::Relaxed)
    ));
    let text = serde_json::to_string(&first).map_err(io::Error::other)?;
    std::fs::write(&own, text)?;
    let linked = std::fs::hard_link(&own, &file);
    let _ = std::fs::remove_file(&own);
    match linked {
        Ok(()) => Ok(first),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            read_kept(data_dir, root)?.ok_or(CheckError::Damaged(Damage::Vanished))
        }
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
#[path = "folder_check_tests.rs"]
mod tests;
