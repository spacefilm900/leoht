//! Turning the model's state into what the web view draws: the selected folder's view, its
//! subfolder tiles (UX-006) and windows of photos.

use std::collections::{BTreeMap, HashMap};

use leoht_backend::Command;
use leoht_ui_model::strings::photo_count;
use leoht_ui_model::{FolderTree, PhotoEntry, Sort, TreeView, display_folder_name};

use crate::dto::{FolderView, Photo, Rows, SubfolderTile, UiEvent, placeholder_text};

/// What a change produced: news for the web view and questions for the backend.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Out {
    /// Messages for the web view, in order.
    pub ui: Vec<UiEvent>,
    /// Commands for the backend, in order.
    pub commands: Vec<Command>,
}

/// The first folder at or below `path`, in the tree's order, that has photos of its own: where
/// a subfolder tile takes its cover photo from.
#[must_use]
pub fn first_with_photos(tree: &FolderTree, path: &str) -> Option<String> {
    let node = tree.node(path)?;
    if node.direct > 0 {
        return Some(path.to_owned());
    }
    node.children
        .iter()
        .find_map(|child| first_with_photos(tree, child))
}

/// Photos looked at to find a cover that can be drawn.
pub const COVER_CANDIDATES: usize = 8;

/// The cover photos of the selected folder's subfolder tiles, and the questions still out.
#[derive(Debug, Default)]
pub struct Covers {
    /// Cover photo of each tile (library-relative), by the tile's path; `None` until known.
    by_tile: BTreeMap<String, Option<String>>,
    /// Which tiles take their cover from the photos of which folder. Kept after the answer so a
    /// later answer (the question is asked again when the folder's contents change) replaces
    /// an earlier one; the backend answers in the order asked, so the last one wins.
    waiting: HashMap<String, Vec<String>>,
}

impl Covers {
    /// For a selected folder with no photos of its own, the questions for one photo of each
    /// folder inside it (asked once per source folder).
    pub fn ask(&mut self, view: &TreeView, generation: u64, sort: Sort) -> Vec<Command> {
        let tree = view.tree();
        let Some(node) = view.selected().and_then(|s| tree.node(s)) else {
            return Vec::new();
        };
        if node.direct > 0 {
            return Vec::new();
        }
        let mut commands = Vec::new();
        for child in &node.children {
            if self.by_tile.contains_key(child) {
                continue;
            }
            self.by_tile.insert(child.clone(), None);
            let Some(source) = first_with_photos(tree, child) else {
                continue;
            };
            let waiting = self.waiting.entry(source.clone()).or_default();
            if waiting.is_empty() {
                commands.push(Command::Rows {
                    folder: source,
                    sort,
                    start: 0,
                    len: COVER_CANDIDATES,
                    generation,
                });
            }
            waiting.push(child.clone());
        }
        commands
    }

    /// The folder's contents changed: forget the covers (and what was asked) so the next `ask`
    /// looks again, e.g. a tile that had only unsupported photos when the scan began.
    pub fn forget(&mut self) {
        self.by_tile.clear();
        self.waiting.clear();
    }

    /// A window for `folder` arrived; true if it was a cover answer (the tiles changed).
    pub fn arrived(&mut self, folder: &str, photos: &[PhotoEntry]) -> bool {
        let Some(tiles) = self.waiting.get(folder).cloned() else {
            return false;
        };
        // The first photo that can be drawn (an iPhone or damaged file would show words).
        let cover = photos
            .iter()
            .find(|p| p.placeholder.is_none())
            .map(|p| p.path.clone());
        for tile in tiles {
            self.by_tile.insert(tile, cover.clone());
        }
        true
    }

    /// The cover of the tile at `path`, if known.
    #[must_use]
    pub fn of(&self, path: &str) -> Option<String> {
        self.by_tile.get(path).cloned().flatten()
    }
}

/// A window of photos as the web view gets it.
#[must_use]
pub fn rows_dto(generation: u64, start: usize, photos: Vec<PhotoEntry>) -> Rows {
    Rows {
        generation,
        start,
        photos: photos
            .into_iter()
            .map(|p| Photo {
                name: p.name, // as stored, as in the egui front end
                placeholder: p.placeholder.map(placeholder_text),
                path: p.path,
            })
            .collect(),
    }
}

/// What the main area shows for the selected folder, or `None` if nothing is selected.
/// A folder with no photos of its own lists the folders inside it as tiles, with the covers
/// known so far.
#[must_use]
pub fn folder_view(
    view: &TreeView,
    generation: u64,
    count: Option<usize>,
    covers: &Covers,
) -> Option<FolderView> {
    let tree = view.tree();
    let path = view.selected()?;
    let node = tree.node(path)?;
    let subfolders = if node.direct == 0 {
        node.children
            .iter()
            .filter_map(|c| tree.node(c))
            .map(|c| SubfolderTile {
                path: c.path.clone(),
                name: display_folder_name(&c.name),
                total: c.total,
                cover: covers.of(&c.path),
            })
            .collect()
    } else {
        Vec::new()
    };
    Some(FolderView {
        generation,
        path: path.to_owned(),
        name: display_folder_name(&node.name),
        count,
        total: node.total,
        subfolders,
        count_text: photo_count(node.total),
    })
}
