//! Every error, empty state and tile placeholder drawn once each, for the usability review's
//! catalogue (docs/process/usability-review.md, input 3). The same drawing code as the app.

use eframe::egui;
use leoht_ui_model::empty_states::EmptyState;
use leoht_ui_model::{Action, ErrorKind, PhotoEntry};

use crate::grid_panel::{self, GridAsk};
use crate::lru::ByteLru;
use crate::photos::FolderPhotos;

/// Draws the window-level screen for `kind`, with every button shown.
pub fn error_screen(ui: &mut egui::Ui, kind: ErrorKind) {
    let _ = crate::central::error(ui, kind, |_: Action| true);
}

/// Draws the empty screen `state`, with every offer shown.
pub fn empty_screen(ui: &mut egui::Ui, state: EmptyState) {
    let _ = crate::central::empty(ui, state, |_: Action| true);
}

/// Draws one grid tile per tile-level error kind, named after the kind.
pub fn placeholder_tiles(ui: &mut egui::Ui) {
    let kinds: Vec<ErrorKind> = ErrorKind::ALL.into_iter().filter(|k| k.is_tile()).collect();
    let mut photos = FolderPhotos::new("", 0, kinds.len());
    let entries = kinds
        .iter()
        .map(|kind| PhotoEntry {
            path: format!("{kind:?}"),
            name: format!("{kind:?}.jpg"),
            size_bytes: 0,
            modified_unix_secs: 0,
            placeholder: Some(*kind),
        })
        .collect();
    photos.take_rows(0, entries);
    let mut textures = ByteLru::default();
    let ask = GridAsk {
        tile: 160.0,
        selected: None,
        focused: false,
        reveal: None,
        last_scroll: 0.0,
    };
    let _ = grid_panel::draw(ui, &photos, &mut textures, ask);
}
