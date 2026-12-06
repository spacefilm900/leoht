//! `leoht-tauri`: the React + Tauri proof front end (LM-9). All the work is in the library.
//!
//! `leoht-tauri [folder]` opens the folder straight away. Environment: `LEOHT_OPEN`,
//! `LEOHT_SELECT`, `LEOHT_CACHE_DIR`, and for CI `LEOHT_BENCH_OUT` (see `start.rs`).

// No console window on Windows release builds (Tauri's usual setting).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// A binary may print; the workspace print lints target library code.
#![allow(clippy::print_stderr)]

use std::process::ExitCode;

fn main() -> ExitCode {
    match leoht_tauri::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Leoht could not open its window: {err}");
            ExitCode::FAILURE
        }
    }
}
