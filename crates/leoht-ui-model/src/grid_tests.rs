//! Tests for the grid arithmetic: examples first, then properties over every size and scroll.

#![allow(
    clippy::assert_is_empty,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "tests turn random numbers into sizes and indexes"
)]

use proptest::prelude::*;

use super::*;

fn spec(width: f32, count: usize) -> GridSpec {
    GridSpec {
        width,
        tile: 100.0,
        gap: 10.0,
        caption: 20.0,
        count,
    }
}

#[test]
fn columns_fit_the_width_and_the_row_fills_it() {
    // 100 wide tiles with 10 gaps: 4 fit in 450 (4*100 + 3*10 = 430), 5 need 540.
    let layout = GridLayout::new(spec(450.0, 10));
    assert_eq!(layout.columns, 4);
    assert_eq!(layout.rows, 3);
    let used = layout.cell * 4.0 + layout.gap * 3.0;
    assert!((used - 450.0).abs() < 0.01, "{used}");
    assert!(layout.cell >= 100.0);
}

#[test]
fn a_narrow_window_still_has_one_column() {
    let layout = GridLayout::new(spec(30.0, 5));
    assert_eq!((layout.columns, layout.rows), (1, 5));
    assert!((layout.cell - 30.0).abs() < 0.01);
}

#[test]
fn the_scroll_height_is_known_from_the_count_alone() {
    let layout = GridLayout::new(spec(450.0, 10));
    let pitch = layout.cell + 20.0 + 10.0;
    assert!((layout.content_height - (3.0 * pitch - 10.0)).abs() < 0.01);
    assert_eq!(GridLayout::new(spec(450.0, 0)).content_height, 0.0);
    assert_eq!(GridLayout::new(spec(450.0, 0)).rows, 0);
}

#[test]
fn rows_and_columns_map_to_photos_and_back() {
    let layout = GridLayout::new(spec(450.0, 10));
    assert_eq!((layout.row_of(9), layout.column_of(9)), (2, 1));
    assert_eq!(layout.items_in_row(0), 0..4);
    assert_eq!(layout.items_in_row(2), 8..10);
    assert_eq!(layout.items_in_row(3), 10..10);
}

#[test]
fn the_visible_rows_are_the_ones_on_screen() {
    let layout = GridLayout::new(spec(450.0, 400));
    let pitch = layout.row_pitch;
    let v = layout.visible(0.0, pitch * 2.0, ScrollDirection::Still);
    assert_eq!(v.rows, 0..2);
    assert_eq!(v.items, 0..8);
    assert_eq!(v.prefetch, 0..0);
    // Part-way into row 1: rows 1 and 2 are both partly visible.
    let v = layout.visible(pitch * 1.5, pitch, ScrollDirection::Still);
    assert_eq!(v.rows, 1..3);
}

#[test]
fn prefetch_is_two_rows_ahead_in_the_direction_of_travel_only() {
    let layout = GridLayout::new(spec(450.0, 400));
    let pitch = layout.row_pitch;
    let (top, view) = (pitch * 10.0, pitch * 3.0);
    let down = layout.visible(top, view, ScrollDirection::Down);
    assert_eq!(down.rows, 10..13);
    assert_eq!(down.prefetch, 52..60);
    let up = layout.visible(top, view, ScrollDirection::Up);
    assert_eq!(up.prefetch, 32..40);
    assert_eq!(MAX_PREFETCH_ROWS, 2);
}

#[test]
fn prefetch_stops_at_the_ends() {
    let layout = GridLayout::new(spec(450.0, 10));
    let end = layout.visible(layout.max_scroll(200.0), 200.0, ScrollDirection::Down);
    assert!(end.prefetch.is_empty());
    let start = layout.visible(0.0, 200.0, ScrollDirection::Up);
    assert!(start.prefetch.is_empty());
}

