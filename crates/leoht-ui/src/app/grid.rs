//! The grid's part of each frame: drawing it, asking for the thumbnails it shows and the ones
//! just ahead, decoding them off the drawing thread, uploading a few per frame, and the grid's
//! keys.

use eframe::egui;
use leoht_ui_model::grid::Step;
use leoht_ui_model::prefs::{TILE_SIZE_MAX, TILE_SIZE_MIN};
use leoht_ui_model::strings::photo_count;
use leoht_ui_model::{Action, Str};

use super::{FocusWas, LeohtApp};
use crate::grid_panel::{self, GridAsk};
use crate::loader::{Loader, Picture, UPLOADS_PER_FRAME};
use crate::photos::Tile;
use crate::system;

/// How much Larger and Smaller change the photo size, in points.
const SIZE_STEP: u32 = 32;
/// Thumbnails are made at one of these sizes (pixels); the smallest that is sharp is used.
const EDGES: [u32; 2] = [256, 512];

/// The thumbnail size to ask for a tile `cell` points wide on a screen with `pixels_per_point`.
#[must_use]
pub fn edge_for(cell: f32, pixels_per_point: f32) -> u32 {
    let needed = cell * pixels_per_point;
    #[allow(clippy::cast_precision_loss, reason = "256 and 512 are exact in f32")]
    EDGES
        .into_iter()
        .find(|&e| needed <= e as f32)
        .unwrap_or(EDGES[EDGES.len() - 1])
}

impl LeohtApp {
    /// The grid actions that can be done right now.
    pub(super) fn can_in_grid(&self, action: Action) -> bool {
        let photos = self
            .session
            .as_ref()
            .and_then(|s| s.photos())
            .is_some_and(|p| !p.is_empty());
        match action {
            Action::FocusNext | Action::FocusPrevious => photos,
            Action::MoveLeft
            | Action::MoveRight
            | Action::MoveUp
            | Action::MoveDown
            | Action::SelectFirst
            | Action::SelectLast => photos && self.grid_focused,
            Action::LargerTiles => self.prefs.tile_size < TILE_SIZE_MAX,
            Action::SmallerTiles => self.prefs.tile_size > TILE_SIZE_MIN,
            _ => false,
        }
    }

    /// Does a grid action.
    pub(super) fn grid_action(&mut self, action: Action) {
        let step = match action {
            Action::FocusNext | Action::FocusPrevious => {
                self.grid_focused = !self.grid_focused;
                if self.grid_focused {
                    // Coming into the grid: its selection is scrolled into view, so the
                    // focus can always be seen (FR-FND-05). Leaving keeps the scroll.
                    let selected = *self.grid_selected.get_or_insert(0);
                    self.reveal = Some(selected);
                }
                return;
            }
            Action::LargerTiles => {
                self.prefs.tile_size = (self.prefs.tile_size + SIZE_STEP).min(TILE_SIZE_MAX);
                return self.remember();
            }
            Action::SmallerTiles => {
                self.prefs.tile_size = self
                    .prefs
                    .tile_size
                    .saturating_sub(SIZE_STEP)
                    .max(TILE_SIZE_MIN);
                return self.remember();
            }
            Action::MoveLeft => Step::Left,
            Action::MoveRight => Step::Right,
            Action::MoveUp => Step::Up,
            Action::MoveDown => Step::Down,
            Action::SelectFirst => Step::First,
            Action::SelectLast => Step::Last,
            _ => return,
        };
        if let Some(layout) = &self.grid_layout {
            let next = layout.step(self.grid_selected.unwrap_or(0), step);
            self.grid_selected = Some(next);
            self.reveal = Some(next);
        }
    }

    /// The folder heading and the photo size slider.
    fn draw_header(&mut self, ui: &mut egui::Ui, name: &str, photos: usize) {
        let mut size = self.prefs.tile_size;
        ui.horizontal(|ui| {
            ui.heading(name);
            ui.label(photo_count(u64::try_from(photos).unwrap_or(u64::MAX)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(
                    egui::Slider::new(&mut size, TILE_SIZE_MIN..=TILE_SIZE_MAX)
                        .show_value(false)
                        .text(Str::PhotoSizeLabel.text()),
                );
            });
        });
        if size != self.prefs.tile_size {
            self.prefs.tile_size = size;
            self.remember();
        }
        ui.add_space(4.0);
    }

    /// What Show in Finder points at: the selected photo when the grid has the keyboard and
    /// the selection belongs to the rows on screen (not to rows replaced since, say while an
    /// error view hides the grid), otherwise the selected folder.
    pub(super) fn reveal_target(&self) -> Option<camino::Utf8PathBuf> {
        let session = self.session.as_ref()?;
        let photo = self
            .grid_selected
            .filter(|_| {
                self.grid_focused
                    && session
                        .photos()
                        .is_some_and(|p| p.generation() == self.grid_generation)
            })
            .and_then(|index| session.photos()?.entry(index))
            .map(|entry| session.on_disk(&entry.path));
        photo.or_else(|| session.selected_on_disk())
    }

