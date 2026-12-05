//! The main area: the welcome screen, the empty and error screens, and (for now) the selected
//! folder's name and count. The photo grid takes over the folder view in the next step.

use eframe::egui;
use leoht_ui_model::empty_states::EmptyState;
use leoht_ui_model::strings::photo_count;
use leoht_ui_model::{Action, ErrorKind, Str};

use crate::session::View;

/// Space around the centred screens.
const MARGIN: f32 = 48.0;

/// A centred block of text with buttons under it; returns the button pressed.
fn card(
    ui: &mut egui::Ui,
    title: &str,
    lines: &[&str],
    buttons: &[(Action, bool)],
) -> Option<Action> {
    let mut pressed = None;
    ui.vertical_centered(|ui| {
        ui.add_space(MARGIN);
        ui.heading(title);
        ui.add_space(8.0);
        ui.set_max_width(440.0);
        for line in lines {
            ui.label(*line);
        }
        ui.add_space(16.0);
        for (action, primary) in buttons {
            let info = action.info();
            let mut button = egui::Button::new(info.label.text()).min_size(egui::vec2(220.0, 32.0));
            if *primary {
                button = button.fill(ui.visuals().selection.bg_fill);
            }
            if ui
                .add(button)
                .on_hover_text(info.description.text())
                .clicked()
            {
                pressed = Some(*action);
            }
            ui.add_space(6.0);
        }
    });
    pressed
}

/// An empty screen from the empty-state table. `can` says which offers this build can do (no
/// sample button without sample photos).
pub fn empty(ui: &mut egui::Ui, state: EmptyState, can: impl Fn(Action) -> bool) -> Option<Action> {
    let info = state.info();
    let buttons: Vec<(Action, bool)> = info
        .offers
        .iter()
        .filter(|o| can(o.action))
        .map(|o| (o.action, o.primary))
        .collect();
    card(ui, info.title.text(), &[info.hint.text()], &buttons)
}

/// An error screen from the error table: what happened, why, what to do, and the way forward.
/// `can` leaves out what this build cannot do (no folder dialog off the Mac).
pub fn error(ui: &mut egui::Ui, kind: ErrorKind, can: impl Fn(Action) -> bool) -> Option<Action> {
    let info = kind.info();
    let mut buttons = vec![(info.action, true)];
    if info.action != Action::OpenFolder {
        buttons.push((Action::OpenFolder, false));
    }
    buttons.retain(|(action, _)| can(*action));
    card(
        ui,
        info.title.text(),
        &[info.explanation.text(), info.next_step.text()],
        &buttons,
    )
}

/// The main area for an opened folder.
pub fn view(ui: &mut egui::Ui, view: &View, can: impl Fn(Action) -> bool) -> Option<Action> {
    match view {
        View::Loading => {
            ui.vertical_centered(|ui| {
                ui.add_space(MARGIN);
                ui.heading(Str::OpeningTitle.text());
                ui.add(egui::Spinner::new());
            });
            None
        }
        View::Error(kind) => error(ui, *kind, can),
        View::LibraryEmpty => empty(ui, EmptyState::LibraryEmpty, can),
        View::FolderEmpty => empty(ui, EmptyState::FolderEmpty, can),
        View::Folder { name, photos } => {
            ui.heading(name);
            ui.label(photo_count(u64::try_from(*photos).unwrap_or(u64::MAX)));
            None
        }
    }
}
