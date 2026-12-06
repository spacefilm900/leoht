//! What a web view that reloads is told again (it starts with nothing, while the backend still
//! has the folder open).

use leoht_ui_model::display_folder_name;

use super::View;
use crate::dto::UiEvent;

impl View {
    /// The current state as messages, in the order a fresh web view needs them.
    #[must_use]
    pub fn replay(&self) -> Vec<UiEvent> {
        let mut out = vec![UiEvent::Opened(display_folder_name(&self.root_name))];
        if self.tree.is_some() {
            out.push(self.tree_event());
        }
        out.extend(self.scan.clone().map(UiEvent::Scan));
        out.extend(self.folder_view().map(UiEvent::Folder));
        out
    }
}
