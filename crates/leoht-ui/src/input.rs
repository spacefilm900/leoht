//! Keyboard input: egui's keys turned into the model's keys, then into actions through the
//! action table (`leoht_ui_model::action_for_key`), so every shortcut lives in one place.

use eframe::egui;
use leoht_ui_model::actions::action_for_key;
use leoht_ui_model::{Action, Key, KeyName, Scope};

/// The model's name for an egui key, for the keys the action table uses.
#[must_use]
pub fn key_name(key: egui::Key) -> Option<KeyName> {
    use egui::Key as K;
    Some(match key {
        K::ArrowLeft => KeyName::Left,
        K::ArrowRight => KeyName::Right,
        K::ArrowUp => KeyName::Up,
        K::ArrowDown => KeyName::Down,
        K::Home => KeyName::Home,
        K::End => KeyName::End,
        K::Enter => KeyName::Return,
        K::Escape => KeyName::Escape,
        K::Tab => KeyName::Tab,
        K::Slash => KeyName::Char('/'),
        K::Plus | K::Equals => KeyName::Char('+'),
        K::Minus => KeyName::Char('-'),
        K::A => KeyName::Char('a'),
        K::O => KeyName::Char('o'),
        K::Q => KeyName::Char('q'),
        K::R => KeyName::Char('r'),
        _ => return None,
    })
}

/// The model's key for an egui key press with its modifiers. On a Mac `command` is ⌘.
#[must_use]
pub fn model_key(key: egui::Key, modifiers: egui::Modifiers) -> Option<Key> {
    Some(Key {
        name: key_name(key)?,
        command: modifiers.command,
        shift: modifiers.shift,
        option: modifiers.alt,
        // On a Mac Control is its own key; elsewhere egui reports Ctrl as `command` too.
        control: modifiers.ctrl && !modifiers.command,
    })
}

/// The actions asked for by this frame's key presses with `focus` in the window, in order. The
/// keys used are taken out of the input, so egui's own Tab handling does not also act on them.
#[must_use]
pub fn actions_this_frame(ctx: &egui::Context, focus: Scope) -> Vec<Action> {
    ctx.input_mut(|input| {
        let mut actions = Vec::new();
        let mut used = Vec::new();
        for event in &input.events {
            if let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
                && let Some(action) =
                    model_key(*key, *modifiers).and_then(|k| action_for_key(k, focus))
            {
                actions.push(action);
                used.push((*modifiers, *key));
            }
        }
        for (modifiers, key) in used {
            input.consume_key(modifiers, key);
        }
        actions
    })
}

/// egui moves its own keyboard focus between widgets while the frame is drawn, so Tab would
/// also ring a menu title. Leoht keeps its own focus (folder list or grid); call this at the
/// end of a frame in which a Leoht key was used to drop egui's (UX-007).
pub fn drop_widget_focus(ctx: &egui::Context) {
    if let Some(id) = ctx.memory(egui::Memory::focused) {
        ctx.memory_mut(|memory| memory.surrender_focus(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_o_is_choose_a_folder_from_anywhere() {
        let key = model_key(egui::Key::O, egui::Modifiers::COMMAND);
        assert_eq!(
            key.and_then(|k| action_for_key(k, Scope::Folders)),
            Some(Action::OpenFolder)
        );
    }

    #[test]
    fn arrows_move_in_the_folder_list_when_it_has_the_focus() {
        let down = model_key(egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert_eq!(
            down.and_then(|k| action_for_key(k, Scope::Folders)),
            Some(Action::NextFolder)
        );
        let right = model_key(egui::Key::ArrowRight, egui::Modifiers::NONE);
        assert_eq!(
            right.and_then(|k| action_for_key(k, Scope::Folders)),
            Some(Action::ExpandFolder)
        );
    }

    #[test]
    fn shift_tab_is_the_previous_area() {
        let key = model_key(egui::Key::Tab, egui::Modifiers::SHIFT);
        assert_eq!(
            key.and_then(|k| action_for_key(k, Scope::Folders)),
            Some(Action::FocusPrevious)
        );
    }
}
