//! What a front end says to the backend and what the backend says back.
//!
//! Plain owned data only: strings, numbers, enums and vectors, with no UI types, lifetimes or
//! generics, so a second front end (a native Swift one, ADR-0010 section 11) can use the same
//! messages. Paths are library-relative with `/` separators, except where a field says it is a
//! file on disk.
//!
//! **Generations.** The front end numbers its views: every change of folder or sort order starts
//! a new generation. Questions carry the generation they belong to and every answer echoes it,
//! so an answer that arrives after the user has moved on is recognised and dropped.
//!
//! **Openings.** Each [`Command::Open`] carries a number the front end chooses, larger than any
//! it used before (and than any generation it used before, so one counter can serve both).
//! News about an opened folder (opened, scanning, finished, folders, a failure of the folder as
//! a whole) echoes it, so news from a folder the user has left is recognised and dropped even
//! when it arrives after the new folder's first news.

use leoht_ui_model::{ErrorKind, FolderStat, PhotoEntry, Sort};

/// How badly the front end wants a thumbnail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// It is on screen now.
    Visible,
    /// It is in the margin just ahead of the screen.
    Prefetch,
}

/// A request from the front end. Sending never blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Open the folder at `root` (a path on disk) and look through it. `cache_dir` overrides
    /// where Leoht keeps its working files (ADR-0006); `None` uses the default.
    Open {
        /// The folder of photos, as the operating system writes it.
        root: String,
        /// Where to keep working files, or the default place.
        cache_dir: Option<String>,
        /// Which opening this is (see **Openings** above).
        opening: u64,
    },
    /// Look through the opened folder again for changes.
    Rescan,
    /// How many photos are directly in `folder`.
    Count {
        /// Library-relative folder; empty for the top folder.
        folder: String,
        /// The view asking.
        generation: u64,
    },
    /// A window of `folder`'s photos in `sort` order.
    Rows {
        /// Library-relative folder; empty for the top folder.
        folder: String,
        /// The order wanted.
        sort: Sort,
        /// Position of the first photo wanted.
        start: usize,
        /// Most photos wanted.
        len: usize,
        /// The view asking.
        generation: u64,
    },
    /// Thumbnails for these photos.
    Thumbnails {
        /// Library-relative paths.
        paths: Vec<String>,
        /// Longest edge wanted, in pixels.
        edge: u32,
        /// How badly they are wanted.
        want: Want,
        /// The view asking.
        generation: u64,
    },
    /// Forget waiting thumbnail work from views older than this generation.
    CancelOlderThan {
        /// The oldest generation still wanted.
        generation: u64,
    },
    /// Stop everything and finish.
    Shutdown,
}

impl Command {
    /// The view a question belongs to; `None` for commands that are not questions.
    #[must_use]
    pub const fn generation(&self) -> Option<u64> {
        match self {
            Self::Count { generation, .. }
            | Self::Rows { generation, .. }
            | Self::Thumbnails { generation, .. }
            | Self::CancelOlderThan { generation } => Some(*generation),
            Self::Open { .. } | Self::Rescan | Self::Shutdown => None,
        }
    }
}

/// News from the backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The folder was opened; looking through it starts now.
    Opened {
        /// The opening this is about.
        opening: u64,
        /// The folder, as the operating system writes it.
        root: String,
    },
    /// Looking through the folder: how far it is.
    Scanning {
        /// The opening this is about.
        opening: u64,
        /// Photo files found so far.
        found: usize,
        /// Photos listed so far (they can be browsed already).
        committed: usize,
    },
    /// Looking through the folder finished.
    ScanFinished {
        /// The opening this is about.
        opening: u64,
        /// Photos in the library now.
        photos: u64,
        /// Of those, files that could not be read.
        damaged: u64,
    },
    /// The folders that have photos, with their counts, sizes and newest dates (what the folder
    /// tree is built and sorted from). Sent whenever the list changes.
    Folders {
        /// The opening this is about.
        opening: u64,
        /// The folders, in path order.
        folders: Vec<FolderStat>,
    },
    /// The answer to [`Command::Count`].
    Count {
        /// The folder asked about.
        folder: String,
        /// The view that asked.
        generation: u64,
        /// Photos directly in it.
        count: usize,
    },
    /// The answer to [`Command::Rows`].
    Rows {
        /// The folder asked about.
        folder: String,
        /// The view that asked.
        generation: u64,
        /// Position of the first photo returned.
        start: usize,
        /// The photos.
        photos: Vec<PhotoEntry>,
    },
    /// A thumbnail is ready as a picture file on disk.
    ThumbnailReady {
        /// Which photo.
        path: String,
        /// The size made.
        edge: u32,
        /// The view that asked.
        generation: u64,
        /// The thumbnail file, an absolute path on disk.
        file: String,
    },
    /// No thumbnail can be made for this photo; draw this placeholder instead.
    ThumbnailPlaceholder {
        /// Which photo.
        path: String,
        /// The view that asked.
        generation: u64,
        /// Why, from the error table.
        kind: ErrorKind,
    },
    /// Something went wrong that the user should be told about.
    Failed {
        /// The opening the failure belongs to; 0 for the backend itself (a thread that would
        /// not start), which no opening owns.
        opening: u64,
        /// The view whose question failed, so a late failure can be dropped like any other late
        /// answer; `None` for a failure of the backend as a whole (opening, scanning, saving).
        generation: Option<u64>,
        /// What to tell them, from the error table.
        kind: ErrorKind,
        /// Technical detail for logs; never shown on screen.
        detail: String,
    },
}
