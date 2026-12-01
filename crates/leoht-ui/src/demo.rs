//! Spike scenes (Phase 2.0): a colour chart and a small virtualised grid with accessible names.
//!
//! These exist so the spikes can measure colour, accessibility and snapshot determinism on
//! something real. They are throw-away: the real grid arrives in sub-phase 2.2 and the real tests
//! replace these.

use eframe::egui::{self, Color32, Rect, Role, Sense, Vec2, WidgetInfo};

/// Swatches of known sRGB values: primaries, secondaries, a grey ramp and one skin-like tone.
pub const CHART: [(&str, [u8; 3]); 12] = [
    ("red", [255, 0, 0]),
    ("green", [0, 255, 0]),
    ("blue", [0, 0, 255]),
    ("cyan", [0, 255, 255]),
    ("magenta", [255, 0, 255]),
    ("yellow", [255, 255, 0]),
    ("black", [0, 0, 0]),
    ("grey 25%", [64, 64, 64]),
    ("grey 50%", [128, 128, 128]),
    ("grey 75%", [191, 191, 191]),
    ("white", [255, 255, 255]),
    ("skin tone", [224, 172, 105]),
];

/// Draws the colour chart as flat swatches, each with its name as the accessible label.
pub fn colour_chart(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        for (name, [r, g, b]) in CHART {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_rgb(r, g, b));
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
        }
    });
}

/// The file name shown for photo `index` in the demo grid.
#[must_use]
pub fn demo_name(index: usize) -> String {
    format!("IMG_{index:04}.jpg")
}

/// A virtualised grid of `count` placeholder tiles: only the rows in view are created.
///
/// With `labelled` each tile is a button named after its file; without it the tiles are painted
/// and clickable but anonymous, which is what a screen reader must not meet.
pub fn demo_grid(ui: &mut egui::Ui, count: usize, columns: usize, labelled: bool) {
    let tile = 96.0;
    // The painted tile is `tile - 4` high; `show_rows` adds the vertical item spacing itself, so
    // it must be given the row height without spacing or its estimate drifts from the real rows.
    let row_height = tile - 4.0;
    let rows = count.div_ceil(columns);
    egui::ScrollArea::vertical().show_rows(ui, row_height, rows, |ui, visible| {
        for row in visible {
            ui.horizontal(|ui| {
                for column in 0..columns {
                    let index = row * columns + column;
                    if index >= count {
                        break;
                    }
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(row_height), Sense::click());
                    paint_tile(ui, rect, index);
                    if labelled {
                        response.widget_info(|| {
                            WidgetInfo::labeled(Role::Button, true, demo_name(index))
                        });
                        // "photo 7 of 10000": what a screen reader can say about a position in
                        // a list that is only partly in the tree.
                        ui.ctx().accesskit_node_builder(response.id, |node| {
                            node.set_size_of_set(count);
                            node.set_position_in_set(index + 1);
                        });
                    }
                }
            });
        }
    });
}

#[allow(clippy::cast_possible_truncation)] // index is reduced to a byte on purpose
fn paint_tile(ui: &egui::Ui, rect: Rect, index: usize) {
    let shade = (index.wrapping_mul(37) % 200) as u8 + 30;
    ui.painter()
        .rect_filled(rect, 4.0, Color32::from_rgb(shade, 90, 255 - shade));
}
