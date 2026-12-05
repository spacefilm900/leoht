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
use leoht_ui_model::{BrowseSource, ErrorKind, FolderEntry, PhotoEntry, Sort, SourceError};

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
#[allow(clippy::unwrap_used, reason = "test code")]
mod tests {
    use leoht_core::{ContentHash, PhotoFormat, RelPath};

    use super::*;

    fn photo(path: &str, size: u64) -> Photo {
        Photo::new(RelPath::new(path).unwrap(), PhotoFormat::Jpeg, size, 0)
    }

    #[test]
    fn an_update_for_a_file_that_has_changed_since_is_ignored() {
        let mut source = CatalogSource::new(vec![photo("a.jpg", 2)]);
        let mut learned = photo("a.jpg", 1);
        learned.hash = Some(ContentHash::from_hex(&"ab".repeat(32)).unwrap());
        source.update(vec![learned.clone()]);
        assert_eq!(source.photo("a.jpg").unwrap().hash, None);
        learned.size_bytes = 2;
        source.update(vec![learned]);
        assert!(source.photo("a.jpg").unwrap().hash.is_some());
    }
}
