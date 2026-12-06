//! What the Rust side tells the web view: plain, serialisable data, one event per kind.
//!
//! The web view draws these and nothing else; it holds no engine state. Field names are
//! camelCase in JSON, which is what the TypeScript side reads (`web/src/types.ts` mirrors them).

use leoht_ui_model::{ErrorKind, Str};
use serde::Serialize;

/// One line of the folder list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeRow {
    /// Library-relative path: the folder's identity.
    pub path: String,
    /// The name to show (Finder's form).
    pub name: String,
    /// How far in it is drawn (the top folder is 0).
    pub depth: usize,
    /// Photos in the folder and every folder below it.
    pub total: u64,
    /// True if there are folders inside it.
    pub has_children: bool,
    /// True if it is open.
    pub expanded: bool,
    /// True if it is the selected folder.
    pub selected: bool,
}

impl From<leoht_ui_model::tree::Row> for TreeRow {
    fn from(row: leoht_ui_model::tree::Row) -> Self {
        Self {
            name: row.name, // the model's rows already carry the display name
            path: row.path,
            depth: row.depth,
            total: row.total,
            has_children: row.has_children,
            expanded: row.expanded,
            selected: row.selected,
        }
    }
}

/// How far looking through the folder has got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanState {
    /// True once the scan has finished.
    pub done: bool,
    /// Photos found (while running) or in the library (when done).
    pub photos: u64,
    /// Files that could not be read (known when done).
    pub damaged: u64,
    /// The status line to show, from the model's string table.
    pub status: String,
}

/// A folder inside the selected one, drawn as a tile when the selected folder has no photos of
/// its own (UX-006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubfolderTile {
    /// Library-relative path (clicking the tile selects it).
    pub path: String,
    /// The name to show.
    pub name: String,
    /// Photos in it and below it.
    pub total: u64,
    /// The photo used as its cover (library-relative), once known.
    pub cover: Option<String>,
}

/// What the main area shows for the selected folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderView {
    /// The view's generation: rows and thumbnails are asked for with it.
    pub generation: u64,
    /// Library-relative path of the selected folder.
    pub path: String,
    /// Its name to show.
    pub name: String,
    /// Photos directly in it, once counted.
    pub count: Option<usize>,
    /// Photos in it and below it.
    pub total: u64,
    /// The folders inside it, for tiles (empty when it has photos of its own).
    pub subfolders: Vec<SubfolderTile>,
    /// The count as words ("1 photo", "No photos"), from the model.
    pub count_text: String,
}

/// One photo in a window of the grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    /// Library-relative path: the photo's identity and its thumbnail address.
    pub path: String,
    /// The file name to show and read out.
    pub name: String,
    /// Why it cannot be drawn, in words, or `None`.
    pub placeholder: Option<String>,
}

/// A window of the selected folder's photos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rows {
    /// The view that asked.
    pub generation: u64,
    /// Position of the first photo.
    pub start: usize,
    /// The photos.
    pub photos: Vec<Photo>,
}

/// Something the user should be told, in the model's words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    /// What happened.
    pub title: String,
    /// Why, as far as we know.
    pub explanation: String,
    /// What to do next.
    pub next_step: String,
}

impl From<ErrorKind> for Failure {
    fn from(kind: ErrorKind) -> Self {
        let info = kind.info();
        Self {
            title: info.title.text().to_owned(),
            explanation: info.explanation.text().to_owned(),
            next_step: info.next_step.text().to_owned(),
        }
    }
}

/// One message to the web view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiEvent {
    /// A folder was opened (its name, for the title).
    Opened(String),
    /// The folder list changed.
    Tree(Vec<TreeRow>),
    /// Scan progress.
    Scan(ScanState),
    /// The selected folder (or its count, or its tiles) changed.
    Folder(FolderView),
    /// A window of photos arrived.
    Rows(Rows),
    /// Something went wrong.
    Failure(Failure),
    /// A photo's thumbnail cannot be made: the tile shows these words instead.
    Placeholder(PlaceholderNews),
}

/// Why one photo shows words instead of a picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceholderNews {
    /// Library-relative photo path.
    pub path: String,
    /// The words to show.
    pub text: String,
}

impl UiEvent {
    /// The event name the web view listens for.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Opened(_) => "leoht:opened",
            Self::Tree(_) => "leoht:tree",
            Self::Scan(_) => "leoht:scan",
            Self::Folder(_) => "leoht:folder",
            Self::Rows(_) => "leoht:rows",
            Self::Failure(_) => "leoht:failure",
            Self::Placeholder(_) => "leoht:placeholder",
        }
    }
}

/// A placeholder's words: the error table's title for that kind.
#[must_use]
pub fn placeholder_text(kind: ErrorKind) -> String {
    kind.info().title.text().to_owned()
}

/// The words the web view shows that come straight from the model's string table, so both
/// front ends say the same thing (FR-FND-12).
#[must_use]
pub fn strings() -> std::collections::BTreeMap<&'static str, &'static str> {
    use leoht_ui_model::empty_states::EmptyState;
    let welcome = EmptyState::Welcome.info();
    let empty = EmptyState::LibraryEmpty.info();
    let folder = EmptyState::FolderEmpty.info();
    [
        ("welcomeTitle", welcome.title),
        ("welcomeHint", welcome.hint),
        ("libraryEmptyTitle", empty.title),
        ("libraryEmptyHint", empty.hint),
        ("folderEmptyTitle", folder.title),
        ("folderEmptyHint", folder.hint),
        ("openFolder", Str::OpenFolderLabel),
    ]
    .into_iter()
    .map(|(key, text)| (key, text.text()))
    .collect()
}
