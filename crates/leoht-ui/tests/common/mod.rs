//! Shared set-up for the app's headless tests: a temporary trial folder with the sample photos,
//! and a harness that steps until the backend's answers have arrived.

#![allow(
    clippy::unwrap_used,
    dead_code,
    reason = "tests; each test file uses part of this"
)]

use std::time::{Duration, Instant};

use camino::Utf8PathBuf;
use eframe::egui;
use egui_kittest::Harness;
use leoht_ui::places::Places;
use leoht_ui::session::View;
use leoht_ui::{LeohtApp, StartOptions};
use leoht_ui_model::prefs::Preferences;

pub struct Fixture {
    _dir: tempfile::TempDir,
    pub places: Places,
}

pub fn fixture(with_samples: bool) -> Fixture {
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

pub fn harness(places: &Places) -> Harness<'static, LeohtApp> {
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
pub fn build(app: LeohtApp) -> Harness<'static, LeohtApp> {
    build_with(app, [900.0, 600.0], None)
}

fn fonts(ctx: &egui::Context) {
    ctx.add_font_provider(std::sync::Arc::new(
        egui_system_font_provider::SystemFontProvider::new(),
    ));
}

/// A harness of `size`; with `render` = (theme, pixels per point) it can also take pictures.
pub fn build_with(
    app: LeohtApp,
    size: [f32; 2],
    render: Option<(egui::Theme, f32)>,
) -> Harness<'static, LeohtApp> {
    let mut builder = Harness::builder()
        .with_size(size)
        .with_accessibility_check(false)
        .with_context_setup(fonts);
    if let Some((theme, ppp)) = render {
        builder = builder.wgpu().with_theme(theme).with_pixels_per_point(ppp);
    }
    builder.build_ui_state(|ui, app: &mut LeohtApp| app.draw(ui), app)
}

/// A harness that draws `scene` and can take a picture of it.
pub fn plain(size: [f32; 2], scene: impl FnMut(&mut egui::Ui) + 'static) -> Harness<'static> {
    Harness::builder()
        .with_size(size)
        .with_accessibility_check(false)
        .with_context_setup(fonts)
        .wgpu()
        .build_ui(scene)
}

/// Steps until `done` is true (the backend works on its own threads) or ten seconds pass.
pub fn step_until(harness: &mut Harness<'_, LeohtApp>, done: impl Fn(&LeohtApp) -> bool) {
    let start = Instant::now();
    while !done(harness.state()) {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        harness.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    harness.run_steps(2);
}

pub fn folder_view(app: &LeohtApp) -> Option<View> {
    app.session().map(leoht_ui::session::Session::view)
}
