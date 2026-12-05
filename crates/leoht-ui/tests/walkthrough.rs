//! The walkthrough capture for the usability review (docs/process/usability-review.md, input
//! 2 and 3): every step of task flows U1 to U5 on the sample photos, at 1x and 2x, light and
//! dark, with a log of the input between steps, and the error and empty-state catalogue.
//!
//! Runs only when `LEOHT_WALKTHROUGH_DIR` names a folder to write to
//! (`cargo xtask walkthrough`); it needs a graphics adapter (a software one is enough).

#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a capture tool run as a test"
)]

mod common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use common::{build_with, fixture, step_until};
use eframe::egui::{Key, Modifiers, Theme};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use leoht_ui::{LeohtApp, StartOptions};
use leoht_ui_model::empty_states::EmptyState;
use leoht_ui_model::prefs::Preferences;
use leoht_ui_model::{ErrorKind, Str};

const SIZE: [f32; 2] = [1000.0, 640.0];

struct Capture {
    dir: PathBuf,
    suffix: String,
    log: String,
    count: usize,
}

impl Capture {
    fn shot(&mut self, harness: &mut Harness<'_, LeohtApp>, flow: &str, step: &str, input: &str) {
        // The input above is handled in the next frame; only then can the app be waited for.
        harness.run_steps(2);
        step_until(harness, LeohtApp::is_settled);
        harness.run_steps(3);
        self.count += 1;
        let name = format!("{flow}-{:02}-{step}-{}.png", self.count, self.suffix);
        harness
            .render()
            .unwrap()
            .save(self.dir.join(&name))
            .unwrap();
        writeln!(self.log, "| {name} | {flow} | {input} |").unwrap();
    }
}

fn harness_for(
    places: &leoht_ui::places::Places,
    folder: Option<PathBuf>,
    theme: Theme,
    ppp: f32,
) -> Harness<'static, LeohtApp> {
    let app = LeohtApp::new(
        StartOptions {
            places: Some(places.clone()),
            folder,
            fresh: true,
        },
        Preferences::default(),
    );
    build_with(app, SIZE, Some((theme, ppp)))
}

#[allow(clippy::too_many_lines, reason = "a script: one line or two per step")]
fn flows(dir: &Path, theme: Theme, ppp: f32, log: &mut String) {
    let suffix = format!(
        "{}-{}x",
        if theme == Theme::Dark {
            "dark"
        } else {
            "light"
        },
        ppp
    );
    let mut cap = Capture {
        dir: dir.to_path_buf(),
        suffix,
        log: String::new(),
        count: 0,
    };
    let fixture = fixture(true);
    // U1: start the app and open a folder (the sample photos; the Mac folder dialog is the
    // system's own and cannot be captured here).
    let mut h = harness_for(&fixture.places, None, theme, ppp);
    cap.shot(&mut h, "U1", "first-screen", "start the app");
    h.get_by_label(Str::OpenSamplesLabel.text()).click();
    // Only this capture waits for the scan: later folders (to-check) appear when it ends. A
    // folder that cannot be opened never finishes a scan, so the wait is not in `shot`.
    h.run_steps(2);
    step_until(&mut h, |app| app.is_settled() && app.is_scanned());
    cap.shot(&mut h, "U1", "samples-open", "click Try the sample photos");
    h.get_by_label(Str::MenuFile.text()).click();
    cap.shot(&mut h, "U1", "file-menu", "click File");
    h.key_press(Key::Escape);
    // U2: find a photo by browsing folders and the grid.
    h.key_press(Key::ArrowDown);
    cap.shot(&mut h, "U2", "next-folder", "press Down in the folder list");
    h.key_press(Key::Tab);
    h.key_press(Key::ArrowRight);
    cap.shot(&mut h, "U2", "grid-selection", "press Tab, then Right");
    h.key_press(Key::Tab);
    h.get_by_label("2024-summer-trip").click();
    cap.shot(
        &mut h,
        "U2",
        "click-folder",
        "click the folder 2024-summer-trip",
    );
    // U3: change how big the thumbnails are.
    for _ in 0..3 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Plus);
    }
    cap.shot(&mut h, "U3", "larger", "press Command-plus three times");
    for _ in 0..6 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Minus);
    }
    cap.shot(&mut h, "U3", "smaller", "press Command-minus six times");
    // U4: understand a photo that cannot be shown.
    h.get_by_label("to-check").click();
    cap.shot(&mut h, "U4", "damaged-tiles", "click the folder to-check");
    // U5: recover from a problem.
    h.get_by_label("samples").click();
    cap.shot(
        &mut h,
        "U5",
        "folder-without-own-photos",
        "click the top folder",
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::Slash);
    cap.shot(&mut h, "U5", "shortcut-sheet", "press Command-slash");
    let mut missing = harness_for(
        &fixture.places,
        Some(fixture.dir.path().join("gone").join("Photos")),
        theme,
        ppp,
    );
    cap.shot(
        &mut missing,
        "U5",
        "folder-missing",
        "start with a folder that is not there",
    );
    let empty = tempfile::tempdir().unwrap();
    let mut nothing = harness_for(
        &fixture.places,
        Some(empty.path().to_path_buf()),
        theme,
        ppp,
    );
    cap.shot(
        &mut nothing,
        "U5",
        "no-photos-found",
        "start with a folder with no photos",
    );
    log.push_str(&cap.log);
}

fn catalogue(dir: &Path, log: &mut String) {
    let mut save = |name: &str, mut harness: Harness<'_>| {
        harness.run();
        harness.render().unwrap().save(dir.join(name)).unwrap();
        writeln!(log, "| {name} | catalogue | (drawn directly) |").unwrap();
    };
    for kind in ErrorKind::ALL.into_iter().filter(|k| !k.is_tile()) {
        let h = common::plain(SIZE, move |ui| leoht_ui::catalogue::error_screen(ui, kind));
        save(&format!("C-error-{kind:?}.png"), h);
    }
    for state in EmptyState::ALL {
        let h = common::plain(SIZE, move |ui| leoht_ui::catalogue::empty_screen(ui, state));
        save(&format!("C-empty-{state:?}.png"), h);
    }
    let h = common::plain(SIZE, leoht_ui::catalogue::placeholder_tiles);
    save("C-tiles.png", h);
}

#[test]
fn capture_the_walkthrough() {
    let Some(dir) = std::env::var_os("LEOHT_WALKTHROUGH_DIR").map(PathBuf::from) else {
        println!("LEOHT_WALKTHROUGH_DIR is not set; nothing captured");
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let mut log = String::from("| Picture | Flow | Input before it |\n|---|---|---|\n");
    for (theme, ppp) in [
        (Theme::Light, 1.0),
        (Theme::Dark, 1.0),
        (Theme::Light, 2.0),
        (Theme::Dark, 2.0),
    ] {
        flows(&dir, theme, ppp, &mut log);
    }
    catalogue(&dir, &mut log);
    std::fs::write(dir.join("walkthrough-log.md"), log).unwrap();
    println!("walkthrough written to {}", dir.display());
}
