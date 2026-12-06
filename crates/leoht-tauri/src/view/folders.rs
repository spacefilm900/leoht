//! How a new folder list changes what is selected and what is asked: the part of `View` that
//! reacts to `Folders` news.

use leoht_ui_model::tree::diff;
use leoht_ui_model::{FolderTree, TreeEffect, TreeView};

use super::View;
use crate::dto::UiEvent;
use crate::present::Out;

impl View {
    pub(super) fn folders_changed(&mut self, tree: FolderTree, out: &mut Out) {
        let Some(view) = self.tree.as_mut() else {
            let mut view = TreeView::new(tree);
            let first = self
                .wanted
                .clone()
                .filter(|w| view.tree().contains(w))
                .unwrap_or_default();
            let selected = view.select(&first) == TreeEffect::Selected;
            self.tree = Some(view);
            out.ui.push(self.tree_event());
            if selected {
                self.selection_changed(out);
            }
            return;
        };
        let before = view.selected().and_then(|s| view.tree().node(s)).cloned();
        view.apply(&diff(view.tree(), &tree));
        let wanted_found = self
            .wanted
            .as_ref()
            .is_some_and(|w| view.tree().contains(w));
        if wanted_found && let Some(wanted) = self.wanted.take() {
            view.select(&wanted);
        }
        if view.selected().is_none() {
            // Nothing selected yet (the first list was empty): select as on the first list. A
            // wanted folder the scan has not found yet stays wanted for the next list.
            let first = self
                .wanted
                .clone()
                .filter(|w| view.tree().contains(w))
                .unwrap_or_default();
            if self.wanted.as_deref() == Some(first.as_str()) {
                self.wanted = None;
            }
            view.select(&first);
        }
        let after = view.selected().and_then(|s| view.tree().node(s)).cloned();
        out.ui.push(self.tree_event());
        match (before, after) {
            (Some(b), Some(a)) if b.path == a.path => {
                // Same folder, new contents: count again (same view, so pages stay valid only
                // until the new count arrives) and refresh the tiles.
                if b != a {
                    self.count = None;
                    out.commands.extend(self.count_question());
                    self.covers.forget();
                    self.ask_covers(out);
                    out.ui.extend(self.folder_view().map(UiEvent::Folder));
                }
            }
            _ => self.selection_changed(out),
        }
    }
}
