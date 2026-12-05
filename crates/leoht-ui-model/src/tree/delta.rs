//! What changed between two folder trees, and applying it (ADR-0010 section 5).
//!
//! The backend works out which folders a batch of changes touched, builds the new stats for
//! them and sends a [`TreeDelta`]; the front end applies it to its tree in place, so what is
//! open and selected stays as it was ([`super::TreeView::apply`]). The rule the tests hold it to:
//! for two trees with the same top-folder name and sort, applying `diff(old, new)` to `old`
//! gives exactly `new`. A delta is about folders only: the name and the sort belong to the
//! view and never travel in it.

use super::{FolderStat, FolderTree};

/// A change to the set of folders that have photos of their own.
///
/// A renamed folder is one removal and one addition: the tree has no way to know it is the same
/// folder, so what was open inside it is not carried over.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeDelta {
    /// Folders that no longer have photos directly in them.
    pub removed: Vec<String>,
    /// Folders that are new, or whose own photos changed (count, size or date).
    pub changed: Vec<FolderStat>,
}

impl TreeDelta {
    /// True if applying it would change nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty() && self.changed.is_empty()
    }
}

/// What to apply to `old` to get `new`. Both lists are in path order. Only the folders are
/// compared: `old` keeps its own top-folder name and sort, so `apply` gives `new` exactly only
/// when the two trees share them.
#[must_use]
pub fn diff(old: &FolderTree, new: &FolderTree) -> TreeDelta {
    let removed = old
        .stats
        .keys()
        .filter(|path| !new.stats.contains_key(*path))
        .cloned()
        .collect();
    let changed = new
        .stats
        .values()
        .filter(|stat| old.stats.get(&stat.path) != Some(*stat))
        .cloned()
        .collect();
    TreeDelta { removed, changed }
}

impl FolderTree {
    /// Applies a change: removes the folders it names, adds or replaces the others (one with no
    /// photos of its own is a removal), and recomputes the totals and the order. A removal of a
    /// folder the tree does not have is ignored.
    pub fn apply(&mut self, delta: &TreeDelta) {
        for path in &delta.removed {
            self.stats.remove(path.trim_matches('/'));
        }
        for stat in &delta.changed {
            let path = stat.path.trim_matches('/').to_owned();
            if stat.photo_count == 0 {
                self.stats.remove(&path);
            } else {
                self.stats.insert(
                    path.clone(),
                    FolderStat {
                        path,
                        ..stat.clone()
                    },
                );
            }
        }
        self.rebuild();
    }
}
