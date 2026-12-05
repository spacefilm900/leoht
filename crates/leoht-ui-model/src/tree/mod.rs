//! The folder tree: the folders a library has photos in, with the folders around them, counts
//! that add up, and the order the user chose (ADR-0010 section 5, FR-BRW-01).
//!
//! [`FolderTree`] is built from one [`FolderStat`] per folder that has photos *directly* in it
//! (what `folder_counts` gives, plus size and date totals for those two sort orders). Folders
//! with no photos anywhere inside are not shown; a folder with none of its own but photos in a
//! folder below it is shown, because it is the way to get there. Counts include everything
//! below a folder.
//!
//! * [`delta`]: what changed between two trees, and applying it.
//! * [`view`]: what is open and selected, and what the arrow keys do.
//!
//! Nothing here draws anything or reads a disk, so all of it is tested with plain values.

pub mod delta;
pub mod view;

use std::collections::{BTreeMap, HashMap};

use crate::sort::{Sort, SortKey};
use crate::source::FolderEntry;

pub use delta::{TreeDelta, diff};
pub use view::{Row, TreeEffect, TreeView};

/// What is known about one folder's own photos (not the folders inside it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderStat {
    /// Library-relative path with `/` separators; empty for the library's top folder.
    pub path: String,
    /// Photos directly in this folder. A folder with none is not shown on its own account.
    pub photo_count: u64,
    /// Their total size in bytes (for sorting by size).
    pub total_bytes: u64,
    /// The newest last-modified time among them, seconds since the Unix epoch (for sorting by date).
    pub newest_unix_secs: i64,
}

impl From<&FolderEntry> for FolderStat {
    /// A stat from a plain folder entry: no size or date known, so those sorts see zero.
    fn from(entry: &FolderEntry) -> Self {
        Self {
            path: entry.path.clone(),
            photo_count: entry.photo_count,
            total_bytes: 0,
            newest_unix_secs: 0,
        }
    }
}

/// One folder in the tree, with what is inside it added up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    /// Library-relative path (empty for the top folder).
    pub path: String,
    /// The name shown: the last part of the path (the library's name for the top folder).
    pub name: String,
    /// Photos directly in this folder.
    pub direct: u64,
    /// Photos in this folder and every folder below it.
    pub total: u64,
    /// Bytes in this folder and every folder below it.
    pub total_bytes: u64,
    /// Newest modified time in this folder and below.
    pub newest_unix_secs: i64,
    /// Paths of the folders directly inside, in the tree's sort order.
    pub children: Vec<String>,
}

/// The tree. It keeps the stats it was built from, so a change can be applied to them and the
/// tree rebuilt: the result is by construction what building from scratch would give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderTree {
    root_name: String,
    sort: Sort,
    stats: BTreeMap<String, FolderStat>,
    nodes: HashMap<String, Node>,
}

/// The folder containing `path`, or `None` for the top folder.
#[must_use]
pub fn parent(path: &str) -> Option<&str> {
    if path.is_empty() {
        None
    } else {
        Some(path.rfind('/').map_or("", |i| &path[..i]))
    }
}

/// The last part of a path.
fn leaf(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl FolderTree {
    /// Builds the tree. `root_name` is what the top folder is called on screen. Paths are
    /// cleaned of stray `/` at either end; folders with no photos are left out (their
    /// ancestors stay only if something below them has photos); a path given twice counts once
    /// (the last wins).
    #[must_use]
    pub fn build(stats: impl IntoIterator<Item = FolderStat>, root_name: &str, sort: Sort) -> Self {
        // Last entry per path first, then drop the empty ones, so a later empty entry removes
        // an earlier one.
        let mut stats: BTreeMap<String, FolderStat> = stats
            .into_iter()
            .map(|s| {
                let path = s.path.trim_matches('/').to_owned();
                (path.clone(), FolderStat { path, ..s })
            })
            .collect();
        stats.retain(|_, s| s.photo_count > 0);
        Self::from_parts(root_name.to_owned(), sort, stats)
    }

    fn from_parts(root_name: String, sort: Sort, stats: BTreeMap<String, FolderStat>) -> Self {
        let mut tree = Self {
            root_name,
            sort,
            stats,
            nodes: HashMap::new(),
        };
        tree.rebuild();
        tree
    }

    /// Adds up the totals and orders the children from the stats.
    fn rebuild(&mut self) {
        let mut nodes: HashMap<String, Node> = HashMap::new();
        for stat in self.stats.values() {
            let mut at = Some(stat.path.as_str());
            while let Some(path) = at {
                let node = nodes.entry(path.to_owned()).or_insert_with(|| Node {
                    path: path.to_owned(),
                    name: if path.is_empty() {
                        self.root_name.clone()
                    } else {
                        leaf(path).to_owned()
                    },
                    direct: 0,
                    total: 0,
                    total_bytes: 0,
                    newest_unix_secs: i64::MIN,
                    children: Vec::new(),
                });
                node.total += stat.photo_count;
                node.total_bytes += stat.total_bytes;
                node.newest_unix_secs = node.newest_unix_secs.max(stat.newest_unix_secs);
                if path == stat.path {
                    node.direct = stat.photo_count;
                }
                at = parent(path);
            }
        }
        let paths: Vec<String> = nodes.keys().filter(|p| !p.is_empty()).cloned().collect();
        for path in paths {
            let up = parent(&path).unwrap_or("").to_owned();
            if let Some(node) = nodes.get_mut(&up) {
                node.children.push(path);
            }
        }
        let sort = self.sort;
        let order: HashMap<String, (String, u64, i64)> = nodes
            .values()
            .map(|n| {
                let name = n.name.to_lowercase();
                (n.path.clone(), (name, n.total_bytes, n.newest_unix_secs))
            })
            .collect();
        for node in nodes.values_mut() {
            node.children.sort_by(|a, b| {
                let (ka, kb) = (&order[a], &order[b]);
                let by_key = match sort.key {
                    SortKey::Name => ka.0.cmp(&kb.0),
                    SortKey::Size => ka.1.cmp(&kb.1),
                    SortKey::Date => ka.2.cmp(&kb.2),
                };
                let by_key = if sort.descending {
                    by_key.reverse()
                } else {
                    by_key
                };
                by_key.then_with(|| a.cmp(b))
            });
        }
        self.nodes = nodes;
    }

    /// The order folders are in.
    #[must_use]
    pub const fn sort(&self) -> Sort {
        self.sort
    }

    /// Changes the order; nothing else about the tree changes.
    pub fn set_sort(&mut self, sort: Sort) {
        if sort != self.sort {
            self.sort = sort;
            self.rebuild();
        }
    }

    /// The folder at `path`, if the tree shows it.
    #[must_use]
    pub fn node(&self, path: &str) -> Option<&Node> {
        self.nodes.get(path)
    }

    /// True if the tree shows `path`.
    #[must_use]
    pub fn contains(&self, path: &str) -> bool {
        self.nodes.contains_key(path)
    }

    /// True if no folder has any photo.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// How many folders the tree shows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// The stats the tree was built from, in path order.
    pub fn stats(&self) -> impl Iterator<Item = &FolderStat> {
        self.stats.values()
    }

    /// `path` if the tree shows it, otherwise its nearest ancestor that it shows, or `None` if
    /// the tree shows no such folder.
    #[must_use]
    pub fn nearest_shown<'a>(&self, path: &'a str) -> Option<&'a str> {
        let mut at = Some(path);
        while let Some(p) = at {
            if self.contains(p) {
                return Some(p);
            }
            at = parent(p);
        }
        None
    }
}

#[cfg(test)]
mod prop_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod view_tests;
