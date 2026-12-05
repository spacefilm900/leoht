//! Fixes from the first usability review (docs/process/usability/findings.md, UX-001 to
//! UX-008), each pinned by a test that failed before the fix.

#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::{build, fixture, folder_view, harness, step_until};
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use leoht_ui::session::{Scan, View};
use leoht_ui::{LeohtApp, StartOptions, status_line};
use leoht_ui_model::prefs::Preferences;
use leoht_ui_model::{Scope, Str};

fn samples_open() -> (common::Fixture, egui_kittest::Harness<'static, LeohtApp>) {
    let fixture = fixture(true);
    let mut harness = harness(&fixture.places);
    harness.run();
    harness.get_by_label(Str::OpenSamplesLabel.text()).click();
    step_until(&mut harness, |app| {
        matches!(folder_view(app), Some(View::Folder { .. }))
    });
    step_until(&mut harness, LeohtApp::is_settled);
    (fixture, harness)
}

/// UX-001: the status bar said it was still looking through a folder that is not there.
#[test]
fn a_missing_folder_has_no_looking_through_status() {
    let fixture = fixture(false);
    let app = LeohtApp::new(
        StartOptions {
            places: Some(fixture.places.clone()),
            folder: Some(fixture.dir.path().join("no-such-folder")),
            fresh: true,
        },
        Preferences::default(),
    );
    let mut harness = build(app);
    step_until(&mut harness, |app| {
        matches!(folder_view(app), Some(View::Error(_)))
    });
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label(&Str::ScanRunningStatus.with_count(0))
            .is_none()
    );
}

/// UX-002: the status bar gave a number of damaged photos that did not match the tiles.
#[test]
fn the_status_bar_does_not_count_damaged_photos() {
    let line = status_line(Scan::Done {
        photos: 18,
        damaged: 1,
    });
    assert!(line.contains(Str::ScanDamagedStatus.text()), "{line}");
    assert!(!line.contains("1 of"), "{line}");
}

/// UX-003: the shortcut sheet listed keys for things this build cannot do yet.
#[test]
fn the_shortcut_sheet_lists_only_what_this_build_can_do() {
    let (_fixture, mut harness) = samples_open();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Slash);
    harness.run_steps(3);
    let _ = harness.get_by_label(Str::LargerTilesLabel.text());
    for missing in [
        Str::OpenPhotoLabel,
        Str::SelectAllLabel,
        Str::NextPhotoLabel,
        Str::SheetViewer,
    ] {
        assert!(
            harness.query_by_label(missing.text()).is_none(),
            "{missing:?}"
        );
    }
}

/// UX-007: Tab moved Leoht's own focus and also put a focus ring on a menu title.
#[test]
fn tab_leaves_no_focus_ring_on_the_menus() {
    let (_fixture, mut harness) = samples_open();
    harness.get_by_label(Str::MenuFile.text()).click();
    harness.run_steps(2);
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    harness.key_press(Key::Tab);
    harness.run_steps(2);
    assert_eq!(harness.state().focused(), Scope::Grid);
    assert_eq!(harness.ctx.memory(eframe::egui::Memory::focused), None);
}

/// Trial step 9 asks for Show in Finder from a right-click on a photo; it was only on folders.
/// It is offered only where it works (macOS; CI runs these tests there too).
#[test]
fn a_right_click_on_a_photo_offers_show_in_finder_on_a_mac_only() {
    let (_fixture, mut harness) = samples_open();
    harness.get_by_label("IMG_0101.jpg").click_secondary();
    harness.run_steps(3);
    assert_eq!(
        harness
            .query_by_label(Str::RevealInFinderLabel.text())
            .is_some(),
        cfg!(target_os = "macos")
    );
}
