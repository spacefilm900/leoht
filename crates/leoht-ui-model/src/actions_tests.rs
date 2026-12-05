//! Tests for the action table (FR-FND-15: every action has a visible route and is in the
//! shortcut sheet; FR-BRW-03: the sheet comes from the same table).

#![allow(
    clippy::assert_is_empty,
    reason = "an assertion on `is_empty()` reads best in a test"
)]

use std::collections::HashSet;

use super::*;
use crate::strings::{Kind, lint};

#[test]
fn every_action_has_its_own_row_with_words_and_a_visible_route() {
    let mut seen = HashSet::new();
    for action in Action::ALL {
        let info = action.info();
        assert_eq!(info.action, *action);
        assert!(seen.insert(*action), "{action:?} listed twice");
        assert_eq!(info.label.kind(), Kind::Label, "{action:?}");
        assert_eq!(info.description.kind(), Kind::Message, "{action:?}");
        assert!(!info.routes.is_empty(), "{action:?} has no visible route");
        assert!(lint(info.label.text(), Kind::Label).is_empty());
    }
}

#[test]
fn no_key_does_two_things_in_the_same_place() {
    for a in Action::ALL {
        for b in Action::ALL {
            let (a, b) = (a.info(), b.info());
            if a.action != b.action && a.key.is_some() && a.key == b.key {
                assert!(
                    !a.scope.overlaps(b.scope),
                    "{:?} and {:?} share {:?}",
                    a.action,
                    b.action,
                    a.key
                );
            }
        }
    }
}

#[test]
fn every_key_is_in_the_shortcut_sheet_and_the_sheet_has_nothing_else() {
    let sheet = shortcut_sheet();
    let in_sheet: Vec<Str> = sheet
        .iter()
        .flat_map(|s| s.rows.iter().map(|r| r.label))
        .collect();
    let with_keys: Vec<Str> = Action::ALL
        .iter()
        .map(|a| a.info())
        .filter(|i| i.key.is_some())
        .map(|i| i.label)
        .collect();
    assert_eq!(in_sheet.len(), with_keys.len());
    for label in with_keys {
        assert!(
            in_sheet.contains(&label),
            "{label:?} missing from the sheet"
        );
    }
    assert!(sheet.iter().all(|s| !s.rows.is_empty()));
}

#[test]
fn the_sheet_writes_keys_the_mac_way() {
    let sheet = shortcut_sheet();
    let keys: Vec<&str> = sheet
        .iter()
        .flat_map(|s| s.rows.iter().map(|r| r.keys.as_str()))
        .collect();
    for expected in ["⌘O", "⇧⌘A", "←", "Esc", "Return", "⇧Tab", "⌘+"] {
        assert!(keys.contains(&expected), "{expected} not in {keys:?}");
    }
}

#[test]
fn a_key_is_looked_up_by_where_the_focus_is() {
    let right = Key::plain(KeyName::Right);
    assert_eq!(
        action_for_key(right, Scope::Folders),
        Some(Action::ExpandFolder)
    );
    assert_eq!(action_for_key(right, Scope::Grid), Some(Action::MoveRight));
    assert_eq!(
        action_for_key(right, Scope::Viewer),
        Some(Action::NextPhoto)
    );
    let open = Key::command(KeyName::Char('o'));
    for focus in Scope::ALL {
        assert_eq!(action_for_key(open, focus), Some(Action::OpenFolder));
    }
    assert_eq!(
        action_for_key(Key::plain(KeyName::Char('z')), Scope::Grid),
        None
    );
}

#[test]
fn every_bound_key_finds_its_action_in_its_own_scope() {
    for action in Action::ALL {
        let info = action.info();
        let Some(key) = info.key else { continue };
        let focus = if info.scope == Scope::Everywhere {
            Scope::Grid
        } else {
            info.scope
        };
        assert_eq!(action_for_key(key, focus), Some(*action), "{action:?}");
    }
}

#[test]
fn key_symbols_follow_the_mac_order() {
    let all = Key {
        name: KeyName::Char('x'),
        command: true,
        shift: true,
        option: true,
        control: true,
    };
    assert_eq!(all.display(), "⌃⌥⇧⌘X");
    assert_eq!(Key::plain(KeyName::Escape).display(), "Esc");
}

#[test]
fn a_build_without_the_large_view_has_no_large_view_section() {
    let sheet = shortcut_sheet_for(|a| a.info().scope != Scope::Viewer);
    assert!(sheet.iter().all(|s| s.title != Str::SheetViewer));
    assert_eq!(sheet.len(), shortcut_sheet().len() - 1);
}
