//! One opened folder as the web view sees it (the Tauri counterpart of `leoht-ui`'s `Session`):
//! the folder list, what is selected, and the questions for the backend. No Tauri and no
//! threads, so it is tested with plain values. Tree, keys and counts come from `TreeView`; the
//! generation rule is the backend's (ADR-0010): a new selected folder starts a new generation,
//! and answers for an older one are dropped. This file only routes.

use leoht_backend::{Command, Event};
use leoht_ui_model::strings::{scan_done_status, scan_running_status};
use leoht_ui_model::tree::diff;
use leoht_ui_model::{Action, FolderTree, Sort, TreeEffect, TreeView};

use crate::dto::{FolderView, ScanState, TreeRow, UiEvent};
use crate::names::display_name;
pub use crate::present::Out;
use crate::present::{self, Covers};

/// One opened folder.
#[derive(Debug)]
pub struct View {
    root_name: String,
    opening: u64,
    generation: u64,
    sort: Sort,
    tree: Option<TreeView>,
    /// The folder to select once the scan finds it (a remembered or requested one).
    wanted: Option<String>,
    count: Option<usize>,
    /// Cover photos of the subfolder tiles.
    covers: Covers,
}

impl View {
    /// Starts a view of `root` (a folder on disk) and returns the command that opens it.
    /// `opening` must be larger than every opening and generation used before.
    #[must_use]
    pub fn open(
        root: &str,
        cache_dir: Option<String>,
        wanted: Option<String>,
        opening: u64,
    ) -> (Self, Command) {
        let root_name = camino::Utf8Path::new(root)
            .file_name()
            .map_or_else(|| root.to_owned(), str::to_owned);
        let view = Self {
            root_name,
            opening,
            generation: opening,
            sort: Sort::default(),
            tree: None,
            wanted,
            count: None,
            covers: Covers::default(),
        };
        let command = Command::Open {
            root: root.to_owned(),
            cache_dir,
            opening,
        };
        (view, command)
    }

    /// The current generation (thumbnail and row questions carry it).
    #[must_use]
    pub const fn generation(&self) -> u64 {
        self.generation
    }

    /// The selected folder, if any.
    #[must_use]
    pub fn selected(&self) -> Option<&str> {
        self.tree.as_ref().and_then(TreeView::selected)
    }

    /// Handles news from the backend. Thumbnail news is not handled here (see `thumbs`).
    pub fn on_event(&mut self, event: Event) -> Out {
        let mut out = Out::default();
        match event {
            Event::Opened { opening, .. } if opening == self.opening => {
                out.ui.push(UiEvent::Opened(display_name(&self.root_name)));
            }
            Event::Scanning { opening, found, .. } if opening == self.opening => {
                let found = found as u64;
                out.ui.push(UiEvent::Scan(ScanState {
                    done: false,
                    photos: found,
                    damaged: 0,
                    status: scan_running_status(found),
                }));
            }
            Event::ScanFinished {
                opening,
                photos,
                damaged,
            } if opening == self.opening => {
                out.ui.push(UiEvent::Scan(ScanState {
                    done: true,
                    photos,
                    damaged,
                    status: scan_done_status(photos),
                }));
                // The last photos were written after the last count was taken: count once more
                // so the grid's length is the finished scan's, not a batch behind.
                out.commands.extend(self.count_question());
            }
            Event::Folders { opening, folders } if opening == self.opening => {
                let tree = FolderTree::build(folders, &self.root_name, self.sort);
                self.folders_changed(tree, &mut out);
            }
            Event::Count {
                folder,
                generation,
                count,
            } if generation == self.generation && self.selected() == Some(folder.as_str()) => {
                self.count = Some(count);
                out.ui.extend(self.folder_view().map(UiEvent::Folder));
            }
            Event::Rows {
                folder,
                generation,
                start,
                photos,
            } if generation == self.generation => {
                self.rows_arrived(&folder, start, photos, &mut out);
            }
            Event::Failed {
                opening,
                generation,
                kind,
                ..
            } if (opening == self.opening || opening == 0)
                && generation.is_none_or(|g| g == self.generation) =>
            {
                out.ui.push(UiEvent::Failure(kind.into()));
            }
            _ => {}
        }
        out
    }

    /// The user picked a folder in the list or a subfolder tile.
    pub fn select(&mut self, path: &str) -> Out {
        let effect = self
            .tree
            .as_mut()
            .map_or(TreeEffect::Nothing, |t| t.select(path));
        self.after(effect)
    }

