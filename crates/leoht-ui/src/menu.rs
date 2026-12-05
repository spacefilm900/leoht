//! The menu bar, built from the action table: every action whose routes include a menu appears
//! in that menu with its key, so a shortcut can never be missing from the menus.
//!
//! This is egui's menu bar inside the window, not the Mac's own menu bar at the top of the
//! screen; that difference is a known Mac-native gap (usability review, tag `mac-native`).

use eframe::egui;
use leoht_ui_model::{Action, Menu, Route};

/// The menus, in the order a Mac shows them.
pub const MENUS: [Menu; 5] = [Menu::File, Menu::Edit, Menu::View, Menu::Go, Menu::Help];

/// The actions in `menu`, in table order.
#[must_use]
pub fn items(menu: Menu) -> Vec<Action> {
    Action::ALL
        .iter()
        .copied()
        .filter(|a| a.info().routes.contains(&Route::Menu(menu)))
        .collect()
}

/// Draws the menu bar. `enabled` says which actions work right now; `extra` adds items that
/// are not in the action table (trial-only ones) to a menu. Returns what was chosen.
pub fn bar(
    ui: &mut egui::Ui,
    enabled: impl Fn(Action) -> bool,
    mut extra: impl FnMut(Menu, &mut egui::Ui),
) -> Option<Action> {
    let mut chosen = None;
    egui::MenuBar::new().ui(ui, |ui| {
        for menu in MENUS {
            let actions = items(menu);
            ui.menu_button(menu.title().text(), |ui| {
                for action in actions {
                    let info = action.info();
                    let keys = info
                        .key
                        .map(leoht_ui_model::Key::display)
                        .unwrap_or_default();
                    let button = egui::Button::new(info.label.text()).shortcut_text(keys);
                    if ui
                        .add_enabled(enabled(action), button)
                        .on_hover_text(info.description.text())
                        .clicked()
                    {
                        chosen = Some(action);
                        ui.close();
                    }
                }
                extra(menu, ui);
            });
        }
    });
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_menu_has_something_in_it() {
        for menu in MENUS {
            assert!(!items(menu).is_empty(), "{menu:?}");
        }
    }

    #[test]
    fn choose_a_folder_is_in_the_file_menu() {
        assert!(items(Menu::File).contains(&Action::OpenFolder));
    }
}
