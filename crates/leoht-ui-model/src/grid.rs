//! Grid layout arithmetic: how many columns, where each row sits, which rows are in view.
//!
//! No drawing and no toolkit: lengths are plain `f32` points. Every row has the same height, so
//! the height of the whole grid is known from the photo count alone, without looking at any
//! photo, and the work for a frame depends on the size of the window, never on the size of the
//! library (ADR-0010 section 3, FR-BRW-02).

use std::ops::Range;

/// The most rows loaded beyond the visible ones, in the direction of scrolling (FR-BRW-02, accepted by
/// Keith on 2026-12-01; the spike may tune it).
pub const MAX_PREFETCH_ROWS: usize = 2;

/// Which way the view is moving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDirection {
    /// Towards later rows.
    Down,
    /// Towards earlier rows.
    Up,
    /// Not moving: no prefetch.
    Still,
}

/// A move of the cursor with the arrow, Home or End keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// One photo back.
    Left,
    /// One photo forward.
    Right,
    /// One row up.
    Up,
    /// One row down.
    Down,
    /// The first photo.
    First,
    /// The last photo.
    Last,
}

/// What the layout is computed from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridSpec {
    /// Width available for the grid.
    pub width: f32,
    /// The wanted photo size; the real size is a little larger so rows fill the width.
    pub tile: f32,
    /// Space between photos, both ways.
    pub gap: f32,
    /// Height under each photo for its name, or 0 for none.
    pub caption: f32,
    /// Number of photos.
    pub count: usize,
}

/// The computed layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLayout {
    /// Photos per row (at least 1).
    pub columns: usize,
    /// Number of rows: `ceil(count / columns)`.
    pub rows: usize,
    /// Width and height of each photo's picture.
    pub cell: f32,
    /// Space between photos, both ways.
    pub gap: f32,
    /// Distance from the top of one row to the top of the next.
    pub row_pitch: f32,
    /// Height of everything, which is the scroll height.
    pub content_height: f32,
    /// Number of photos.
    pub count: usize,
}

/// The rows and photos to work on for one frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visible {
    /// Rows at least partly on screen.
    pub rows: Range<usize>,
    /// Photos in those rows: the ones to draw.
    pub items: Range<usize>,
    /// Photos in the rows just ahead in the scroll direction: the ones to start loading.
    pub prefetch: Range<usize>,
}

