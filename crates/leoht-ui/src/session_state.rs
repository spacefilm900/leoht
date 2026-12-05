//! What a session is in: how far the scan is, what the main area shows, and the small rules
//! about which news belongs to it and which folder to show first.

use leoht_backend::Event;
use leoht_ui_model::{ErrorKind, FolderTree, TreeView};

/// How far looking through the folder has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    /// Still looking; `found` photo files so far.
    Running {
        /// Photo files found so far.
        found: usize,
    },
    /// Finished.
    Done {
        /// Photos in the library.
        photos: u64,
        /// Of those, files that cannot be shown.
        damaged: u64,
    },
}

/// What the main area shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// Waiting for the first folder list.
    Loading,
    /// The folder could not be opened.
    Error(ErrorKind),
    /// No photos anywhere in the chosen folder.
    LibraryEmpty,
    /// The selected folder has no photos of its own.
    FolderEmpty,
    /// The selected folder and how many photos it has.
    Folder {
        /// Its name on screen.
        name: String,
        /// Photos directly in it.
        photos: usize,
    },
}

/// A window-level error and what it came from, which decides what clears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Failure {
    pub(super) kind: ErrorKind,
    /// The view whose question failed; `None` for the folder as a whole (opening, scanning,
    /// reading or saving the catalogue).
    pub(super) generation: Option<u64>,
}

/// The opening a piece of news is about, for the news that carries one.
pub(super) const fn opening_of(event: &Event) -> Option<u64> {
    match event {
        Event::Opened { opening, .. }
        | Event::Scanning { opening, .. }
        | Event::ScanFinished { opening, .. }
        | Event::Folders { opening, .. }
        | Event::Failed {
            opening,
            generation: None,
            ..
        } => Some(*opening),
        _ => None,
    }
}

/// The folder to show first when none is remembered: the first folder in the list, as shown,
/// that has photos of its own (so the first screen shows photos, not "No photos here"); if
/// every shown one is empty (photos only deeper down), the first with photos anywhere.
pub(super) fn first_with_photos(view: &TreeView) -> Option<String> {
    let tree = view.tree();
    view.rows()
        .into_iter()
        .find(|row| tree.node(&row.path).is_some_and(|n| n.direct > 0))
        .map(|row| row.path)
        .or_else(|| first_anywhere(tree, ""))
}

fn first_anywhere(tree: &FolderTree, path: &str) -> Option<String> {
    let node = tree.node(path)?;
    if node.direct > 0 {
        return Some(path.to_owned());
    }
    node.children
        .iter()
        .find_map(|child| first_anywhere(tree, child))
}
