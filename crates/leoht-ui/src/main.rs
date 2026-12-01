//! `leoht-ui`: opens the Leoht window. With `--smoke` it runs one frame without a window and exits;
//! with `--window-test` it opens the real window for about thirty frames and closes it
//! (`--hold-seconds N` keeps it open at least N seconds, for a screenshot).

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
        let hold = std::env::args()
            .skip_while(|a| a != "--hold-seconds")
            .nth(1)
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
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
    match leoht_ui::run_window() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Leoht could not open its window: {err}");
            ExitCode::FAILURE
        }
    }
}
