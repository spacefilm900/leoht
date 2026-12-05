//! The selected folder's photos as the session takes them in: its count, its rows, and each
//! thumbnail or placeholder, all for the current generation only.

use leoht_backend::{Command, Event};
use leoht_ui_model::{ErrorKind, TreeView};

use super::Session;
use crate::photos::FolderPhotos;

impl Session {
    /// Takes in news about photos (`Count`, `Rows`, `ThumbnailReady`, `ThumbnailPlaceholder`).
    pub(super) fn on_photo_news(&mut self, event: Event) -> Vec<Command> {
        match event {
            Event::Count {
                folder,
                generation,
                count,
            } => self.take_count(&folder, generation, count),
            Event::Rows {
                folder,
                generation,
                start,
                photos,
            } => {
                if let Some(mine) = self
                    .photos
                    .as_mut()
                    .filter(|p| p.is_for(&folder, generation))
                {
                    mine.take_rows(start, photos);
                }
                Vec::new()
            }
            Event::ThumbnailReady {
                path,
                edge,
                generation,
                file,
            } => {
                if let Some(mine) = self.current_photos(generation) {
                    mine.take_ready(&path, edge, &file);
                }
                Vec::new()
            }
            Event::ThumbnailPlaceholder {
                path,
                generation,
                kind,
            } => {
                if let Some(mine) = self.current_photos(generation) {
                    mine.take_placeholder(&path, kind);
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// A thumbnail file for `path` in `generation` could not be read: its tile says so rather
    /// than asking for it again every frame.
    pub fn thumbnail_unreadable(&mut self, path: &str, generation: u64) {
        if let Some(mine) = self.current_photos(generation) {
            mine.take_placeholder(path, ErrorKind::Unreadable);
        }
    }

    fn current_photos(&mut self, generation: u64) -> Option<&mut FolderPhotos> {
        self.photos
            .as_mut()
            .filter(|p| p.generation() == generation)
    }

    /// The selected folder's count: start (or refresh) its photos and ask for all their rows
    /// (one page for the thin slice; paging follows with the scalable engine). The same count
    /// keeps the tiles; if the folder's own photos changed, the rows are asked for again.
    fn take_count(&mut self, folder: &str, generation: u64, count: usize) -> Vec<Command> {
        let current = self.tree.as_ref().and_then(TreeView::selected);
        if generation != self.generation || current != Some(folder) {
            return Vec::new();
        }
        self.count = Some(count);
        let same = self
            .photos
            .as_ref()
            .is_some_and(|p| p.is_for(folder, generation) && p.len() == count);
        if same && !std::mem::take(&mut self.rows_stale) {
            return Vec::new();
        }
        if !same {
            self.rows_stale = false;
            self.photos = Some(FolderPhotos::new(folder, generation, count));
        }
        vec![Command::Rows {
            folder: folder.to_owned(),
            sort: self.sort,
            start: 0,
            len: count,
            generation,
        }]
    }
}
