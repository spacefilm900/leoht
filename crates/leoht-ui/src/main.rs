//! `leoht-ui`: opens the Leoht window. With `--smoke` it runs one frame without a window and exits;
//! with `--window-test` it opens the real window for about thirty frames and closes it
//! (`--hold-seconds N` keeps it open at least N seconds, for a screenshot). A folder given on
//! the command line is opened straight away.

// A binary may print; the workspace print lints target library code.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args().any(|a| a == "--smoke") {
        let shapes = leoht_ui::smoke_frame();
        println!("smoke ok: one frame drawn, {shapes} shapes");
        return ExitCode::SUCCESS;
    }
    if std::env::args().any(|a| a == "--window-test") {
        // Absent means no extra hold; present but unparsable is an error, not a silent zero
        // (a CI step that expects a long hold would otherwise screenshot a closed window).
        let args: Vec<String> = std::env::args().collect();
        let hold = match args.iter().position(|a| a == "--hold-seconds") {
            None => 0,
            Some(at) => {
                let Some(Ok(seconds)) = args.get(at + 1).map(|v| v.parse::<u64>()) else {
                    eprintln!("--hold-seconds needs a whole number of seconds after it");
                    return ExitCode::FAILURE;
                };
                seconds
            }
        };
        return match leoht_ui::run_window_test(std::time::Duration::from_secs(hold)) {
            Ok(report) if !report.completed() => {
                eprintln!("window test failed: closed after {} frames", report.frames);
                ExitCode::FAILURE
            }
            Ok(report) => {
                let adapter = report.adapter.as_deref().unwrap_or("none (not wgpu)");
                println!(
                    "window test ok: {} frames, adapter: {adapter}",
                    report.frames
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("window test failed: {err}");
                ExitCode::FAILURE
            }
        };
    }
    // `leoht-ui <folder>` opens that folder (the way to open one where there is no dialog).
    let folder = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .map(std::path::PathBuf::from);
    let options = leoht_ui::StartOptions {
        folder,
        ..leoht_ui::StartOptions::default()
    };
    match leoht_ui::run_window(options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Leoht could not open its window: {err}");
            ExitCode::FAILURE
        }
    }
}
