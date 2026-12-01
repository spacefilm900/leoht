//! Spike 2.0-2 (headless snapshots): is a rendered picture byte-identical between runs and runners?
//!
//! Needs a graphics adapter (a GPU or a software one), so it is `#[ignore]`d in normal CI and run
//! by the advisory `ui-spike` workflow: `cargo test -p leoht-ui --test spike_snapshots -- --ignored
//! --nocapture`. It prints one `SNAPSHOT <name> <hash>` line per picture; compare the lines across
//! jobs, reruns and operating systems. Pictures are also written to `target/spike-snapshots/`.

// This file is test code and its output is the point.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use egui_kittest::Harness;
use leoht_ui::demo::{colour_chart, demo_grid};

const SIZE: [f32; 2] = [480.0, 360.0];

fn scene(ui: &mut eframe::egui::Ui) {
    colour_chart(ui);
    ui.separator();
    demo_grid(ui, 200, 4, true);
}

fn render(ppp: f32, dark: bool) -> image::RgbaImage {
    let theme = if dark {
        eframe::egui::Theme::Dark
    } else {
        eframe::egui::Theme::Light
    };
    let mut harness = Harness::builder()
        .wgpu()
        .with_size(SIZE)
        .with_pixels_per_point(ppp)
        .with_theme(theme)
        .with_accessibility_check(false)
        .build_ui(scene);
    harness.run();
    harness
        .render()
        .expect("rendering needs a graphics adapter")
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/spike-snapshots");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
#[ignore = "needs a graphics adapter; run by the advisory ui-spike workflow"]
fn pictures_are_identical_between_runs_in_one_process() {
    let mut all_same = true;
    for (name, ppp, dark) in [
        ("1x-light", 1.0, false),
        ("1x-dark", 1.0, true),
        ("2x-light", 2.0, false),
        ("2x-dark", 2.0, true),
    ] {
        let first = render(ppp, dark);
        let hashes: Vec<String> = (0..3)
            .map(|_| {
                blake3::hash(render(ppp, dark).as_raw())
                    .to_hex()
                    .to_string()
            })
            .collect();
        let first_hash = blake3::hash(first.as_raw()).to_hex().to_string();
        let same = hashes.iter().all(|h| *h == first_hash);
        all_same &= same;
        println!(
            "SNAPSHOT {name} {}x{} {first_hash} repeat-identical={same}",
            first.width(),
            first.height()
        );
        first.save(out_dir().join(format!("{name}.png"))).unwrap();
    }
    assert!(all_same, "a picture changed between runs in one process");
}
