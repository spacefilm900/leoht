use super::*;

pub(super) fn stat(path: &str, count: u64, bytes: u64, newest: i64) -> FolderStat {
    FolderStat {
        path: path.to_owned(),
        photo_count: count,
        total_bytes: bytes,
        newest_unix_secs: newest,
    }
}

fn names(tree: &FolderTree, path: &str) -> Vec<String> {
    tree.node(path).unwrap().children.clone()
}

pub(super) fn sample() -> FolderTree {
    FolderTree::build(
        [
            stat("", 2, 20, 5),
            stat("trips/rome", 3, 300, 40),
            stat("trips/Oslo", 4, 100, 90),
            stat("family", 1, 900, 10),
            stat("empty", 0, 0, 0),
        ],
        "Photos",
        Sort::default(),
    )
}

#[test]
fn ancestors_are_shown_and_counts_include_everything_below() {
    let tree = sample();
    assert_eq!(tree.node("").unwrap().total, 10);
    assert_eq!(tree.node("").unwrap().direct, 2);
    let trips = tree.node("trips").unwrap();
    assert_eq!((trips.direct, trips.total), (0, 7));
    assert_eq!(trips.total_bytes, 400);
    assert_eq!(trips.newest_unix_secs, 90);
    assert_eq!(tree.node("").unwrap().name, "Photos");
    assert_eq!(tree.node("trips/Oslo").unwrap().name, "Oslo");
}

#[test]
fn folders_with_no_photos_anywhere_are_hidden() {
    let tree = sample();
    assert!(!tree.contains("empty"));
    let empty = FolderTree::build([stat("a/b", 0, 0, 0)], "x", Sort::default());
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
}

#[test]
fn name_order_ignores_case_and_can_be_reversed() {
    let mut tree = sample();
    assert_eq!(names(&tree, "trips"), ["trips/Oslo", "trips/rome"]);
    assert_eq!(names(&tree, ""), ["family", "trips"]);
    tree.set_sort(Sort {
        key: SortKey::Name,
        descending: true,
    });
    assert_eq!(names(&tree, "trips"), ["trips/rome", "trips/Oslo"]);
}

#[test]
fn date_and_size_use_what_is_inside_each_folder() {
    let mut tree = sample();
    tree.set_sort(Sort {
        key: SortKey::Date,
        descending: true,
    });
    assert_eq!(names(&tree, ""), ["trips", "family"]); // newest inside: 90, then 10
    tree.set_sort(Sort {
        key: SortKey::Size,
        descending: false,
    });
    assert_eq!(names(&tree, ""), ["trips", "family"]); // 400 bytes, then 900
    tree.set_sort(Sort {
        key: SortKey::Size,
        descending: true,
    });
    assert_eq!(names(&tree, ""), ["family", "trips"]);
}

#[test]
fn equal_keys_fall_back_to_the_path() {
    let tree = FolderTree::build(
        [stat("b", 1, 5, 5), stat("a", 1, 5, 5)],
        "x",
        Sort {
            key: SortKey::Size,
            descending: true,
        },
    );
    assert_eq!(names(&tree, ""), ["a", "b"]);
}

#[test]
fn stray_slashes_are_cleaned_and_a_repeated_path_counts_once() {
    let tree = FolderTree::build(
        [stat("/a/", 1, 1, 1), stat("a", 5, 1, 1)],
        "x",
        Sort::default(),
    );
    assert_eq!(tree.node("a").unwrap().direct, 5);
    assert_eq!(tree.stats().count(), 1);
}

#[test]
fn a_plain_folder_entry_gives_a_stat_with_no_size_or_date() {
    let entry = FolderEntry {
        path: "a".to_owned(),
        photo_count: 3,
    };
    assert_eq!(FolderStat::from(&entry), stat("a", 3, 0, 0));
}

#[test]
fn parent_and_nearest_shown() {
    assert_eq!(parent("a/b/c"), Some("a/b"));
    assert_eq!(parent("a"), Some(""));
    assert_eq!(parent(""), None);
    let tree = sample();
    assert_eq!(
        tree.nearest_shown("trips/rome/day1/raw"),
        Some("trips/rome")
    );
    assert_eq!(tree.nearest_shown("nowhere/deep"), Some(""));
    assert_eq!(
        FolderTree::build([], "x", Sort::default()).nearest_shown("a"),
        None
    );
}

#[test]
fn diff_names_what_to_remove_and_what_changed() {
    let old = sample();
    let new = FolderTree::build(
        [
            stat("", 2, 20, 5),
            stat("trips/rome", 3, 300, 40),
            stat("trips/Paris", 1, 10, 99),
            stat("family", 2, 900, 10),
        ],
        "Photos",
        Sort::default(),
    );
    let delta = diff(&old, &new);
    assert_eq!(delta.removed, ["trips/Oslo"]);
    let changed: Vec<&str> = delta.changed.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(changed, ["family", "trips/Paris"]);
    let mut applied = old;
    applied.apply(&delta);
    assert_eq!(applied, new);
    assert!(diff(&new, &new).is_empty());
}

#[test]
fn a_renamed_folder_is_a_removal_and_an_addition() {
    let old = FolderTree::build([stat("a", 1, 1, 1)], "x", Sort::default());
    let new = FolderTree::build([stat("b", 1, 1, 1)], "x", Sort::default());
    let delta = diff(&old, &new);
    assert_eq!((delta.removed.len(), delta.changed.len()), (1, 1));
}

#[test]
fn applying_a_removal_of_an_unknown_folder_or_a_zero_count_is_harmless() {
    let mut tree = sample();
    let before = tree.clone();
    tree.apply(&TreeDelta {
        removed: vec!["nope".to_owned()],
        changed: vec![stat("also/nope", 0, 0, 0)],
    });
    assert_eq!(tree, before);
    tree.apply(&TreeDelta {
        removed: vec![],
        changed: vec![stat("family", 0, 0, 0)],
    });
    assert!(!tree.contains("family"));
}

#[test]
fn a_path_given_twice_keeps_the_last_entry_even_when_it_has_no_photos() {
    let gone = FolderTree::build(
        [stat("a", 3, 30, 1), stat("/a/", 0, 0, 0)],
        "Photos",
        Sort::default(),
    );
    assert!(gone.node("a").is_none());
    assert!(gone.is_empty());
    let back = FolderTree::build(
        [stat("a", 0, 0, 0), stat("a", 2, 20, 1)],
        "Photos",
        Sort::default(),
    );
    assert_eq!(back.node("a").map(|n| n.total), Some(2));
}
