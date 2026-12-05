//! The app shell driven headlessly: the welcome screen, opening the sample photos with the real
//! backend, and moving through the folder list with the keyboard (Slice A, PR 7).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::time::{Duration, Instant};

use camino::Utf8PathBuf;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use leoht_ui::places::Places;
use leoht_ui::session::View;
use leoht_ui::{LeohtApp, StartOptions};
use leoht_ui_model::Str;
use leoht_ui_model::prefs::Preferences;

struct Fixture {
    _dir: tempfile::TempDir,
    places: Places,
}

fn fixture(with_samples: bool) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
    let samples = root.join("samples");
    if with_samples {
        std::fs::create_dir_all(&samples).unwrap();
        leoht_testkit::trial::write_trial_samples(&samples).unwrap();
    }
    let places = Places {
        data_dir: Some(root.join("data").into()),
        cache_dir: Some(root.join("data/cache").into()),
        samples_dir: with_samples.then(|| samples.into()),
    };
    Fixture { _dir: dir, places }
}

fn harness(places: &Places) -> Harness<'static, LeohtApp> {
    let app = LeohtApp::new(
        StartOptions {
            places: Some(places.clone()),
            fresh: true,
            ..StartOptions::default()
        },
        Preferences::default(),
    );
    build(app)
}

/// A harness with the system's fonts, as the real window has (eframe adds the same provider).
fn build(app: LeohtApp) -> Harness<'static, LeohtApp> {
    Harness::builder()
        .with_size([900.0, 600.0])
        .with_accessibility_check(false)
        .with_context_setup(|ctx| {
            ctx.add_font_provider(std::sync::Arc::new(
                egui_system_font_provider::SystemFontProvider::new(),
            ));
        })
        .build_ui_state(|ui, app: &mut LeohtApp| app.draw(ui), app)
}

/// Steps until `done` is true (the backend works on its own threads) or ten seconds pass.
fn step_until(harness: &mut Harness<'_, LeohtApp>, done: impl Fn(&LeohtApp) -> bool) {
    let start = Instant::now();
    while !done(harness.state()) {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        harness.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    harness.run_steps(2);
}

fn folder_view(app: &LeohtApp) -> Option<View> {
    app.session().map(leoht_ui::session::Session::view)
}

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
    assert_eq!(first.as_deref(), Some(""));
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
