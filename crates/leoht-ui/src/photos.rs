//! The photos of the selected folder as the grid sees them: their entries (from `Rows`), and
//! each tile's state (loading, a thumbnail file, or a placeholder from the error table). Also
//! decides which thumbnails to ask for, so the work done for a frame is bounded by what is on
//! screen and just ahead (FR-BRW-02), whatever the folder's size.

use std::collections::HashMap;
use std::ops::Range;

use leoht_backend::{Command, Want};
use leoht_ui_model::{ErrorKind, PhotoEntry};

/// What one tile shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tile {
    /// Not ready yet.
    Loading,
    /// A thumbnail file on disk, made at `edge` pixels.
    Ready {
        /// The file.
        file: String,
        /// Its longest edge.
        edge: u32,
    },
    /// No picture: say why instead (never a blank tile, FR-BRW-10).
    Placeholder(ErrorKind),
}

/// The photos of one folder in one generation.
#[derive(Debug)]
pub struct FolderPhotos {
    folder: String,
    generation: u64,
    entries: Vec<Option<PhotoEntry>>,
    index: HashMap<String, usize>,
    asked: HashMap<String, u32>,
    tiles: HashMap<String, Tile>,
}

impl FolderPhotos {
    /// `count` photos of `folder` for view `generation`, none known yet.
    #[must_use]
    pub fn new(folder: &str, generation: u64, count: usize) -> Self {
        Self {
            folder: folder.to_owned(),
            generation,
            entries: vec![None; count],
            index: HashMap::new(),
            asked: HashMap::new(),
            tiles: HashMap::new(),
        }
    }

    /// True if these are `folder`'s photos for `generation`.
    #[must_use]
    pub fn is_for(&self, folder: &str, generation: u64) -> bool {
        self.folder == folder && self.generation == generation
    }

    /// The view these belong to.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Number of photos.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True if there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entry at `index`, once its row has arrived.
    #[must_use]
    pub fn entry(&self, index: usize) -> Option<&PhotoEntry> {
        self.entries.get(index)?.as_ref()
    }

    /// The tile at `index`.
    #[must_use]
    pub fn tile(&self, index: usize) -> Tile {
        let Some(entry) = self.entry(index) else {
            return Tile::Loading;
        };
        if let Some(kind) = entry.placeholder {
            return Tile::Placeholder(kind);
        }
        self.tiles
            .get(&entry.path)
            .cloned()
            .unwrap_or(Tile::Loading)
    }

    /// Takes in a window of entries starting at `start`. Entries past the count are ignored.
    pub fn take_rows(&mut self, start: usize, photos: Vec<PhotoEntry>) {
        for (offset, photo) in photos.into_iter().enumerate() {
            let at = start + offset;
            let Some(slot) = self.entries.get_mut(at) else {
                break;
            };
            // A refreshed window may hold another photo here now: forget the old one's place.
            if let Some(old) = slot.as_ref().filter(|old| old.path != photo.path) {
                self.index.remove(&old.path);
            }
            self.index.insert(photo.path.clone(), at);
            *slot = Some(photo);
        }
    }

    /// The thumbnail requests for the photos in `visible` (on screen) and `prefetch` (just
    /// ahead), at `edge` pixels: only for photos not yet asked for at that size, and never for
    /// photos the catalogue already knows cannot be shown.
    pub fn thumbnails_for(
        &mut self,
        visible: Range<usize>,
        prefetch: Range<usize>,
        edge: u32,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        for (range, want) in [(visible, Want::Visible), (prefetch, Want::Prefetch)] {
            let mut paths = Vec::new();
            for index in range {
                let Some(entry) = self.entries.get(index).and_then(Option::as_ref) else {
                    continue;
                };
                let done = self.asked.get(&entry.path).is_some_and(|&e| e >= edge);
                if entry.placeholder.is_none() && !done {
                    paths.push(entry.path.clone());
                }
            }
            for path in &paths {
                self.asked.insert(path.clone(), edge);
            }
            if !paths.is_empty() {
                commands.push(Command::Thumbnails {
                    paths,
                    edge,
                    want,
                    generation: self.generation,
                });
            }
        }
        commands
    }

    /// The index of the photo at `path`, if its row has arrived.
    #[must_use]
    pub fn index_of(&self, path: &str) -> Option<usize> {
        self.index.get(path).copied()
    }

    /// A thumbnail file is ready for `path`. Sizes are made separately and can finish in any
    /// order, so a smaller one never replaces a sharper one already there.
    pub fn take_ready(&mut self, path: &str, edge: u32, file: &str) {
        if let Some(Tile::Ready { edge: have, .. }) = self.tiles.get(path)
            && *have > edge
        {
            return;
        }
        self.tiles.insert(
            path.to_owned(),
            Tile::Ready {
                file: file.to_owned(),
                edge,
            },
        );
    }

    /// No thumbnail can be made for `path`; show why.
    pub fn take_placeholder(&mut self, path: &str, kind: ErrorKind) {
        self.tiles.insert(path.to_owned(), Tile::Placeholder(kind));
    }

    /// Forgets `path`'s tile (its picture was dropped from memory), so it is asked for again
    /// when it comes back into view.
    pub fn forget(&mut self, path: &str) {
        self.tiles.remove(path);
        self.asked.remove(path);
    }
}

#[cfg(test)]
#[path = "photos_tests.rs"]
mod tests;
