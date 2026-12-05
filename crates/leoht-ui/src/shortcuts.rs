//! The keyboard shortcut sheet (FR-BRW-03), drawn from the table in `leoht-ui-model`.

use eframe::egui;
use leoht_ui_model::Action;
use leoht_ui_model::Str;
use leoht_ui_model::actions::shortcut_sheet_for;

/// True for the actions this build can do. Slice A has no large view and no selecting of
/// several photos yet, so their keys stay out of the sheet (UX-003) and greyed in the menus.
#[must_use]
pub const fn in_this_build(action: Action) -> bool {
    !matches!(
        action,
        Action::SelectAll
            | Action::DeselectAll
            | Action::OpenPhoto
            | Action::NextPhoto
            | Action::PreviousPhoto
            | Action::CloseViewer
    )
}

/// Draws the sheet as a window in the middle, scrolling if the window is short (UX-003);
/// `open` is cleared when it is closed.
pub fn window(ctx: &egui::Context, open: &mut bool) {
    egui::Window::new(Str::ShowShortcutsLabel.text())
        .open(open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .vscroll(true)
        .show(ctx, |ui| {
            for section in shortcut_sheet_for(in_this_build) {
                ui.strong(section.title.text());
                egui::Grid::new(section.title.text())
                    .num_columns(2)
                    .show(ui, |ui| {
                        for row in section.rows {
                            ui.label(row.label.text());
                            ui.monospace(row.keys);
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);
            }
        });
}
