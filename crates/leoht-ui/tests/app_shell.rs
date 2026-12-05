//! The app shell driven headlessly: the welcome screen, opening the sample photos with the real
//! backend, and moving through the folder list with the keyboard (Slice A, PR 7).

#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::{build, fixture, folder_view, harness, step_until};
use egui_kittest::kittest::Queryable;
use leoht_ui::session::View;
use leoht_ui::{LeohtApp, StartOptions};
use leoht_ui_model::Str;
use leoht_ui_model::prefs::Preferences;

#[test]
fn the_first_screen_has_one_main_button_and_the_samples_button() {
    let fixture = fixture(true);
    let mut harness = harness(&fixture.places);
    harness.run();
    let _ = harness.get_by_label(Str::WelcomeTitle.text());
    // The Mac folder dialog exists only on macOS (CI runs these tests there too); elsewhere a
    // folder is given on the command line and the button is left out rather than shown dead.
    assert_eq!(
        harness
            .query_by_label(Str::OpenFolderLabel.text())
            .is_some(),
        cfg!(target_os = "macos")
    );
    let _ = harness.get_by_label(Str::OpenSamplesLabel.text());
}

#[test]
fn without_sample_photos_there_is_no_samples_button() {
    let fixture = fixture(false);
    let mut harness = harness(&fixture.places);
    harness.run();
    assert!(
        harness
            .query_by_label(Str::OpenSamplesLabel.text())
            .is_none()
    );
}

#[test]
fn the_sample_button_opens_the_samples_and_lists_their_folders() {
    let fixture = fixture(true);
    let mut harness = harness(&fixture.places);
    harness.run();
    harness.get_by_label(Str::OpenSamplesLabel.text()).click();
    step_until(&mut harness, |app| {
        matches!(
            folder_view(app),
            Some(View::Folder { .. } | View::FolderEmpty)
        )
    });
    let _ = harness.get_by_label(Str::FolderListHeading.text());
    let _ = harness.get_by_label("samples");
    let prefs = harness.state().prefs();
    assert!(prefs.last_folder.as_deref().unwrap().ends_with("samples"));
}

#[test]
fn the_down_arrow_moves_to_the_next_folder() {
    let fixture = fixture(true);
    let mut harness = harness(&fixture.places);
    harness.run();
    harness.get_by_label(Str::OpenSamplesLabel.text()).click();
    step_until(&mut harness, |app| {
        app.session()
            .and_then(|s| s.tree())
            .is_some_and(|t| t.rows().len() > 1)
    });
    let first = harness
        .state()
        .session()
        .unwrap()
        .tree()
        .unwrap()
        .selected()
        .map(str::to_owned);
    harness.key_press(eframe::egui::Key::ArrowDown);
    harness.run_steps(2);
    let now = harness
        .state()
        .session()
        .unwrap()
        .tree()
        .unwrap()
        .selected()
        .map(str::to_owned);
    assert_ne!(first, now);
    assert_eq!(first.as_deref(), Some("2024-summer-trip"));
}

#[test]
fn a_missing_folder_says_what_happened_and_offers_a_way_on() {
    let fixture = fixture(false);
    let app = LeohtApp::new(
        StartOptions {
            places: Some(fixture.places.clone()),
            folder: Some("/no/such/folder/anywhere".into()),
            fresh: true,
        },
        Preferences::default(),
    );
    let mut harness = build(app);
    step_until(&mut harness, |app| {
        matches!(folder_view(app), Some(View::Error(_)))
    });
    let Some(View::Error(kind)) = folder_view(harness.state()) else {
        unreachable!()
    };
    let _ = harness.get_by_label(kind.info().title.text());
    let _ = harness.get_by_label(kind.info().action.info().label.text());
}
