//! What the folder list shows and what the keys do: which folders are open, which one is
//! selected, and the visible rows in order (FR-BRW-01, FR-FND-15).
//!
//! The arrow keys follow Finder's list: Down and Up move through the visible rows, Right opens
//! a closed folder (and from an open one steps into its first inner folder), Left closes an open
//! folder (and from a closed one steps out to the folder around it).

use std::collections::BTreeSet;

use super::{FolderTree, TreeDelta, parent};
use crate::actions::Action;
use crate::display::display_folder_name;
use crate::sort::Sort;
use crate::strings::Str;

/// One line of the folder list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Library-relative path: the folder's identity.
    pub path: String,
    /// The name to show.
    pub name: String,
    /// How far in it is drawn (the top folder is 0).
    pub depth: usize,
    /// Photos in the folder and every folder below it: the number shown beside the name.
    pub total: u64,
    /// True if there are folders inside it (so there is something to open).
    pub has_children: bool,
    /// True if it is open (its inner folders are listed below it).
    pub expanded: bool,
    /// True if it is the selected folder.
    pub selected: bool,
}

/// What a key or click did, so the front end knows what to redo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeEffect {
    /// Nothing changed.
    Nothing,
    /// Folders were opened or closed; the rows are different, the selection is the same.
    Reshaped,
    /// A different folder is selected (the grid must show its photos).
    Selected,
}

/// The tree plus what is open and selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeView {
    tree: FolderTree,
    expanded: BTreeSet<String>,
    selected: Option<String>,
}

impl TreeView {
    /// A view of `tree`: the top folder open, nothing selected.
    #[must_use]
    pub fn new(tree: FolderTree) -> Self {
        let mut expanded = BTreeSet::new();
        expanded.insert(String::new());
        Self {
            tree,
            expanded,
            selected: None,
        }
    }

    /// The tree underneath.
    #[must_use]
    pub const fn tree(&self) -> &FolderTree {
        &self.tree
    }

    /// The selected folder's path, if one is selected.
    #[must_use]
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// True if the folder at `path` is open.
    #[must_use]
    pub fn is_expanded(&self, path: &str) -> bool {
        self.expanded.contains(path)
    }

    /// The rows to draw, top to bottom.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.tree.contains("") {
            self.push_rows("", 0, &mut rows);
        }
        rows
    }

    fn push_rows(&self, path: &str, depth: usize, rows: &mut Vec<Row>) {
        let Some(node) = self.tree.node(path) else {
            return;
        };
        let expanded = self.is_expanded(path) && !node.children.is_empty();
        rows.push(Row {
            path: node.path.clone(),
            name: display_folder_name(&node.name),
            depth,
            total: node.total,
            has_children: !node.children.is_empty(),
            expanded,
            selected: self.selected.as_deref() == Some(path),
        });
        if expanded {
            for child in &node.children {
                self.push_rows(child, depth + 1, rows);
            }
        }
    }

    /// Selects the folder at `path` and opens the folders around it so it can be seen. Does
    /// nothing if the tree has no such folder.
    pub fn select(&mut self, path: &str) -> TreeEffect {
        if !self.tree.contains(path) {
            return TreeEffect::Nothing;
        }
        let mut at = parent(path);
        while let Some(up) = at {
            self.expanded.insert(up.to_owned());
            at = parent(up);
        }
        if self.selected.as_deref() == Some(path) {
            return TreeEffect::Reshaped;
        }
        self.selected = Some(path.to_owned());
        TreeEffect::Selected
    }

    /// Opens or closes the folder at `path` (a click on its arrow). Closing a folder that holds
    /// the selection moves the selection to that folder, so it never disappears from view.
    pub fn toggle(&mut self, path: &str) -> TreeEffect {
        if self.tree.node(path).is_none_or(|n| n.children.is_empty()) {
            return TreeEffect::Nothing;
        }
        if self.expanded.remove(path) {
            let holds_selection = self
                .selected
                .as_deref()
                .is_some_and(|s| s != path && is_inside(s, path));
            if holds_selection {
                self.selected = Some(path.to_owned());
                return TreeEffect::Selected;
            }
        } else {
            self.expanded.insert(path.to_owned());
        }
        TreeEffect::Reshaped
    }

    /// Changes the order folders are listed in; what is open and selected stays.
    pub fn set_sort(&mut self, sort: Sort) {
        self.tree.set_sort(sort);
    }

    /// Does what a folder-list action asks. Other actions do nothing here.
    pub fn handle(&mut self, action: Action) -> TreeEffect {
        let rows = self.rows();
        let at = rows.iter().position(|r| r.selected);
        match action {
            Action::NextFolder => {
                let next = at.map_or(0, |i| (i + 1).min(rows.len().saturating_sub(1)));
                self.move_to(&rows, next)
            }
            Action::PreviousFolder => {
                let previous = at.map_or(0, |i| i.saturating_sub(1));
                self.move_to(&rows, previous)
            }
            Action::ExpandFolder => match at.map(|i| &rows[i]) {
                Some(row) if row.has_children && !row.expanded => {
                    self.expanded.insert(row.path.clone());
                    TreeEffect::Reshaped
                }
                Some(row) if row.has_children => {
                    let first = self
                        .tree
                        .node(&row.path)
                        .and_then(|n| n.children.first().cloned());
                    first.map_or(TreeEffect::Nothing, |child| self.select(&child))
                }
                _ => TreeEffect::Nothing,
            },
            Action::CollapseFolder => match at.map(|i| &rows[i]) {
                Some(row) if row.expanded => {
                    self.expanded.remove(&row.path);
                    TreeEffect::Reshaped
                }
                Some(row) => parent(&row.path).map_or(TreeEffect::Nothing, |up| self.select(up)),
                None => TreeEffect::Nothing,
            },
            _ => TreeEffect::Nothing,
        }
    }

    fn move_to(&mut self, rows: &[Row], index: usize) -> TreeEffect {
        match rows.get(index) {
            Some(row) if self.selected.as_deref() != Some(row.path.as_str()) => {
                self.selected = Some(row.path.clone());
                TreeEffect::Selected
            }
            _ => TreeEffect::Nothing,
        }
    }

    /// Applies a change from the backend in place. What is open stays open (for folders still
    /// there); if the selected folder is gone the selection moves to the nearest folder around
    /// it that is still shown, and the text to tell the user is returned.
    pub fn apply(&mut self, delta: &TreeDelta) -> Option<Str> {
        self.tree.apply(delta);
        let tree = &self.tree;
        // The top folder stays open even if the tree was empty for a moment.
        self.expanded.retain(|p| p.is_empty() || tree.contains(p));
        let selected = self.selected.clone()?;
        if tree.contains(&selected) {
            return None;
        }
        let kept = tree.nearest_shown(&selected).map(str::to_owned);
        let notice = if kept.is_some() {
            Str::FolderGoneNotice
        } else {
            Str::FolderGoneNothingLeft
        };
        self.selected = kept;
        Some(notice)
    }
}

/// True if `path` is somewhere inside `folder`.
fn is_inside(path: &str, folder: &str) -> bool {
    folder.is_empty()
        || path
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
}
