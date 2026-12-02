//! Property tests: whatever the folders, the totals add up, the order holds, applying a change
//! equals rebuilding, and the selection is always something the user can see.

use proptest::prelude::*;

use super::*;
use crate::actions::Action;

fn path() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(vec!["a", "b", "C", "d"]), 0..4)
        .prop_map(|parts| parts.join("/"))
}

fn stats() -> impl Strategy<Value = Vec<FolderStat>> {
    prop::collection::vec(
        (path(), 0u64..4, 0u64..1000, -5i64..50).prop_map(
            |(path, photo_count, total_bytes, newest_unix_secs)| FolderStat {
                path,
                photo_count,
                total_bytes,
                newest_unix_secs,
            },
        ),
        0..12,
    )
}

fn sort() -> impl Strategy<Value = Sort> {
    (prop::sample::select(SortKey::ALL.to_vec()), any::<bool>())
        .prop_map(|(key, descending)| Sort { key, descending })
}

fn tree() -> impl Strategy<Value = FolderTree> {
    (stats(), sort()).prop_map(|(s, sort)| FolderTree::build(s, "Top", sort))
}

proptest! {
    #[test]
    fn totals_add_up_and_no_shown_folder_is_empty(tree in tree()) {
        for stat in tree.stats() {
            prop_assert!(tree.contains(&stat.path), "{} missing", stat.path);
        }
        let direct: u64 = tree.stats().map(|s| s.photo_count).sum();
        if tree.is_empty() {
            prop_assert_eq!(direct, 0);
        } else {
            prop_assert_eq!(tree.node("").unwrap().total, direct);
        }
        for (path, node) in &tree.nodes {
            prop_assert!(node.total > 0, "{path} is empty but shown");
            let below: u64 = node.children.iter().map(|c| tree.node(c).unwrap().total).sum();
            prop_assert_eq!(node.total, node.direct + below);
            if let Some(up) = parent(path) {
                prop_assert!(tree.node(up).unwrap().children.contains(path));
            }
        }
    }

    #[test]
    fn children_are_in_the_order_asked_for(tree in tree()) {
        let sort = tree.sort();
        for node in tree.nodes.values() {
            for pair in node.children.windows(2) {
                let (a, b) = (tree.node(&pair[0]).unwrap(), tree.node(&pair[1]).unwrap());
                let ord = match sort.key {
                    SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    SortKey::Size => a.total_bytes.cmp(&b.total_bytes),
                    SortKey::Date => a.newest_unix_secs.cmp(&b.newest_unix_secs),
                };
                let ord = if sort.descending { ord.reverse() } else { ord };
                prop_assert!(ord.then_with(|| a.path.cmp(&b.path)).is_le());
            }
        }
    }

    #[test]
    fn applying_the_difference_gives_the_new_tree(old in tree(), new in tree()) {
        let new = {
            let mut n = new;
            n.set_sort(old.sort());
            n
        };
        let mut applied = old.clone();
        applied.apply(&diff(&old, &new));
        prop_assert_eq!(&applied, &new);
        prop_assert!(diff(&new, &new).is_empty());
    }

    #[test]
    fn a_tree_does_not_depend_on_the_order_stats_arrive_in(s in stats(), sort in sort()) {
        let mut reversed = s.clone();
        reversed.reverse();
        // Paths given twice keep the last one, so only compare when paths are distinct.
        let mut seen = std::collections::HashSet::new();
        prop_assume!(s.iter().all(|x| seen.insert(x.path.clone())));
        prop_assert_eq!(FolderTree::build(s, "T", sort), FolderTree::build(reversed, "T", sort));
    }
}

#[derive(Debug, Clone)]
enum Step {
    Key(usize),
    Select(String),
    Toggle(String),
    Change(Vec<FolderStat>),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0usize..4).prop_map(Step::Key),
        path().prop_map(Step::Select),
        path().prop_map(Step::Toggle),
        stats().prop_map(Step::Change),
    ]
}

proptest! {
    #[test]
    fn the_selection_is_always_a_folder_you_can_see(
        start in tree(),
        steps in prop::collection::vec(step(), 0..30),
    ) {
        const KEYS: [Action; 4] = [
            Action::NextFolder,
            Action::PreviousFolder,
            Action::ExpandFolder,
            Action::CollapseFolder,
        ];
        let mut view = TreeView::new(start);
        for step in steps {
            match step {
                Step::Key(i) => { view.handle(KEYS[i]); }
                Step::Select(p) => { view.select(&p); }
                Step::Toggle(p) => { view.toggle(&p); }
                Step::Change(s) => {
                    let new = FolderTree::build(s, "Top", view.tree().sort());
                    let was = view.selected().map(str::to_owned);
                    let delta = diff(view.tree(), &new);
                    let notice = view.apply(&delta);
                    prop_assert_eq!(view.tree(), &new);
                    // The selection only moves if its folder went, and then the user is told.
                    match (&was, view.selected()) {
                        (Some(w), Some(now)) if w == now => prop_assert!(notice.is_none()),
                        (Some(w), _) => prop_assert!(!new.contains(w) && notice.is_some()),
                        (None, now) => prop_assert!(now.is_none() && notice.is_none()),
                    }
                }
            }
            let rows = view.rows();
            if let Some(selected) = view.selected() {
                prop_assert!(rows.iter().any(|r| r.path == selected), "{selected} is hidden");
                prop_assert_eq!(rows.iter().filter(|r| r.selected).count(), 1);
            }
            // Rows are a depth-first list: each row is one deeper than its parent's row at most.
            let mut last_depth = 0;
            for (i, row) in rows.iter().enumerate() {
                prop_assert!(i == 0 && row.depth == 0 || row.depth <= last_depth + 1);
                last_depth = row.depth;
            }
        }
    }
}
