//! The grid's layout for the web view, from the model's arithmetic (`leoht_ui_model::grid`), so
//! both front ends size and place tiles the same way.

use leoht_ui_model::grid::{GridLayout, GridSpec};
use serde::Serialize;

/// Space between photos, both ways, in points (the egui grid's value).
pub const GAP: f32 = 8.0;
/// Height under each photo for its name, in points.
pub const CAPTION: f32 = 22.0;
/// Thumbnails are made at one of these sizes (pixels); the smallest that is sharp is used.
const EDGES: [u32; 2] = [256, 512];

/// The layout as the web view uses it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    /// Photos per row.
    pub columns: usize,
    /// Number of rows.
    pub rows: usize,
    /// Width and height of each picture, in points.
    pub cell: f32,
    /// Space between photos.
    pub gap: f32,
    /// From the top of one row to the top of the next.
    pub row_pitch: f32,
    /// Height of the whole grid.
    pub content_height: f32,
    /// Thumbnail size to ask for, in pixels.
    pub edge: u32,
}

/// The layout for `count` photos in `width` points, wanting `tile`-point photos, on a screen with
/// `scale` pixels per point.
#[must_use]
pub fn layout(width: f32, tile: f32, count: usize, scale: f32) -> Layout {
    let grid = GridLayout::new(GridSpec {
        width,
        tile,
        gap: GAP,
        caption: CAPTION,
        count,
    });
    Layout {
        columns: grid.columns,
        rows: grid.rows,
        cell: grid.cell,
        gap: grid.gap,
        row_pitch: grid.row_pitch,
        content_height: grid.content_height,
        edge: edge_for(grid.cell, scale),
    }
}

/// The thumbnail size for a `cell`-point picture at `scale` pixels per point.
#[must_use]
pub fn edge_for(cell: f32, scale: f32) -> u32 {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let needed = cell * scale;
    #[allow(clippy::cast_precision_loss, reason = "256 and 512 are exact in f32")]
    EDGES
        .into_iter()
        .find(|&e| needed <= e as f32)
        .unwrap_or(EDGES[EDGES.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_is_the_models() {
        let l = layout(1000.0, 160.0, 100, 1.0);
        let model = GridLayout::new(GridSpec {
            width: 1000.0,
            tile: 160.0,
            gap: GAP,
            caption: CAPTION,
            count: 100,
        });
        assert_eq!(l.columns, model.columns);
        assert_eq!(l.rows, 100usize.div_ceil(model.columns));
        assert!((l.row_pitch - model.row_pitch).abs() < f32::EPSILON);
    }

    #[test]
    fn retina_screens_get_the_larger_thumbnail() {
        assert_eq!(edge_for(160.0, 1.0), 256);
        assert_eq!(edge_for(160.0, 2.0), 512);
        assert_eq!(edge_for(160.0, f32::NAN), 256);
    }

    #[test]
    fn a_hundred_thousand_photos_need_no_work_per_photo() {
        let l = layout(1200.0, 160.0, 100_000, 2.0);
        assert!(l.rows > 10_000);
        assert!(l.content_height > 1_000_000.0);
    }
}