    /// The folder heading, the size slider and the grid.
    pub(super) fn draw_grid(&mut self, ui: &mut egui::Ui, name: &str, photos: usize) {
        self.draw_header(ui, name, photos);
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(folder_photos) = session.photos() else {
            return;
        };
        if self.grid_generation != folder_photos.generation() {
            self.grid_generation = folder_photos.generation();
            self.grid_selected = None;
            self.grid_scroll = 0.0;
            if let Some(loader) = &self.loader {
                loader.cancel_older_than(self.grid_generation);
            }
        }
        #[allow(clippy::cast_precision_loss, reason = "a size in points, at most 512")]
        let ask = GridAsk {
            tile: self.prefs.tile_size as f32,
            selected: self.grid_selected,
            focused: self.grid_focused,
            reveal: self.reveal.take(),
            last_scroll: self.grid_scroll,
        };
        let out = grid_panel::draw(ui, folder_photos, &mut self.textures, ask);
        if out.has_focus {
            self.focus_was = FocusWas::InOurLists;
        }
        if let Some(index) = out.clicked.or(out.show_in_finder) {
            self.grid_selected = Some(index);
            self.grid_focused = true;
        }
        if let Some(path) = out
            .show_in_finder
            .and_then(|index| folder_photos.entry(index))
            .map(|entry| session.on_disk(&entry.path))
        {
            system::show_in_finder(path.as_std_path());
        }
        self.grid_scroll = out.scroll;
        let edge = edge_for(out.layout.cell, ui.ctx().pixels_per_point());
        self.grid_layout = Some(out.layout);
        let generation = folder_photos.generation();
        // Decode the thumbnails that are ready but not on the GPU at this size yet.
        let loader = self.loader.get_or_insert_with(|| Loader::start(ui.ctx()));
        let mut pending = false;
        for index in out
            .visible
            .items
            .clone()
            .chain(out.visible.prefetch.clone())
        {
            let tile = folder_photos.tile(index);
            if out.visible.items.contains(&index) && tile == Tile::Loading {
                pending = true;
            }
            let Tile::Ready { file, edge: made } = tile else {
                continue;
            };
            let Some(path) = folder_photos.entry(index).map(|e| e.path.clone()) else {
                continue;
            };
            let on_gpu = self.textures.get(&path).is_some_and(|(_, e)| *e >= made);
            if !on_gpu && !loader.is_waiting(&path) {
                loader.request(&path, &file, made, generation);
            }
            pending |= !on_gpu && out.visible.items.contains(&index);
        }
        self.grid_pending = pending;
        let commands = session
            .photos_mut()
            .map(|p| p.thumbnails_for(out.visible.items, out.visible.prefetch, edge))
            .unwrap_or_default();
        if let Some(link) = &self.link {
            link.send(commands);
        }
        self.upload(ui.ctx());
    }

    /// Uploads up to a few finished pictures and drops the oldest textures past the budget.
    fn upload(&mut self, ctx: &egui::Context) {
        let Some(loader) = &mut self.loader else {
            return;
        };
        let ready = loader.take();
        if ready.len() == UPLOADS_PER_FRAME {
            ctx.request_repaint();
        }
        for decoded in ready {
            // A picture decoded for a view since left, or for the library opened before this
            // one, may share a path with one shown now: never shown.
            if decoded.generation != self.grid_generation {
                continue;
            }
            let image = match decoded.picture {
                Picture::Ready(image) => image,
                Picture::Unreadable => {
                    if let Some(session) = self.session.as_mut() {
                        session.thumbnail_unreadable(&decoded.path, decoded.generation);
                    }
                    continue;
                }
                Picture::Skipped => continue,
            };
            let bytes = image.pixels.len() * 4;
            let texture = ctx.load_texture(&decoded.path, image, egui::TextureOptions::LINEAR);
            let dropped = self
                .textures
                .insert(decoded.path, (texture, decoded.edge), bytes);
            if let Some(photos) = self.session.as_mut().and_then(|s| s.photos_mut()) {
                for path in dropped {
                    photos.forget(&path);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::edge_for;

    #[test]
    fn the_smallest_sharp_thumbnail_is_chosen() {
        assert_eq!(edge_for(160.0, 1.0), 256);
        assert_eq!(edge_for(160.0, 2.0), 512);
        assert_eq!(edge_for(256.0, 1.0), 256);
        assert_eq!(edge_for(512.0, 2.0), 512);
    }
}
