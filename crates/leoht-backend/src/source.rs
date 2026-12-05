//! [`CatalogSource`]: the first-slice [`BrowseSource`], answering from an in-memory copy of the
//! catalog's photo list.
//!
//! Fine up to roughly 20 000 photos, which is the size the thin slice is meant for (decision
//! of 2026-12-01); Phase 2.3 replaces it with windowed database queries behind the same trait.
//! It also keeps each photo's full catalog row, because the thumbnail service needs the format,
//! orientation and (once known) hash.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, PoisonError};

use leoht_core::Photo;
use leoht_ui_model::{
    BrowseSource, ErrorKind, FolderEntry, FolderStat, PhotoEntry, Sort, SourceError,
};

/// Distinct (folder, order) lists kept sorted; beyond this the cache is emptied.
const SORT_CACHE_LIMIT: usize = 8;

/// A snapshot of the catalog's photos, grouped by folder.
#[derive(Default)]
pub struct CatalogSource {
    by_folder: BTreeMap<String, Vec<PhotoEntry>>,
    rows: HashMap<String, Photo>,
    sorted: Mutex<HashMap<(String, Sort), Vec<PhotoEntry>>>,
}

/// What the grid shows for a photo.
fn entry(photo: &Photo) -> PhotoEntry {
    let placeholder = photo
        .damage
        .as_ref()
        .map(|d| ErrorKind::from_damage(d.kind))
        .or_else(|| ErrorKind::for_format(photo.format));
    PhotoEntry {
        path: photo.path.as_str().to_owned(),
        name: photo.path.file_name().to_owned(),
        size_bytes: photo.size_bytes,
        modified_unix_secs: photo.modified_unix_secs,
        placeholder,
    }
}

fn folder_of(photo: &Photo) -> String {
    photo
        .folder()
        .map_or_else(String::new, |f| f.as_str().to_owned())
}

impl CatalogSource {
    /// A snapshot of `photos`.
    #[must_use]
    pub fn new(photos: Vec<Photo>) -> Self {
        let mut source = Self::default();
        for photo in photos {
            source
                .by_folder
                .entry(folder_of(&photo))
                .or_default()
                .push(entry(&photo));
            source.rows.insert(photo.path.as_str().to_owned(), photo);
        }
        source
    }

    /// One entry per folder with photos directly in it, with the size and newest date the
    /// folder tree sorts by, in path order.
    #[must_use]
    pub fn folder_stats(&self) -> Vec<FolderStat> {
        self.by_folder
            .iter()
            .map(|(path, list)| FolderStat {
                path: path.clone(),
                photo_count: list.len() as u64,
                total_bytes: list.iter().map(|p| p.size_bytes).sum(),
                newest_unix_secs: list.iter().map(|p| p.modified_unix_secs).max().unwrap_or(0),
            })
            .collect()
    }

    /// The catalog row for a photo, for the thumbnail service.
    #[must_use]
    pub fn photo(&self, path: &str) -> Option<&Photo> {
        self.rows.get(path)
    }

    /// Why a photo cannot be drawn (damaged, or a format this version cannot decode), if so.
    #[must_use]
    pub fn placeholder(&self, path: &str) -> Option<ErrorKind> {
        self.rows.get(path).and_then(|p| entry(p).placeholder)
    }

    /// Replaces rows with newer versions (a hash learned, a photo found damaged). Photos not in
    /// the snapshot are ignored: the next reload decides what exists.
    pub fn update(&mut self, photos: Vec<Photo>) {
        for photo in photos {
            let key = photo.path.as_str().to_owned();
            // Only for the same file as the snapshot has: a row learned from a file that has
            // changed (or gone) since would bring back the old size and date.
            if !self
                .rows
                .get(&key)
                .is_some_and(|row| same_file(row, &photo))
            {
                continue;
            }
            if let Some(list) = self.by_folder.get_mut(&folder_of(&photo))
                && let Some(slot) = list.iter_mut().find(|e| e.path == key)
            {
                *slot = entry(&photo);
            }
            self.rows.insert(key, photo);
        }
        self.sorted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

/// True if two rows describe the same state of one file (same size and modification time), so
/// what was learned from one may be applied to the other.
#[must_use]
pub fn same_file(a: &Photo, b: &Photo) -> bool {
    a.path == b.path && a.size_bytes == b.size_bytes && a.modified_unix_secs == b.modified_unix_secs
}

impl BrowseSource for CatalogSource {
    fn folders(&self) -> Result<Vec<FolderEntry>, SourceError> {
        Ok(self
            .by_folder
            .iter()
            .map(|(path, list)| FolderEntry {
                path: path.clone(),
                photo_count: list.len() as u64,
            })
            .collect())
    }

    fn photo_count(&self, folder: &str) -> Result<usize, SourceError> {
        Ok(self.by_folder.get(folder).map_or(0, Vec::len))
    }

    fn window(
        &self,
        folder: &str,
        sort: Sort,
        start: usize,
        len: usize,
    ) -> Result<Vec<PhotoEntry>, SourceError> {
        let mut cache = self.sorted.lock().unwrap_or_else(PoisonError::into_inner);
        if cache.len() >= SORT_CACHE_LIMIT {
            cache.clear();
        }
        let list = cache.entry((folder.to_owned(), sort)).or_insert_with(|| {
            let mut list = self.by_folder.get(folder).cloned().unwrap_or_default();
            list.sort_by(|a, b| a.compare(b, sort));
            list
        });
        Ok(list.iter().skip(start).take(len).cloned().collect())
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "test code: a failed setup should stop the test"
)]
#[path = "source_tests.rs"]
mod source_tests;
