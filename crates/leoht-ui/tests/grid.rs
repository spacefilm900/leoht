//! The photo grid driven headlessly with the real backend and the sample photos (Slice A,
//! PR 8): tiles fill in, damaged photos say why, the keyboard moves through the grid, and the
//! textures stay within their budget.

#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::{fixture, harness, step_until};
use egui_kittest::kittest::Queryable;
use leoht_ui::LeohtApp;
use leoht_ui::lru::TEXTURE_BUDGET_BYTES;
use leoht_ui::photos::Tile;
use leoht_ui_model::{ErrorKind, Scope, Str};

/// Tiles of the selected folder: (ready, placeholders, loading).
fn tiles(app: &LeohtApp) -> (usize, usize, usize) {
    let Some(photos) = app.session().and_then(|s| s.photos()) else {
        return (0, 0, 0);
    };
    let mut counts = (0, 0, 0);
    for i in 0..photos.len() {
        match photos.tile(i) {
            Tile::Ready { .. } => counts.0 += 1,
            Tile::Placeholder(_) => counts.1 += 1,
            Tile::Loading => counts.2 += 1,
        }
    }
    counts
}

/// Opens the samples and goes to the first folder that has damaged photos in it.
fn samples_with_damage() -> (common::Fixture, egui_kittest::Harness<'static, LeohtApp>) {
    let fixture = fixture(true);
    let mut h = harness(&fixture.places);
    h.run();
    h.get_by_label(Str::OpenSamplesLabel.text()).click();
    step_until(&mut h, |app| {
        app.session().and_then(|s| s.photos()).is_some()
    });
    (fixture, h)
}

#[test]
fn every_tile_of_the_top_sample_folder_fills_in_and_none_stays_blank() {
    let (_fixture, mut h) = samples_with_damage();
    step_until(&mut h, |app| {
        let (ready, placeholders, loading) = tiles(app);
        loading == 0 && ready + placeholders > 0 && app.textures_held().0 >= ready
    });
    let (ready, _, _) = tiles(h.state());
    assert!(ready > 0, "no thumbnail was drawn");
}

#[test]
fn a_damaged_sample_says_why_on_its_tile() {
    let fixture = fixture(true);
    let mut h = harness(&fixture.places);
    h.run();
    h.get_by_label(Str::OpenSamplesLabel.text()).click();
    // Walk the folder list until a folder shows a placeholder tile.
    let mut found = None;
    for _ in 0..12 {
        step_until(&mut h, |app| {
            let (_, _, loading) = tiles(app);
            app.session().and_then(|s| s.photos()).is_some() && loading == 0
        });
        let photos = h.state().session().unwrap().photos().unwrap();
        found = (0..photos.len()).find_map(|i| match photos.tile(i) {
            Tile::Placeholder(kind) => Some(kind),
            _ => None,
        });
        if found.is_some() {
            break;
        }
        h.key_press(eframe::egui::Key::ArrowDown);
        h.run_steps(2);
    }
    let kind = found.expect("a sample folder with a damaged photo");
    assert!(matches!(
        kind,
        ErrorKind::DamagedEmpty | ErrorKind::DamagedStart | ErrorKind::DamagedPicture
    ));
    // What the tile itself tells the user: the reason and what to do, not just a stored kind.
    let info = kind.info();
    let _ = h.get_by_label_contains(info.title.text());
    let _ = h.get_by_label_contains(info.explanation.text());
}

#[test]
fn tab_moves_into_the_grid_and_the_arrows_move_the_selection() {
    let (_fixture, mut h) = samples_with_damage();
    step_until(&mut h, |app| {
        app.session()
            .and_then(|s| s.photos())
            .is_some_and(|p| p.len() > 1 && p.entry(1).is_some())
    });
    assert_eq!(h.state().focused(), Scope::Folders);
    h.key_press(eframe::egui::Key::Tab);
    h.run_steps(2);
    assert_eq!(h.state().focused(), Scope::Grid);
    assert_eq!(h.state().grid_selected(), Some(0));
    h.key_press(eframe::egui::Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(h.state().grid_selected(), Some(1));
    h.key_press(eframe::egui::Key::Tab);
    h.run_steps(2);
    assert_eq!(h.state().focused(), Scope::Folders);
}

#[test]
fn the_photo_size_keys_change_the_size_within_its_limits() {
    let (_fixture, mut h) = samples_with_damage();
    let before = h.state().prefs().tile_size;
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::Plus);
    h.run_steps(2);
    assert!(h.state().prefs().tile_size > before);
    for _ in 0..40 {
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::Minus);
        h.step();
    }
    assert_eq!(
        h.state().prefs().tile_size,
        leoht_ui_model::prefs::TILE_SIZE_MIN
    );
}

#[test]
fn textures_never_pass_the_budget() {
    let (_fixture, mut h) = samples_with_damage();
    step_until(&mut h, |app| tiles(app).2 == 0);
    assert!(h.state().textures_held().1 <= TEXTURE_BUDGET_BYTES);
}

#[test]
fn opening_another_library_drops_the_pictures_of_the_last_one() {
    let (fixture, mut h) = samples_with_damage();
    step_until(&mut h, |app| app.textures_held().0 > 0);
    // Another library with the same relative paths: none of the old pictures may be reused.
    let copy = fixture.dir.path().join("copy");
    std::fs::create_dir_all(&copy).unwrap();
    leoht_testkit::trial::write_trial_samples(
        &camino::Utf8PathBuf::from_path_buf(copy.clone()).unwrap(),
    )
    .unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().open(&ctx, &copy);
    assert_eq!(h.state().textures_held(), (0, 0));
}
