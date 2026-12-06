//! The folder list's selection, keys and in-place changes.

use super::tests::{sample, stat};
use super::*;
use crate::actions::Action;
use crate::strings::Str;

fn paths(view: &TreeView) -> Vec<String> {
    view.rows().into_iter().map(|r| r.path).collect()
}

#[test]
fn the_top_folder_starts_open_and_nothing_is_selected() {
    let view = TreeView::new(sample());
    assert_eq!(paths(&view), ["", "family", "trips"]);
    assert_eq!(view.selected(), None);
    let rows = view.rows();
    assert_eq!(rows[0].depth, 0);
    assert_eq!(rows[2].depth, 1);
    assert!(rows[2].has_children && !rows[2].expanded);
    assert_eq!(rows[2].total, 7);
    assert_eq!(
        TreeView::new(FolderTree::build([], "x", Sort::default()))
            .rows()
            .len(),
        0
    );
}

#[test]
fn arrows_move_through_the_visible_rows_and_stop_at_the_ends() {
    let mut view = TreeView::new(sample());
    assert_eq!(view.handle(Action::NextFolder), TreeEffect::Selected);
    assert_eq!(view.selected(), Some(""));
    view.handle(Action::NextFolder);
    view.handle(Action::NextFolder);
    assert_eq!(view.selected(), Some("trips"));
    assert_eq!(view.handle(Action::NextFolder), TreeEffect::Nothing);
    view.handle(Action::PreviousFolder);
    assert_eq!(view.selected(), Some("family"));
    view.handle(Action::PreviousFolder);
    assert_eq!(view.handle(Action::PreviousFolder), TreeEffect::Nothing);
    assert_eq!(view.selected(), Some(""));
}

#[test]
fn right_opens_then_steps_in_and_left_closes_then_steps_out() {
    let mut view = TreeView::new(sample());
    view.select("trips");
    assert_eq!(view.handle(Action::ExpandFolder), TreeEffect::Reshaped);
    assert_eq!(
        paths(&view),
        ["", "family", "trips", "trips/Oslo", "trips/rome"]
    );
    assert_eq!(view.handle(Action::ExpandFolder), TreeEffect::Selected);
    assert_eq!(view.selected(), Some("trips/Oslo"));
    assert_eq!(view.handle(Action::ExpandFolder), TreeEffect::Nothing); // no folders inside
    assert_eq!(view.handle(Action::CollapseFolder), TreeEffect::Selected);
    assert_eq!(view.selected(), Some("trips"));
    assert_eq!(view.handle(Action::CollapseFolder), TreeEffect::Reshaped);
    assert_eq!(paths(&view), ["", "family", "trips"]);
    view.select("");
    view.handle(Action::CollapseFolder); // the top folder closes
    assert_eq!(paths(&view), [""]);
    assert_eq!(view.handle(Action::CollapseFolder), TreeEffect::Nothing); // nothing above it
}

#[test]
fn other_actions_and_an_empty_selection_do_nothing() {
    let mut view = TreeView::new(sample());
    assert_eq!(view.handle(Action::ExpandFolder), TreeEffect::Nothing);
    assert_eq!(view.handle(Action::CollapseFolder), TreeEffect::Nothing);
    assert_eq!(view.handle(Action::OpenFolder), TreeEffect::Nothing);
}

#[test]
fn selecting_a_folder_opens_the_ones_around_it() {
    let mut view = TreeView::new(sample());
    assert_eq!(view.select("trips/rome"), TreeEffect::Selected);
    assert!(view.is_expanded("trips"));
    assert!(paths(&view).contains(&"trips/rome".to_owned()));
    assert_eq!(view.select("trips/rome"), TreeEffect::Reshaped);
    assert_eq!(view.select("missing"), TreeEffect::Nothing);
}

#[test]
fn closing_a_folder_that_holds_the_selection_selects_it_instead() {
    let mut view = TreeView::new(sample());
    view.select("trips/rome");
    assert_eq!(view.toggle("trips"), TreeEffect::Selected);
    assert_eq!(view.selected(), Some("trips"));
    assert_eq!(view.toggle("trips"), TreeEffect::Reshaped);
    assert_eq!(view.toggle("family"), TreeEffect::Nothing); // nothing inside
    view.select("family");
    assert_eq!(view.toggle("trips"), TreeEffect::Reshaped); // closing it leaves the selection
    assert_eq!(view.selected(), Some("family"));
}

#[test]
fn changing_the_order_keeps_what_is_open_and_selected() {
    let mut view = TreeView::new(sample());
    view.select("trips/rome");
    view.set_sort(Sort {
        key: SortKey::Name,
        descending: true,
    });
    assert_eq!(view.selected(), Some("trips/rome"));
    assert_eq!(paths(&view)[1], "trips");
}

#[test]
fn a_delta_keeps_what_is_open_and_selected() {
    let mut view = TreeView::new(sample());
    view.select("trips/rome");
    let delta = TreeDelta {
        removed: vec!["family".to_owned()],
        changed: vec![stat("new", 2, 2, 2)],
    };
    assert_eq!(view.apply(&delta), None);
    assert_eq!(view.selected(), Some("trips/rome"));
    assert!(view.is_expanded("trips"));
    assert!(paths(&view).contains(&"new".to_owned()));
}

#[test]
fn a_selected_folder_that_goes_moves_to_the_nearest_one_around_it_with_a_notice() {
    let mut view = TreeView::new(sample());
    view.select("trips/rome");
    let delta = TreeDelta {
        removed: vec!["trips/rome".to_owned()],
        changed: vec![],
    };
    assert_eq!(view.apply(&delta), Some(Str::FolderGoneNotice));
    assert_eq!(view.selected(), Some("trips"));
    let delta = TreeDelta {
        removed: vec!["trips/Oslo".to_owned()],
        changed: vec![],
    };
    // "trips" has nothing left in it, so it goes too and the selection moves up again.
    assert_eq!(view.apply(&delta), Some(Str::FolderGoneNotice));
    assert_eq!(view.selected(), Some(""));
}

#[test]
fn when_nothing_is_left_the_selection_is_cleared_with_its_own_notice() {
    let mut view = TreeView::new(sample());
    view.select("family");
    let everything = diff(
        view.tree(),
        &FolderTree::build([], "Photos", Sort::default()),
    );
    assert_eq!(view.apply(&everything), Some(Str::FolderGoneNothingLeft));
    assert_eq!(view.selected(), None);
    assert_eq!(view.rows().len(), 0);
    // The top folder is open again when photos come back.
    view.apply(&TreeDelta {
        removed: vec![],
        changed: vec![stat("a", 1, 1, 1)],
    });
    assert_eq!(paths(&view), ["", "a"]);
}

#[test]
fn a_folder_name_is_shown_as_finder_would_show_it() {
    let tree = FolderTree::build(
        [stat("holidays/2:9-5:9 EOS5D", 3, 0, 0)],
        "Photos",
        Sort::default(),
    );
    assert_eq!(
        tree.node("holidays/2:9-5:9 EOS5D").unwrap().name,
        "2:9-5:9 EOS5D"
    );
    let mut view = TreeView::new(tree);
    view.select("holidays/2:9-5:9 EOS5D");
    let row = view
        .rows()
        .into_iter()
        .find(|r| r.path == "holidays/2:9-5:9 EOS5D")
        .expect("the folder is listed");
    assert_eq!(row.name, crate::display_folder_name("2:9-5:9 EOS5D"));
    assert_eq!(row.path, "holidays/2:9-5:9 EOS5D");
}
