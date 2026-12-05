//! `leoht-ui --smoke`: the app without a window. It opens the sample photos (when this build
//! has them), runs frames until every tile on screen shows its picture or its reason, and
//! reports what it saw. Used by the trial rehearsal (ADR-0010 section 10) and CI; it needs no
//! display and no graphics device.

use std::time::{Duration, Instant};

use eframe::egui;
use leoht_ui_model::prefs::Preferences;

use crate::photos::Tile;
use crate::places::Places;
use crate::session::Scan;
use crate::{LeohtApp, StartOptions};

/// Longest the smoke run waits for the screen to settle.
const PATIENCE: Duration = Duration::from_secs(30);

/// What the smoke run saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmokeReport {
    /// Frames drawn.
    pub frames: usize,
    /// True if the screen settled in time.
    pub settled: bool,
    /// True if sample photos were opened.
    pub opened_samples: bool,
    /// Folders in the folder list.
    pub folders: usize,
    /// Photos in the library.
    pub photos: u64,
    /// Tiles of the selected folder showing a thumbnail.
    pub tiles_ready: usize,
    /// Tiles of the selected folder showing a reason.
    pub tiles_placeholder: usize,
}

impl SmokeReport {
    /// True if the run did what a trial needs: the samples opened and pictures were drawn.
    #[must_use]
    pub const fn ok(&self) -> bool {
        self.settled && (!self.opened_samples || self.tiles_ready > 0)
    }
}

fn frame(ctx: &egui::Context, app: &mut LeohtApp) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(960.0, 600.0),
        )),
        ..egui::RawInput::default()
    };
    let mut output = ctx.run_ui(input, |ui| app.draw(ui));
    // No renderer will upload the textures, so say so; otherwise egui panics on drop.
    output.textures_delta.clear();
}

/// Runs the app headless with `places` and reports.
#[must_use]
pub fn smoke(places: Places) -> SmokeReport {
    let samples = places.samples_dir.clone();
    let ctx = egui::Context::default();
    let mut app = LeohtApp::new(
        StartOptions {
            places: Some(places),
            folder: samples.clone(),
            fresh: true,
        },
        Preferences::default(),
    );
    let mut report = SmokeReport {
        opened_samples: samples.is_some(),
        ..SmokeReport::default()
    };
    let start = Instant::now();
    loop {
        frame(&ctx, &mut app);
        report.frames += 1;
        // Two frames at least: the first only starts the work.
        // The grid can settle before the scan ends (the first update is shown at once), so
        // wait for both.
        let scanned = app
            .session()
            .is_none_or(|s| matches!(s.scan(), Scan::Done { .. }));
        if report.frames > 2 && app.is_settled() && scanned {
            report.settled = true;
            break;
        }
        if start.elapsed() > PATIENCE {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if let Some(session) = app.session() {
        report.folders = session.tree().map_or(0, |t| t.tree().len());
        if let Scan::Done { photos, .. } = session.scan() {
            report.photos = photos;
        }
        if let Some(photos) = session.photos() {
            for index in 0..photos.len() {
                match photos.tile(index) {
                    Tile::Ready { .. } => report.tiles_ready += 1,
                    Tile::Placeholder(_) => report.tiles_placeholder += 1,
                    Tile::Loading => {}
                }
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn the_smoke_run_opens_the_samples_and_draws_pictures() {
        let dir = tempfile::tempdir().unwrap();
        let samples = camino::Utf8PathBuf::from_path_buf(dir.path().join("samples")).unwrap();
        std::fs::create_dir_all(&samples).unwrap();
        leoht_testkit::trial::write_trial_samples(&samples).unwrap();
        let report = smoke(Places {
            data_dir: Some(dir.path().join("data")),
            cache_dir: Some(dir.path().join("data/cache")),
            samples_dir: Some(samples.into()),
        });
        assert!(report.ok(), "{report:?}");
        assert_eq!(report.photos, 18);
        assert!(report.tiles_ready > 0);
    }

    #[test]
    fn without_samples_the_smoke_run_shows_the_first_screen() {
        let report = smoke(Places {
            data_dir: None,
            cache_dir: None,
            samples_dir: None,
        });
        assert!(report.ok(), "{report:?}");
        assert_eq!(report.folders, 0);
    }
}
