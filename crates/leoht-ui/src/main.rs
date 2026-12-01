//! `leoht-ui`: opens the Leoht window. With `--smoke` it runs one frame without a window and exits;
//! with `--window-test` it opens the real window for about thirty frames and closes it.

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
        return match leoht_ui::run_window_test() {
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
    match leoht_ui::run_window() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Leoht could not open its window: {err}");
            ExitCode::FAILURE
        }
    }
}
