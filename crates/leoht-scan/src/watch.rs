//! Filesystem watching (feature `watch`).
//!
//! This is only the raw platform watcher. Debouncing, applying changes to the
//! catalog and the periodic reconcile live in `leoht-library` (`Library::watch`,
//! ADR-0007).

use std::sync::mpsc::Sender;

use camino::Utf8Path;
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};

/// Starts watching `root` recursively and forwards raw events to `tx`.
/// Dropping the returned watcher stops watching.
///
/// # Errors
/// Returns the platform watcher's error if it cannot start.
pub fn watch_library(
    root: &Utf8Path,
    tx: Sender<notify::Result<Event>>,
) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event| {
        // The receiver may be gone during shutdown; that is not an error.
        let _ = tx.send(event);
    })?;
    watcher.watch(root.as_std_path(), RecursiveMode::Recursive)?;
    Ok(watcher)
}