    /// The user opened or closed a folder in the list.
    pub fn toggle(&mut self, path: &str) -> Out {
        let effect = self
            .tree
            .as_mut()
            .map_or(TreeEffect::Nothing, |t| t.toggle(path));
        self.after(effect)
    }

    /// A folder-list key (Up, Down, Left, Right), as a model action.
    pub fn key(&mut self, action: Action) -> Out {
        let effect = self
            .tree
            .as_mut()
            .map_or(TreeEffect::Nothing, |t| t.handle(action));
        self.after(effect)
    }

    /// The question for a window of the selected folder's photos, if `generation` is current.
    #[must_use]
    pub fn rows(&self, generation: u64, start: usize, len: usize) -> Option<Command> {
        let folder = self.selected()?;
        (generation == self.generation).then(|| Command::Rows {
            folder: folder.to_owned(),
            sort: self.sort,
            start,
            len,
            generation,
        })
    }

    fn after(&mut self, effect: TreeEffect) -> Out {
        let mut out = Out::default();
        match effect {
            TreeEffect::Nothing => {}
            TreeEffect::Reshaped => out.ui.push(self.tree_event()),
            TreeEffect::Selected => {
                self.wanted = None;
                out.ui.push(self.tree_event());
                self.selection_changed(&mut out);
            }
        }
        out
    }

    fn folders_changed(&mut self, tree: FolderTree, out: &mut Out) {
        let Some(view) = self.tree.as_mut() else {
            let mut view = TreeView::new(tree);
            let first = self
                .wanted
                .clone()
                .filter(|w| view.tree().contains(w))
                .unwrap_or_default();
            let selected = view.select(&first) == TreeEffect::Selected;
            self.tree = Some(view);
            out.ui.push(self.tree_event());
            if selected {
                self.selection_changed(out);
            }
            return;
        };
        let before = view.selected().and_then(|s| view.tree().node(s)).cloned();
        view.apply(&diff(view.tree(), &tree));
        let wanted_found = self
            .wanted
            .as_ref()
            .is_some_and(|w| view.tree().contains(w));
        if wanted_found && let Some(wanted) = self.wanted.take() {
            view.select(&wanted);
        }
        if view.selected().is_none() {
            // Nothing selected yet (the first list was empty): select as on the first list.
            let first = self.wanted.take().filter(|w| view.tree().contains(w));
            view.select(&first.unwrap_or_default());
        }
        let after = view.selected().and_then(|s| view.tree().node(s)).cloned();
        out.ui.push(self.tree_event());
        match (before, after) {
            (Some(b), Some(a)) if b.path == a.path => {
                // Same folder, new contents: count again (same view, so pages stay valid only
                // until the new count arrives) and refresh the tiles.
                if b != a {
                    self.count = None;
                    out.commands.extend(self.count_question());
                    self.ask_covers(out);
                    out.ui.extend(self.folder_view().map(UiEvent::Folder));
                }
            }
            _ => self.selection_changed(out),
        }
    }

    /// A new folder is selected: a new generation, so answers for the old one are dropped.
    fn selection_changed(&mut self, out: &mut Out) {
        self.generation += 1;
        self.count = None;
        self.covers = Covers::default();
        out.commands.push(Command::CancelOlderThan {
            generation: self.generation,
        });
        out.commands.extend(self.count_question());
        self.ask_covers(out);
        out.ui.extend(self.folder_view().map(UiEvent::Folder));
    }

    fn count_question(&self) -> Option<Command> {
        self.selected().map(|folder| Command::Count {
            folder: folder.to_owned(),
            generation: self.generation,
        })
    }

    fn ask_covers(&mut self, out: &mut Out) {
        if let Some(view) = self.tree.as_ref() {
            out.commands
                .extend(self.covers.ask(view, self.generation, self.sort));
        }
    }

    fn rows_arrived(
        &mut self,
        folder: &str,
        start: usize,
        photos: Vec<leoht_ui_model::PhotoEntry>,
        out: &mut Out,
    ) {
        let generation = self.generation;
        if self.selected() == Some(folder) {
            let rows = present::rows_dto(generation, start, photos);
            out.ui.push(UiEvent::Rows(rows));
        } else if self.covers.arrived(folder, &photos) {
            out.ui.extend(self.folder_view().map(UiEvent::Folder));
        }
    }

    fn tree_event(&self) -> UiEvent {
        let rows = self.tree.as_ref().map(TreeView::rows).unwrap_or_default();
        UiEvent::Tree(rows.into_iter().map(TreeRow::from).collect())
    }

    fn folder_view(&self) -> Option<FolderView> {
        present::folder_view(
            self.tree.as_ref()?,
            self.generation,
            self.count,
            &self.covers,
        )
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
