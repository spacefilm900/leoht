//! The photo grid: a virtualised scroll area where only the rows on screen are laid out and
//! drawn (FR-BRW-02). Positions come from `leoht_ui_model::grid::GridLayout`; this file paints
//! tiles and reports clicks. A tile is never blank: it shows its thumbnail, a loading shade, or
//! the reason from the error table (FR-BRW-10).

use eframe::egui::{self, Align2, Color32, Rect, Role, Sense, Stroke, Vec2, WidgetInfo};
use leoht_ui_model::Action;
use leoht_ui_model::grid::{GridLayout, GridSpec, ScrollDirection, Visible};

use crate::lru::ByteLru;
use crate::photos::{FolderPhotos, Tile};

/// Space between tiles, in points.
pub const GAP: f32 = 8.0;
/// Height of the name under each tile, in points.
pub const CAPTION: f32 = 18.0;

/// A thumbnail on the GPU and the size it was made at.
pub type Texture = (egui::TextureHandle, u32);

/// What the grid needs from the frame before it draws.
#[derive(Debug, Clone, Copy)]
pub struct GridAsk {
    /// The wanted tile size, in points.
    pub tile: f32,
    /// The selected photo.
    pub selected: Option<usize>,
    /// True if the grid has the keyboard.
    pub focused: bool,
    /// Scroll so this photo is in view (after a key press).
    pub reveal: Option<usize>,
    /// Where the view was scrolled to last frame.
    pub last_scroll: f32,
}

/// What happened in the grid this frame.
#[derive(Debug, Clone)]
pub struct GridOut {
    /// The layout used.
    pub layout: GridLayout,
    /// What was drawn and what is just ahead.
    pub visible: Visible,
    /// Where the view is scrolled to.
    pub scroll: f32,
    /// A photo the user clicked.
    pub clicked: Option<usize>,
    /// A photo whose right-click menu asked for Show in Finder.
    pub show_in_finder: Option<usize>,
    /// True if a tile holds the keyboard focus (the arrow keys are then the grid's).
    pub has_focus: bool,
}

#[allow(
    clippy::too_many_lines,
    reason = "one frame of the grid, read top to bottom; the tile painting is its own function"
)]
/// Draws the grid of `photos`. Textures are looked up in `textures` (each look-up counts as a
/// use, so tiles on screen are the last to be dropped).
pub fn draw(
    ui: &mut egui::Ui,
    photos: &FolderPhotos,
    textures: &mut ByteLru<String, Texture>,
    ask: GridAsk,
) -> GridOut {
    let layout = GridLayout::new(GridSpec {
        width: ui.available_width() - ui.spacing().scroll.bar_width - GAP,
        tile: ask.tile,
        gap: GAP,
        caption: CAPTION,
        count: photos.len(),
    });
    let viewport_guess = ui.available_height();
    let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(index) = ask.reveal {
        area = area.vertical_scroll_offset(layout.scroll_to_reveal(
            index,
            ask.last_scroll,
            viewport_guess,
        ));
    }
    let mut clicked = None;
    let mut show_in_finder = None;
    let mut has_focus = false;
    let mut seen = (
        Visible {
            rows: 0..0,
            items: 0..0,
            prefetch: 0..0,
        },
        0.0,
    );
    area.show_viewport(ui, |ui, viewport| {
        ui.set_height(layout.content_height);
        ui.set_width(ui.available_width());
        let scroll = viewport.min.y;
        let direction = if scroll > ask.last_scroll {
            ScrollDirection::Down
        } else if scroll < ask.last_scroll {
            ScrollDirection::Up
        } else {
            ScrollDirection::Still
        };
        let visible = layout.visible(scroll, viewport.height(), direction);
        let origin = ui.min_rect().min;
        for index in visible.items.clone() {
            #[allow(clippy::cast_precision_loss, reason = "a column number, small")]
            let x = layout.column_of(index) as f32 * (layout.cell + layout.gap);
            let y = layout.row_top(layout.row_of(index));
            let rect = Rect::from_min_size(
                origin + Vec2::new(x, y),
                Vec2::new(layout.cell, layout.cell + CAPTION),
            );
            let response = ui.interact(rect, ui.scope_id().with(index), Sense::click());
            has_focus |= response.has_focus();
            let selected = ask.selected == Some(index);
            paint_tile(
                ui,
                rect,
                photos,
                index,
                textures,
                selected && ask.focused,
                selected,
            );
            let mut name = photos
                .entry(index)
                .map(|e| e.name.clone())
                .unwrap_or_default();
            // A tile with no picture says why on it; why and what to do next are in its
            // tooltip and in what a screen reader reads (FR-BRW-10, FR-FND-15).
            let response = match photos.tile(index) {
                Tile::Placeholder(kind) => {
                    let info = kind.info();
                    let details = format!("{} {}", info.explanation.text(), info.next_step.text());
                    name = [name.as_str(), info.title.text(), details.as_str()].join(" ");
                    response.on_hover_text(details)
                }
                _ => response,
            };
            response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &name));
            let count = photos.len();
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_size_of_set(count);
                node.set_position_in_set(index + 1);
            });
            if response.clicked() {
                clicked = Some(index);
            }
            // Only where revealing works (macOS), as in the menus.
            if crate::system::has_finder() {
                response.context_menu(|ui| {
                    if ui
                        .button(Action::RevealInFinder.info().label.text())
                        .clicked()
                    {
                        show_in_finder = Some(index);
                        ui.close();
                    }
                });
            }
        }
        seen = (visible, scroll);
    });
    GridOut {
        layout,
        visible: seen.0,
        scroll: seen.1,
        clicked,
        show_in_finder,
        has_focus,
    }
}

