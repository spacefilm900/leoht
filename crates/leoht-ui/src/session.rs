//! One opened folder as the window sees it: the folder list, what is selected, how far the
//! scan is, and the questions to send to the backend. No drawing here, so it is tested without
//! a window; the generation rule (ADR-0010) is enforced here.

use std::path::{Path, PathBuf};

use leoht_backend::{Command, Event};
use leoht_ui_model::tree::diff;

use crate::photos::FolderPhotos;
use leoht_ui_model::{Action, ErrorKind, FolderTree, Sort, Str, TreeEffect, TreeView};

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

/// One opened folder.
#[derive(Debug)]
pub struct Session {
    root: String,
    root_name: String,
    sort: Sort,
    tree: Option<TreeView>,
    /// The folder to select when the first list arrives (remembered from last time).
    wanted: Option<String>,
    scan: Scan,
    generation: u64,
    count: Option<usize>,
    notice: Option<Str>,
    error: Option<ErrorKind>,
    photos: Option<FolderPhotos>,
}

impl Session {
    /// Starts a session for `root` (a folder on disk) and returns the command that opens it.
    /// `selected` is the folder inside it to show first, if it is still there.
    #[must_use]
    pub fn open(
        root: &str,
        cache_dir: Option<String>,
        sort: Sort,
        selected: Option<String>,
    ) -> (Self, Command) {
        let root_name = Path::new(root)
            .file_name()
            .map_or_else(|| root.to_owned(), |n| n.to_string_lossy().into_owned());
        let session = Self {
            root: root.to_owned(),
            root_name,
            sort,
            tree: None,
            wanted: selected,
            scan: Scan::Running { found: 0 },
            generation: 0,
            count: None,
            notice: None,
            error: None,
            photos: None,
        };
        let command = Command::Open {
            root: root.to_owned(),
            cache_dir,
        };
        (session, command)
    }

    /// The folder on disk, as the operating system writes it.
    #[must_use]
    pub fn root(&self) -> &str {
        &self.root
    }

    /// What the top folder is called on screen.
    #[must_use]
    pub fn root_name(&self) -> &str {
        &self.root_name
    }

    /// The folder list, once it has arrived.
    #[must_use]
    pub const fn tree(&self) -> Option<&TreeView> {
        self.tree.as_ref()
    }

    /// How folders (and photos) are ordered.
    #[must_use]
    pub const fn sort(&self) -> Sort {
        self.sort
    }

    /// How far the scan is.
    #[must_use]
    pub const fn scan(&self) -> Scan {
        self.scan
    }

    /// The current generation: answers for any other are stale.
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// Photos directly in the selected folder, once the backend has said.
    #[must_use]
    pub const fn count(&self) -> Option<usize> {
        self.count
    }

    /// The selected folder's photos, once their count is known.
    #[must_use]
    pub const fn photos(&self) -> Option<&FolderPhotos> {
        self.photos.as_ref()
    }

    /// The selected folder's photos, to ask for thumbnails or forget dropped ones.
    pub const fn photos_mut(&mut self) -> Option<&mut FolderPhotos> {
        self.photos.as_mut()
    }

    /// Something to tell the user about a change they did not make (a folder disappeared).
    #[must_use]
    pub const fn notice(&self) -> Option<Str> {
        self.notice
    }

