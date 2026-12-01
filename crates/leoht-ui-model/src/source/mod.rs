//! [`BrowseSource`]: the one way the UI reads photos (ADR-0010).
//!
//! The grid and the folder list ask a source for folders, counts and *windows* of photos, in an
//! order the caller names. The first slice answers from the whole catalog held in memory; the
//! scalable engine (Phase 2.3) answers from windowed database queries behind the same trait, so
//! the screens above it do not change. [`fake::FakeSource`] serves tests with no files at all.
//!
//! Everything crossing this trait is plain owned data: strings, numbers and enums.

pub mod fake;

use std::cmp::Ordering;

use crate::errors::ErrorKind;
use crate::sort::{Sort, SortKey};

/// A folder that has photos directly inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEntry {
    /// Library-relative path with `/` separators; empty for the library's top folder.
    pub path: String,
    /// Photos directly in this folder (not counting folders inside it).
    pub photo_count: u64,
}

/// One photo as the grid needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoEntry {
    /// Library-relative path with `/` separators: the photo's identity.
    pub path: String,
    /// The file name, for captions and screen readers.
    pub name: String,
    /// File size in bytes.
    pub size_bytes: u64,
    /// Last-modified time, seconds since the Unix epoch.
    pub modified_unix_secs: i64,
    /// Why this photo cannot be drawn, or `None` if it can. Never a blank tile (FR-BRW-10).
    pub placeholder: Option<ErrorKind>,
}

impl PhotoEntry {
    /// How two photos are ordered under `sort`: by the key (names ignoring case), reversed if
    /// descending, then by path ascending so equal keys never swap between runs. Every source
    /// uses this one rule, so they agree.
    #[must_use]
    pub fn compare(&self, other: &Self, sort: Sort) -> Ordering {
        let by_key = match sort.key {
            SortKey::Name => self.name.to_lowercase().cmp(&other.name.to_lowercase()),
            SortKey::Date => self.modified_unix_secs.cmp(&other.modified_unix_secs),
            SortKey::Size => self.size_bytes.cmp(&other.size_bytes),
        };
        let by_key = if sort.descending {
            by_key.reverse()
        } else {
            by_key
        };
        by_key.then_with(|| self.path.cmp(&other.path))
    }
}

/// A source could not answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("browse source failed ({kind:?}): {detail}")]
pub struct SourceError {
    /// What to tell the user, from the error table.
    pub kind: ErrorKind,
    /// Technical detail for logs; never shown on screen.
    pub detail: String,
}

/// Where the UI gets folders and photos. Object safe: the front end holds a `Box<dyn BrowseSource>`.
///
/// A folder is named by its library-relative path (empty for the top). Photos are those directly
/// in the folder, like Finder's list; a folder's inner folders are separate entries.
pub trait BrowseSource: Send {
    /// Every folder that has photos directly in it, in path order.
    ///
    /// # Errors
    /// The source could not read its data.
    fn folders(&self) -> Result<Vec<FolderEntry>, SourceError>;

    /// How many photos are directly in `folder`.
    ///
    /// # Errors
    /// The source could not read its data.
    fn photo_count(&self, folder: &str) -> Result<usize, SourceError>;

    /// Up to `len` photos of `folder`, in `sort` order, starting at position `start`. Asking
    /// past the end gives fewer photos, or none. Equal keys are ordered by path.
    ///
    /// # Errors
    /// The source could not read its data.
    fn window(
        &self,
        folder: &str,
        sort: Sort,
        start: usize,
        len: usize,
    ) -> Result<Vec<PhotoEntry>, SourceError>;
}