#[test]
fn keyboard_steps_stop_at_the_edges_and_never_wrap() {
    let layout = GridLayout::new(spec(450.0, 10)); // 4 columns: rows of 4, 4, 2
    assert_eq!(layout.step(0, Step::Left), 0);
    assert_eq!(layout.step(9, Step::Right), 9);
    assert_eq!(layout.step(2, Step::Up), 2);
    assert_eq!(layout.step(5, Step::Up), 1);
    assert_eq!(layout.step(5, Step::Down), 9);
    assert_eq!(layout.step(1, Step::Down), 5);
    // From the short last row there is nowhere further down.
    assert_eq!(layout.step(9, Step::Down), 9);
    // From the row above a short row, Down lands on the last photo.
    assert_eq!(layout.step(7, Step::Down), 9);
    assert_eq!(layout.step(4, Step::First), 0);
    assert_eq!(layout.step(4, Step::Last), 9);
}

#[test]
fn revealing_a_photo_moves_the_view_as_little_as_possible() {
    let layout = GridLayout::new(spec(450.0, 400));
    let view = layout.row_pitch * 3.0;
    // Already visible: unchanged.
    assert_eq!(layout.scroll_to_reveal(4, 0.0, view), 0.0);
    // Below: scrolls just enough for the row to end at the bottom edge.
    let down = layout.scroll_to_reveal(4 * 5, 0.0, view);
    assert!((down - (layout.row_top(5) + layout.row_pitch - layout.gap - view)).abs() < 0.01);
    // Above: scrolls to the row's top.
    let up = layout.scroll_to_reveal(0, layout.row_top(10), view);
    assert_eq!(up, 0.0);
}

#[test]
fn the_remembered_anchor_photo_comes_back_to_the_top() {
    let layout = GridLayout::new(spec(450.0, 400));
    let view = layout.row_pitch * 3.0;
    let scroll = layout.scroll_for_anchor(41, view);
    assert_eq!(scroll, layout.row_top(10));
    assert_eq!(
        layout
            .visible(scroll, view, ScrollDirection::Still)
            .rows
            .start,
        10
    );
}

#[test]
fn nonsense_sizes_give_a_usable_layout() {
    for width in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        let layout = GridLayout::new(GridSpec {
            width,
            tile: f32::NAN,
            gap: f32::NAN,
            caption: -1.0,
            count: 7,
        });
        assert!(layout.columns >= 1 && layout.cell >= 1.0, "{width}");
        assert!(layout.content_height.is_finite());
    }
}

#[test]
fn a_frame_costs_the_same_at_a_thousand_photos_and_at_a_hundred_thousand() {
    // FR-BRW-02 / ADR-0010: work depends on the screen, not on the library.
    let work = |count| {
        let layout = GridLayout::new(spec(1200.0, count));
        let v = layout.visible(layout.row_top(20), 900.0, ScrollDirection::Down);
        (v.items.len(), v.prefetch.len())
    };
    assert_eq!(work(1_000), work(100_000));
    assert_eq!(work(1_000), work(5_000_000));
}

