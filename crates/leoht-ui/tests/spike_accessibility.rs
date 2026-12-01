//! Spike 2.0-2 (accessibility): what an assistive technology is told about a virtualised grid.
//!
//! No screen reader runs here. These tests read the AccessKit tree egui builds, which is what
//! `VoiceOver` would be given, headlessly (no window, no graphics device).

// Test code; the printed lines are the spike's evidence.
#![allow(clippy::print_stdout)]

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use leoht_ui::demo::{colour_chart, demo_grid, demo_name};

const SIZE: [f32; 2] = [640.0, 400.0];

fn grid_harness(count: usize, labelled: bool) -> Harness<'static> {
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_accessibility_check(false)
        .build_ui(move |ui| demo_grid(ui, count, 6, labelled));
    harness.run();
    harness
}

/// Names of every node that has a label, in tree order.
fn labels(harness: &Harness<'_>) -> Vec<String> {
    harness
        .root()
        .children_recursive()
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

#[test]
fn only_the_rows_in_view_exist_in_the_tree() {
    let harness = grid_harness(10_000, true);
    let named: Vec<String> = labels(&harness)
        .into_iter()
        .filter(|l| l.starts_with("IMG_"))
        .collect();
    // The point of virtualising: a 10 000 photo grid must not put 10 000 nodes in the tree.
    assert!(
        !named.is_empty(),
        "no tile is exposed to assistive technology"
    );
    assert!(named.len() < 200, "{} tiles in the tree", named.len());
    assert!(named.contains(&demo_name(0)));
    assert!(
        !named.contains(&demo_name(9_999)),
        "an off-screen tile is in the tree"
    );
    println!("tiles in the tree for 10000 photos: {}", named.len());
}

#[test]
fn a_named_tile_can_be_found_by_its_name() {
    let harness = grid_harness(1_000, true);
    let _ = harness.get_by_label(&demo_name(3));
}

#[test]
fn anonymous_tiles_are_caught_by_the_accessibility_check() {
    let harness = grid_harness(1_000, false);
    // Unnamed painted tiles are not even input widgets for the tree, so the check is silent:
    // the finding is that "clickable but anonymous" is invisible to assistive technology.
    let unnamed = harness.unnamed_widgets();
    println!(
        "unnamed input widgets reported for anonymous tiles: {}",
        unnamed.len()
    );
    let tiles = labels(&harness)
        .into_iter()
        .filter(|l| l.starts_with("IMG_"))
        .count();
    assert_eq!(tiles, 0);
}

#[test]
fn the_tree_shape_is_reported_for_the_spike_report() {
    let harness = grid_harness(1_000, true);
    for node in harness.root().children_recursive().take(12) {
        let n = node.accesskit_node();
        println!("role {:?} label {:?}", n.role(), n.label());
    }
}

#[test]
fn a_tile_can_say_which_one_of_how_many_it_is() {
    let harness = grid_harness(10_000, true);
    let name = demo_name(7);
    let tile = harness.get_by_label(&name);
    let node = tile.accesskit_node();
    let data = node.data();
    assert_eq!(data.size_of_set(), Some(10_000));
    assert_eq!(data.position_in_set(), Some(8));
}

#[test]
fn colour_swatches_have_names() {
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_accessibility_check(false)
        .build_ui(colour_chart);
    harness.run();
    let _ = harness.get_by_label("skin tone");
}
