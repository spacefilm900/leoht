//! A [`BrowseSource`] made of made-up photos, for tests of everything above the engine.
//!
//! It holds its photos in memory, orders and slices them the way a real source must, and counts
//! what it was asked so a test can check how much work a screen causes (the work-count tests of
//! the test strategy).

use std::sync::atomic::{AtomicUsize, Ordering};

use super::{BrowseSource, FolderEntry, PhotoEntry, SourceError};
use crate::errors::ErrorKind;
use crate::sort::{Sort, SortKey};

/// Made-up photos in folders, with counters.
#[derive(Debug, Default)]
pub struct FakeSource {
    photos: Vec<PhotoEntry>,
    failure: Option<ErrorKind>,
    window_calls: AtomicUsize,
    photos_served: AtomicUsize,
}

impl FakeSource {
    /// Folders with this many photos each, named `IMG_0001.jpg` and so on. Sizes and dates are
    /// scrambled by a fixed rule so the three sort orders all differ, and every `damaged_every`th
    /// photo (0 for none) is a damaged placeholder.
    #[must_use]
    pub fn new(folders: &[(&str, usize)], damaged_every: usize) -> Self {
        let mut photos = Vec::new();
        for (folder, count) in folders {
            for n in 1..=*count {
                let name = format!("IMG_{n:04}.jpg");
                let path = if folder.is_empty() {
                    name.clone()
                } else {
                    format!("{folder}/{name}")
                };
                // Multiplying by a prime and wrapping scrambles the order, repeatably.
                let scramble = (n as u64).wrapping_mul(2_654_435_761) % 1_000_003;
                photos.push(PhotoEntry {
                    path,
                    name,
                    size_bytes: 10_000 + scramble,
                    modified_unix_secs: 1_600_000_000
                        + i64::try_from((n as u64).wrapping_mul(40_503) % 99_991).unwrap_or(0),
                    placeholder: (damaged_every > 0 && n % damaged_every == 0)
                        .then_some(ErrorKind::DamagedPicture),
                });
            }
        }
        Self {
            photos,
            ..Self::default()
        }
    }

    /// A source whose every answer is this failure.
    #[must_use]
    pub fn failing(kind: ErrorKind) -> Self {
        Self {
            failure: Some(kind),
            ..Self::default()
        }
    }

    /// How many times [`BrowseSource::window`] was called.
    #[must_use]
    pub fn window_calls(&self) -> usize {
        self.window_calls.load(Ordering::Relaxed)
    }

    /// How many photos were returned by all calls to `window`.
    #[must_use]
    pub fn photos_served(&self) -> usize {
        self.photos_served.load(Ordering::Relaxed)
    }

    fn check(&self) -> Result<(), SourceError> {
        self.failure.map_or(Ok(()), |kind| {
            Err(SourceError {
                kind,
                detail: "fake_source_set_to_fail".to_owned(),
            })
        })
    }

    fn folder_of(path: &str) -> &str {
        path.rsplit_once('/').map_or("", |(folder, _)| folder)
    }

    /// The folder's photos in the given order: the reference every real source is held to.
    fn ordered(&self, folder: &str, sort: Sort) -> Vec<&PhotoEntry> {
        let mut list: Vec<&PhotoEntry> = self
            .photos
            .iter()
            .filter(|p| Self::folder_of(&p.path) == folder)
            .collect();
        list.sort_by(|a, b| {
            let primary = match sort.key {
                SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortKey::Date => a.modified_unix_secs.cmp(&b.modified_unix_secs),
                SortKey::Size => a.size_bytes.cmp(&b.size_bytes),
            };
            let primary = if sort.descending {
                primary.reverse()
            } else {
                primary
            };
            primary.then_with(|| a.path.cmp(&b.path))
        });
        list
    }
}

impl BrowseSource for FakeSource {
    fn folders(&self) -> Result<Vec<FolderEntry>, SourceError> {
        self.check()?;
        let mut counts = std::collections::BTreeMap::new();
        for photo in &self.photos {
            *counts.entry(Self::folder_of(&photo.path)).or_insert(0_u64) += 1;
        }
        Ok(counts
            .into_iter()
            .map(|(path, photo_count)| FolderEntry {
                path: path.to_owned(),
                photo_count,
            })
            .collect())
    }

    fn photo_count(&self, folder: &str) -> Result<usize, SourceError> {
        self.check()?;
        Ok(self
            .photos
            .iter()
            .filter(|p| Self::folder_of(&p.path) == folder)
            .count())
    }

    fn window(
        &self,
        folder: &str,
        sort: Sort,
        start: usize,
        len: usize,
    ) -> Result<Vec<PhotoEntry>, SourceError> {
        self.window_calls.fetch_add(1, Ordering::Relaxed);
        self.check()?;
        let out: Vec<PhotoEntry> = self
            .ordered(folder, sort)
            .into_iter()
            .skip(start)
            .take(len)
            .cloned()
            .collect();
        self.photos_served.fetch_add(out.len(), Ordering::Relaxed);
        Ok(out)
    }
}

#[cfg(test)]
#[path = "fake_tests.rs"]
mod tests;