proptest! {
    // Fixed seed: a failure seen once is seen again (review checklist: deterministic tests).
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x6_21D),
        ..ProptestConfig::default()
    })]

    #[test]
    fn rows_cover_every_photo_exactly(width in 1.0f32..4000.0, tile in 16.0f32..600.0, gap in 0.0f32..30.0, count in 0usize..300_000) {
        let l = GridLayout::new(GridSpec { width, tile, gap, caption: 18.0, count });
        prop_assert!(l.columns >= 1);
        prop_assert!(l.columns * l.rows >= count);
        prop_assert!(l.rows == 0 || (l.rows - 1) * l.columns < count);
        prop_assert!(l.cell >= 1.0 && l.cell.is_finite() && l.content_height.is_finite());
    }

    #[test]
    fn what_is_visible_is_always_inside_the_library_and_bounded_by_the_screen(
        width in 100.0f32..3000.0, tile in 40.0f32..400.0, count in 0usize..500_000,
        scroll in 0.0f32..50_000_000.0, viewport in 0.0f32..4000.0, dir in 0u8..3,
    ) {
        let l = GridLayout::new(GridSpec { width, tile, gap: 8.0, caption: 0.0, count });
        let direction = [ScrollDirection::Down, ScrollDirection::Up, ScrollDirection::Still][usize::from(dir)];
        let v = l.visible(scroll, viewport, direction);
        prop_assert!(v.items.end <= count && v.prefetch.end <= count);
        prop_assert!(v.rows.end <= l.rows);
        // On-screen rows: the viewport spans at most viewport/pitch + 1 rows.
        let max_rows = (viewport / l.row_pitch).ceil() as usize + 1;
        prop_assert!(v.rows.len() <= max_rows);
        prop_assert!(v.items.len() <= max_rows * l.columns);
        prop_assert!(v.prefetch.len() <= MAX_PREFETCH_ROWS * l.columns);
        // The prefetch never overlaps what is drawn.
        prop_assert!(v.prefetch.is_empty() || v.items.is_empty() || v.prefetch.end <= v.items.start || v.prefetch.start >= v.items.end);
    }

    #[test]
    fn a_revealed_photo_is_on_screen_whenever_the_view_can_hold_a_row(
        count in 1usize..100_000, pick in 0.0f64..1.0, scroll in 0.0f32..10_000_000.0, extra in 0.0f32..2000.0,
    ) {
        let l = GridLayout::new(GridSpec { width: 900.0, tile: 120.0, gap: 8.0, caption: 18.0, count });
        let viewport = l.row_pitch + extra;
        let index = ((count as f64 - 1.0) * pick) as usize;
        let at = l.scroll_to_reveal(index, scroll.min(l.max_scroll(viewport)), viewport);
        let row = l.row_of(index);
        let v = l.visible(at, viewport, ScrollDirection::Still);
        prop_assert!(v.rows.contains(&row), "row {} not in {:?} at {}", row, v.rows, at);
        prop_assert!(at >= 0.0 && at <= l.max_scroll(viewport) + 0.001);
    }

    #[test]
    fn keyboard_steps_stay_inside_the_library(count in 1usize..10_000, columns_width in 100.0f32..2000.0, start in 0usize..20_000, s in 0u8..6) {
        let l = GridLayout::new(GridSpec { width: columns_width, tile: 100.0, gap: 8.0, caption: 0.0, count });
        let step = [Step::Left, Step::Right, Step::Up, Step::Down, Step::First, Step::Last][usize::from(s)];
        let to = l.step(start, step);
        prop_assert!(to < count);
        // Up and Down move by one row at most, except the jump onto a short last row.
        if matches!(step, Step::Up) { prop_assert!(to <= start.min(count - 1)); }
        if matches!(step, Step::Down) { prop_assert!(to >= start.min(count - 1)); }
    }
}

fn rabbit_spec() -> GridSpec {
    GridSpec {
        width: 450.0,
        tile: 100.0,
        gap: 10.0,
        caption: 20.0,
        count: 400,
    }
}

#[test]
fn a_viewport_with_no_height_shows_no_photos() {
    let l = GridLayout::new(rabbit_spec());
    for viewport in [0.0, -5.0, f32::NAN] {
        let v = l.visible(67.5, viewport, ScrollDirection::Still);
        assert!(v.rows.is_empty() && v.items.is_empty(), "{viewport}: {v:?}");
    }
}

#[test]
fn moving_along_a_row_taller_than_the_view_does_not_jump() {
    let l = GridLayout::new(rabbit_spec());
    let first = l.scroll_to_reveal(0, 0.0, 50.0);
    assert_eq!(l.scroll_to_reveal(1, first, 50.0), first);
    // Already inside the row: stay where the person scrolled to.
    assert_eq!(l.scroll_to_reveal(2, 30.0, 50.0), 30.0);
    // A row taller than the view, reached from elsewhere, is shown from its top.
    assert_eq!(l.scroll_to_reveal(4, 0.0, 50.0), l.row_top(1));
}
