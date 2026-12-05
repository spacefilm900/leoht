//! The keyboard shortcut sheet (FR-BRW-03), drawn from the table in `leoht-ui-model`.

use eframe::egui;
use leoht_ui_model::Str;
use leoht_ui_model::actions::shortcut_sheet;

/// Draws the sheet as a small window; `open` is cleared when it is closed.
pub fn window(ctx: &egui::Context, open: &mut bool) {
    egui::Window::new(Str::ShowShortcutsLabel.text())
        .open(open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            for section in shortcut_sheet() {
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
