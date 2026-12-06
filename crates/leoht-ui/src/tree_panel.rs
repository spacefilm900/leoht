//! The folder list on the left: the sort control, then one row per shown folder with its
//! disclosure arrow, name and photo count. Drawing and clicks only; what a click means is
//! decided by `Session`.

use eframe::egui;
use leoht_ui_model::strings::folder_count_tooltip;
use leoht_ui_model::{Action, Sort, SortKey, Str, TreeView};

/// What the user did in the folder list this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeInput {
    /// Clicked a folder.
    Select(String),
    /// Clicked a folder's arrow.
    Toggle(String),
    /// Chose a command from a folder's right-click menu (the folder is selected first).
    Menu(String, Action),
    /// Changed the order.
    Sort(Sort),
}

/// What the folder list reports after drawing.
#[derive(Debug, Default)]
pub struct Drawn {
    /// What the user did in it.
    pub input: Vec<TreeInput>,
    /// True if one of its rows holds the keyboard focus (so the arrow keys are its own).
    pub has_focus: bool,
}

const INDENT: f32 = 14.0;

fn sort_label(key: SortKey) -> &'static str {
    match key {
        SortKey::Name => Str::SortName.text(),
        SortKey::Date => Str::SortDate.text(),
        SortKey::Size => Str::SortSize.text(),
    }
}

/// Draws the sort control and returns a new order if it was changed.
fn sort_control(ui: &mut egui::Ui, sort: Sort) -> Option<Sort> {
    let mut chosen = sort;
    ui.horizontal(|ui| {
        // The label reads first, as on a Mac (UX-005).
        let label = ui.label(Str::SortByLabel.text());
        egui::ComboBox::from_id_salt("sort-by")
            .selected_text(sort_label(chosen.key))
            .show_ui(ui, |ui| {
                for key in SortKey::ALL {
                    ui.selectable_value(&mut chosen.key, key, sort_label(key));
                }
            })
            .response
            .labelled_by(label.id);
    });
    ui.checkbox(&mut chosen.descending, Str::SortReverse.text());
    (chosen != sort).then_some(chosen)
}

/// Draws the folder list. `focused` draws the selection in the accent colour and keeps it in
/// view; `scroll_to_selection` scrolls it into view (after a key press).
pub fn draw(
    ui: &mut egui::Ui,
    tree: &TreeView,
    sort: Sort,
    focused: bool,
    scroll_to_selection: bool,
) -> Drawn {
    let mut input = Vec::new();
    let mut has_focus = false;
    ui.heading(Str::FolderListHeading.text());
    if let Some(sort) = sort_control(ui, sort) {
        input.push(TreeInput::Sort(sort));
    }
    ui.separator();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for row in tree.rows() {
                ui.horizontal(|ui| {
                    #[allow(clippy::cast_precision_loss, reason = "a nesting depth, small")]
                    ui.add_space(row.depth as f32 * INDENT);
                    if row.has_children {
                        let (arrow, label) = if row.expanded {
                            ("▾", Str::CollapseFolderLabel)
                        } else {
                            ("▸", Str::ExpandFolderLabel)
                        };
                        let response = ui
                            .add(egui::Button::new(arrow).frame(false))
                            .on_hover_text(label.text());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, label.text())
                        });
                        has_focus |= response.has_focus();
                        if response.clicked() {
                            input.push(TreeInput::Toggle(row.path.clone()));
                        }
                    } else {
                        ui.add_space(INDENT + ui.spacing().item_spacing.x);
                    }
                    let mut text = egui::RichText::new(&row.name);
                    if row.selected && focused {
                        text = text.strong();
                    }
                    let response = ui.selectable_label(row.selected, text);
                    has_focus |= response.has_focus();
                    ui.weak(row.total.to_string())
                        .on_hover_text(folder_count_tooltip(row.total));
                    if response.clicked() {
                        input.push(TreeInput::Select(row.path.clone()));
                    }
                    response.context_menu(|ui| {
                        let info = Action::RevealInFinder.info();
                        if ui.button(info.label.text()).clicked() {
                            input.push(TreeInput::Menu(row.path.clone(), Action::RevealInFinder));
                            ui.close();
                        }
                    });
                    if row.selected && scroll_to_selection {
                        response.scroll_to_me(None);
                    }
                });
            }
        });
    Drawn { input, has_focus }
}