fn paint_tile(
    ui: &egui::Ui,
    rect: Rect,
    photos: &FolderPhotos,
    index: usize,
    textures: &mut ByteLru<String, Texture>,
    focused: bool,
    selected: bool,
) {
    let picture = Rect::from_min_size(rect.min, Vec2::splat(rect.width()));
    let painter = ui.painter_at(rect.expand(3.0));
    let visuals = ui.visuals();
    let path = photos.entry(index).map(|e| e.path.clone());
    let texture = path
        .as_ref()
        .and_then(|p| textures.get(p))
        .map(|(t, _)| t.clone());
    let drawn = match (photos.tile(index), texture) {
        (Tile::Placeholder(kind), _) => {
            painter.rect_filled(picture, 4.0, visuals.extreme_bg_color);
            let text = kind.info().title.text();
            let galley = painter.layout(
                text.to_owned(),
                egui::FontId::proportional(12.0),
                visuals.text_color(),
                picture.width() - 12.0,
            );
            let at = picture.center() - galley.size() / 2.0;
            painter.galley(at, galley, visuals.text_color());
            picture
        }
        (_, Some(texture)) => {
            let size = texture.size_vec2();
            let scale = (picture.width() / size.x).min(picture.height() / size.y);
            // Sitting on the caption, so the name is right under its photo (UX-004).
            let shown = Rect::from_min_size(
                egui::pos2(
                    picture.center().x - size.x * scale / 2.0,
                    picture.bottom() - size.y * scale,
                ),
                size * scale,
            );
            painter.image(
                texture.id(),
                shown,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            shown
        }
        (_, None) => {
            painter.rect_filled(picture, 4.0, visuals.faint_bg_color);
            picture
        }
    };
    if selected {
        let colour = if focused {
            visuals.selection.stroke.color
        } else {
            visuals.weak_text_color()
        };
        painter.rect_stroke(
            // Around the photo as drawn, not its square cell (UX-004).
            drawn.expand(2.0),
            5.0,
            Stroke::new(2.0, colour),
            egui::StrokeKind::Outside,
        );
    }
    if let Some(entry) = photos.entry(index) {
        painter.text(
            egui::pos2(picture.center().x, picture.bottom() + 2.0),
            Align2::CENTER_TOP,
            &entry.name,
            egui::FontId::proportional(11.0),
            visuals.weak_text_color(),
        );
    }
}