/// A positive, finite number, or `fallback`.
fn sane(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

impl GridLayout {
    /// Computes the layout. Nonsense input (zero, negative, infinite or not-a-number sizes) is
    /// replaced by safe values instead of failing, because a window can briefly report them.
    #[must_use]
    pub fn new(spec: GridSpec) -> Self {
        let tile = sane(spec.tile, 1.0);
        let width = sane(spec.width, tile);
        let gap = if spec.gap.is_finite() {
            spec.gap.max(0.0)
        } else {
            0.0
        };
        let caption = if spec.caption.is_finite() {
            spec.caption.max(0.0)
        } else {
            0.0
        };
        // How many photos fit with a gap between each, at least one.
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a floored, positive ratio"
        )]
        let columns = (((width + gap) / (tile + gap)).floor() as usize).max(1);
        #[allow(
            clippy::cast_precision_loss,
            reason = "a column count is far below 2^24"
        )]
        let across = columns as f32;
        let cell = ((width - gap * (across - 1.0)) / across).max(1.0);
        let row_pitch = cell + caption + gap;
        let rows = spec.count.div_ceil(columns);
        #[allow(
            clippy::cast_precision_loss,
            reason = "positions are f32 in the toolkit too (ADR-0010 section 3)"
        )]
        let content_height = if rows == 0 {
            0.0
        } else {
            rows as f32 * row_pitch - gap
        };
        Self {
            columns,
            rows,
            cell,
            gap,
            row_pitch,
            content_height,
            count: spec.count,
        }
    }

    /// The row a photo is in.
    #[must_use]
    pub fn row_of(&self, index: usize) -> usize {
        index / self.columns
    }

    /// The column a photo is in.
    #[must_use]
    pub fn column_of(&self, index: usize) -> usize {
        index % self.columns
    }

    /// Distance from the top of the grid to the top of `row`.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "positions are f32 in the toolkit too"
    )]
    pub fn row_top(&self, row: usize) -> f32 {
        row as f32 * self.row_pitch
    }

    /// The photos in `row`; empty past the end.
    #[must_use]
    pub fn items_in_row(&self, row: usize) -> Range<usize> {
        let start = row.saturating_mul(self.columns).min(self.count);
        start..start.saturating_add(self.columns).min(self.count)
    }

    /// The furthest the view can scroll.
    #[must_use]
    pub fn max_scroll(&self, viewport: f32) -> f32 {
        (self.content_height - sane(viewport, 0.0)).max(0.0)
    }

    /// The rows and photos for a frame showing `viewport` points from `scroll_top`, with the
    /// prefetch margin ahead in `direction` (at most [`MAX_PREFETCH_ROWS`] rows).
    #[must_use]
    pub fn visible(&self, scroll_top: f32, viewport: f32, direction: ScrollDirection) -> Visible {
        let top = if scroll_top.is_finite() {
            scroll_top.max(0.0)
        } else {
            0.0
        };
        let viewport = sane(viewport, 0.0);
        if viewport <= 0.0 {
            // Nothing can be seen through a view with no height.
            return Visible {
                rows: 0..0,
                items: 0..0,
                prefetch: 0..0,
            };
        }
        let bottom = top + viewport;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "non-negative, floored or ceiled, then clamped to the row count"
        )]
        let (first, end) = (
            ((top / self.row_pitch).floor() as usize).min(self.rows),
            ((bottom / self.row_pitch).ceil() as usize).min(self.rows),
        );
        let rows = first..end.max(first);
        let ahead = match direction {
            ScrollDirection::Down => rows.end..(rows.end + MAX_PREFETCH_ROWS).min(self.rows),
            ScrollDirection::Up => rows.start.saturating_sub(MAX_PREFETCH_ROWS)..rows.start,
            ScrollDirection::Still => rows.end..rows.end,
        };
        Visible {
            items: self.items_between(&rows),
            prefetch: self.items_between(&ahead),
            rows,
        }
    }

    /// The photos in a contiguous range of rows.
    fn items_between(&self, rows: &Range<usize>) -> Range<usize> {
        if rows.is_empty() {
            return 0..0;
        }
        self.items_in_row(rows.start).start..self.items_in_row(rows.end - 1).end
    }

    /// The smallest scroll change that brings `index`'s row fully into a view of `viewport`
    /// points starting at `scroll_top`: the new scroll position (unchanged if already visible).
    /// Used when the keyboard moves the cursor.
    #[must_use]
    pub fn scroll_to_reveal(&self, index: usize, scroll_top: f32, viewport: f32) -> f32 {
        let viewport = sane(viewport, 0.0);
        let row = self.row_of(index.min(self.count.saturating_sub(1)));
        let top = self.row_top(row);
        let bottom = top + self.row_pitch - self.gap;
        let current = scroll_top.max(0.0);
        let wanted = if bottom - top > viewport {
            // The row is taller than the view: stay put while the view is inside the row, so
            // moving along it does not jump; otherwise show the row from its top.
            if current >= top && current + viewport <= bottom {
                current
            } else {
                top
            }
        } else if top < current {
            top
        } else if bottom > current + viewport {
            bottom - viewport
        } else {
            current
        };
        wanted.clamp(0.0, self.max_scroll(viewport))
    }

    /// The scroll position that puts `index`'s row at the top: how a remembered anchor photo
    /// is restored.
    #[must_use]
    pub fn scroll_for_anchor(&self, index: usize, viewport: f32) -> f32 {
        let row = self.row_of(index.min(self.count.saturating_sub(1)));
        self.row_top(row).clamp(0.0, self.max_scroll(viewport))
    }

    /// Where the cursor goes after `step` from `index`. Arrow keys stop at the edges instead of
    /// wrapping; Down from a short last row goes to the last photo.
    #[must_use]
    pub fn step(&self, index: usize, step: Step) -> usize {
        let last = self.count.saturating_sub(1);
        let index = index.min(last);
        match step {
            Step::Left => index.saturating_sub(1),
            Step::Right => (index + 1).min(last),
            Step::Up => index.checked_sub(self.columns).unwrap_or(index),
            Step::Down if index + self.columns <= last => index + self.columns,
            Step::Down if self.row_of(index) + 1 < self.rows => last,
            Step::Down => index,
            Step::First => 0,
            Step::Last => last,
        }
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
