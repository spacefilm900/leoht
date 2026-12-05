//! One opened folder as the window sees it: the folder list, what is selected, how far the
//! scan is, and the questions to send to the backend. No drawing here, so it is tested without
//! a window; the generation rule (ADR-0010) is enforced here.

use camino::{Utf8Path, Utf8PathBuf};
use leoht_backend::{Command, Event};

#[path = "session_state.rs"]
mod state;
use leoht_ui_model::tree::diff;

use crate::photos::FolderPhotos;
use leoht_ui_model::{Action, ErrorKind, FolderTree, Sort, Str, TreeEffect, TreeView};
use state::{Failure, first_with_photos, opening_of};
pub use state::{Scan, View};

/// One opened folder.
#[derive(Debug)]
pub struct Session {
    root: String,
    root_name: String,
    sort: Sort,
    tree: Option<TreeView>,
    /// The folder remembered from last time, still to be selected when the scan finds it.
    wanted: Option<String>,
    /// True while the selection is one Leoht chose, not the user (the remembered folder may
    /// still replace it).
    chosen_by_default: bool,
    scan: Scan,
    /// Which opening this session is (see `leoht_backend` **Openings**): news from others is
    /// dropped.
    opening: u64,
    generation: u64,
    count: Option<usize>,
    notice: Option<Str>,
    error: Option<Failure>,
    photos: Option<FolderPhotos>,
}

impl Session {
    /// Starts a session for `root` (a folder on disk) and returns the command that opens it.
    /// `selected` is the folder inside it to show first, if it is still there. `opening` must be
    /// larger than the opening and every generation of any earlier session: this session's
    /// generations start from it, so no answer meant for an earlier one can match.
    #[must_use]
    pub fn open(
        root: &str,
        cache_dir: Option<String>,
        sort: Sort,
        selected: Option<String>,
        opening: u64,
    ) -> (Self, Command) {
        let root_name = Utf8Path::new(root)
            .file_name()
            .map_or_else(|| root.to_owned(), str::to_owned);
        let session = Self {
            root: root.to_owned(),
            root_name,
            sort,
            tree: None,
            wanted: selected,
            chosen_by_default: false,
            scan: Scan::Running { found: 0 },
            opening,
            generation: opening,
            count: None,
            notice: None,
            error: None,
            photos: None,
        };
        let command = Command::Open {
            root: root.to_owned(),
            cache_dir,
            opening,
        };
        (session, command)
    }

    /// A session for a folder that cannot be opened at all (its path is not valid UTF-8, so it
    /// cannot be handed on unchanged): only the error screen, which offers another folder.
    /// `opening` is used up so later sessions still count on from it.
    #[must_use]
    pub fn not_opened(kind: ErrorKind, opening: u64) -> Self {
        let (mut session, _) = Self::open("", None, Sort::default(), None, opening);
        session.error = Some(Failure {
            kind,
            generation: None,
        });
        session
    }

    /// The folder on disk, as the operating system writes it (empty if it was never opened).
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

    /// The remembered folder not found yet (it is selected when the scan finds it).
    #[must_use]
    pub fn pending_selection(&self) -> Option<&str> {
        self.wanted.as_deref()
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
    pub fn error(&self) -> Option<ErrorKind> {
        self.error.map(|f| f.kind)
    }

    /// What the main area shows.
    #[must_use]
    pub fn view(&self) -> View {
        // An error is shown even with a folder list on screen (the list stays beside it), so a
        // failure is never hidden behind what was read before it.
        if let Some(failure) = self.error {
            return View::Error(failure.kind);
        }
        let Some(tree) = self.tree.as_ref().filter(|t| !t.tree().is_empty()) else {
            return match self.scan {
                Scan::Done { .. } => View::LibraryEmpty,
                Scan::Running { .. } => View::Loading,
            };
        };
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
        // News about a folder opened before this one (0 is the backend itself, owned by none).
        if opening_of(&event).is_some_and(|o| o != self.opening && o != 0) {
            return Vec::new();
        }
        match event {
            Event::Opened { .. } => {
                self.error = None;
                Vec::new()
            }
            Event::Scanning { found, .. } => {
                self.scan = Scan::Running { found };
                Vec::new()
            }
            Event::ScanFinished {
                photos, damaged, ..
            } => {
                self.scan = Scan::Done { photos, damaged };
                // A whole scan worked, so the folder as a whole is fine again.
                self.error = self.error.filter(|f| f.generation.is_some());
                self.give_up_wanted();
                Vec::new()
            }
            Event::Folders { folders, .. } => self.take_folders(folders),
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
                    self.error = Some(Failure { kind, generation });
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
        // A list read again says nothing about whether a failed scan or save recovered, so it
        // never clears an error.
        let fresh = FolderTree::build(folders, &self.root_name, self.sort);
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
        // The remembered folder as soon as the scan finds it, unless the user has chosen one
        // since; until then (and if it never comes) the first folder with photos of its own.
        let unchosen = view.selected().is_none() || self.chosen_by_default;
        if let Some(wanted) = self.wanted.as_deref().filter(|_| unchosen)
            && view.select(wanted) != TreeEffect::Nothing
        {
            self.wanted = None;
            self.chosen_by_default = false;
        } else if view.selected().is_none()
            && let Some(first) = first_with_photos(view)
        {
            view.select(&first);
            self.chosen_by_default = true;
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
    pub fn selected_on_disk(&self) -> Option<Utf8PathBuf> {
        Some(self.on_disk(self.tree.as_ref()?.selected()?))
    }

    /// Where a library-relative path (`/` separators; empty for the top folder) is on disk.
    #[must_use]
    pub fn on_disk(&self, relative: &str) -> Utf8PathBuf {
        let mut path = Utf8PathBuf::from(&self.root);
        for part in relative.split('/').filter(|p| !p.is_empty()) {
            path.push(part);
        }
        path
    }

    /// The remembered folder is not coming: the scan has finished without it.
    fn give_up_wanted(&mut self) {
        let found = self
            .wanted
            .as_deref()
            .is_some_and(|w| self.tree.as_ref().is_some_and(|t| t.tree().contains(w)));
        if !found {
            self.wanted = None;
        }
    }

    /// After something the user did in the list: their choice replaces any remembered one.
    fn after(&mut self, effect: TreeEffect) -> Vec<Command> {
        if effect == TreeEffect::Selected {
            self.wanted = None;
            self.chosen_by_default = false;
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
        // A question about the folder left behind no longer matters.
        self.error = self.error.filter(|f| f.generation.is_none());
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

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