    /// Clears the notice once it has been read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
    }

    /// The window-level error to show, if any. Errors about one photo are drawn on its tile
    /// instead and never appear here.
    #[must_use]
    pub const fn error(&self) -> Option<ErrorKind> {
        self.error
    }

    /// What the main area shows.
    #[must_use]
    pub fn view(&self) -> View {
        let Some(tree) = &self.tree else {
            return match (self.error, self.scan) {
                (Some(kind), _) => View::Error(kind),
                (None, Scan::Done { .. }) => View::LibraryEmpty,
                (None, Scan::Running { .. }) => View::Loading,
            };
        };
        if tree.tree().is_empty() {
            return View::LibraryEmpty;
        }
        let Some(node) = tree.selected().and_then(|p| tree.tree().node(p)) else {
            return View::Loading;
        };
        if node.direct == 0 {
            return View::FolderEmpty;
        }
        View::Folder {
            name: node.name.clone(),
            photos: self
                .count
                .unwrap_or_else(|| usize::try_from(node.direct).unwrap_or(usize::MAX)),
        }
    }

    /// Takes in one event from the backend and returns what to ask next.
    pub fn on_event(&mut self, event: Event) -> Vec<Command> {
        match event {
            Event::Opened { .. } => {
                self.error = None;
                Vec::new()
            }
            Event::Scanning { found, .. } => {
                self.scan = Scan::Running { found };
                Vec::new()
            }
            Event::ScanFinished { photos, damaged } => {
                self.scan = Scan::Done { photos, damaged };
                Vec::new()
            }
            Event::Folders { folders } => self.take_folders(folders),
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
            Event::Failed {
                kind, generation, ..
            } => {
                // A failed question from a view the user has left is as stale as its answer.
                let stale = generation.is_some_and(|g| g != self.generation);
                if !kind.is_tile() && !stale {
                    self.error = Some(kind);
                }
                Vec::new()
            }
        }
    }

    fn current_photos(&mut self, generation: u64) -> Option<&mut FolderPhotos> {
        self.photos
            .as_mut()
            .filter(|p| p.generation() == generation)
    }

    /// The selected folder's count: start (or refresh) its photos and ask for all their rows
    /// (one page for the thin slice; paging follows with the scalable engine).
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
        if same {
            return Vec::new();
        }
        self.photos = Some(FolderPhotos::new(folder, generation, count));
        vec![Command::Rows {
            folder: folder.to_owned(),
            sort: self.sort,
            start: 0,
            len: count,
            generation,
        }]
    }

    fn take_folders(&mut self, folders: Vec<leoht_ui_model::FolderStat>) -> Vec<Command> {
        let fresh = FolderTree::build(folders, &self.root_name, self.sort);
        self.error = None;
        let before = self
            .tree
            .as_ref()
            .and_then(TreeView::selected)
            .map(str::to_owned);
        let view = match &mut self.tree {
            Some(view) => {
                let delta = diff(view.tree(), &fresh);
                if let Some(notice) = view.apply(&delta) {
                    self.notice = Some(notice);
                }
                view
            }
            None => self.tree.insert(TreeView::new(fresh)),
        };
        // Nothing selected yet (the first list, or every list so far was empty): the remembered
        // folder if it is there, else the top folder. The wish is kept until it can be met.
        if view.selected().is_none() {
            let wanted = self
                .wanted
                .clone()
                .unwrap_or_else(|| first_with_photos(view));
            if view.select(&wanted) == TreeEffect::Nothing {
                view.select("");
            }
            if view.selected().is_some() {
                self.wanted = None;
            }
        }
        if view.selected().map(str::to_owned) == before {
            // Same folder, but its photos may have changed: ask again in the same generation.
            self.ask_count()
        } else {
            self.selection_changed()
        }
    }

    /// A folder-list action (arrow keys); other actions do nothing here.
    pub fn handle(&mut self, action: Action) -> Vec<Command> {
        let effect = self
            .tree
            .as_mut()
            .map_or(TreeEffect::Nothing, |t| t.handle(action));
        self.after(effect)
    }

    /// Selects the folder at `path` (a click).
    pub fn select(&mut self, path: &str) -> Vec<Command> {
        let effect = self
            .tree
            .as_mut()
            .map_or(TreeEffect::Nothing, |t| t.select(path));
        self.after(effect)
    }

    /// Opens or closes the folder at `path` (a click on its arrow).
    pub fn toggle(&mut self, path: &str) -> Vec<Command> {
        let effect = self
            .tree
            .as_mut()
            .map_or(TreeEffect::Nothing, |t| t.toggle(path));
        self.after(effect)
    }

    /// Changes the order. The selection stays where it is; its photos are asked for again in
    /// the new order, as a new generation.
    pub fn set_sort(&mut self, sort: Sort) -> Vec<Command> {
        self.sort = sort;
        let Some(tree) = &mut self.tree else {
            return Vec::new();
        };
        tree.set_sort(sort);
        self.selection_changed()
    }

    /// The selected folder as a path on disk.
    #[must_use]
    pub fn selected_on_disk(&self) -> Option<PathBuf> {
        Some(self.on_disk(self.tree.as_ref()?.selected()?))
    }

    /// Where a library-relative path (`/` separators; empty for the top folder) is on disk.
    #[must_use]
    pub fn on_disk(&self, relative: &str) -> PathBuf {
        let mut path = PathBuf::from(&self.root);
        for part in relative.split('/').filter(|p| !p.is_empty()) {
            path.push(part);
        }
        path
    }

    fn after(&mut self, effect: TreeEffect) -> Vec<Command> {
        if effect == TreeEffect::Selected {
            self.selection_changed()
        } else {
            Vec::new()
        }
    }

    /// A new folder is selected: a new generation, so answers for the old one are dropped.
    fn selection_changed(&mut self) -> Vec<Command> {
        self.generation += 1;
        self.count = None;
        self.photos = None;
        let mut commands = vec![Command::CancelOlderThan {
            generation: self.generation,
        }];
        commands.extend(self.ask_count());
        commands
    }

    fn ask_count(&self) -> Vec<Command> {
        self.tree
            .as_ref()
            .and_then(TreeView::selected)
            .map(|folder| Command::Count {
                folder: folder.to_owned(),
                generation: self.generation,
            })
            .into_iter()
            .collect()
    }
}

/// The first folder in the list, as shown, that has photos of its own (so the first screen
/// after opening shows photos, not "No photos here"); the top folder if none is shown.
fn first_with_photos(view: &TreeView) -> String {
    view.rows()
        .into_iter()
        .find(|row| view.tree().node(&row.path).is_some_and(|n| n.direct > 0))
        .map(|row| row.path)
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
