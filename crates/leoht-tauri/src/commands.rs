//! What the web view may ask the Rust side (Tauri commands). Each one is a thin call into the
//! [`Bridge`](crate::bridge::Bridge); none reads a file or the catalog itself.

// Tauri builds each command's arguments from the web view's JSON, so they arrive owned
// (`String`, `State`, `AppHandle`) even where a reference would do.
#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri command arguments are owned by design"
)]

use leoht_ui_model::Action;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::app::AppState;
use crate::dto::UiEvent;
use crate::layout::{Layout, layout};
use crate::start::StartInfo;

/// The web view is listening: open the folder asked for at start, if any (once), tell a web
/// view that reloaded what is already open, and say how to start.
#[tauri::command]
pub fn ready(state: State<'_, AppState>) -> StartInfo {
    let start = &state.start;
    let first = !state
        .started
        .swap(true, std::sync::atomic::Ordering::SeqCst);
    if first && let Some(root) = &start.open {
        state
            .bridge
            .open(root, start.cache_dir.clone(), start.select.clone());
    } else if !first {
        state.bridge.replay();
    }
    start.info()
}

/// Shows the Mac's folder dialog and opens the folder chosen.
#[tauri::command]
pub fn choose_folder(app: AppHandle) {
    pick_and_open(&app);
}

/// Opens the folder dialog (from the button, the menu or Command-O).
pub fn pick_and_open(app: &AppHandle) {
    let handle = app.clone();
    app.dialog().file().pick_folder(move |folder| {
        let Some(folder) = folder.and_then(|f| f.into_path().ok()) else {
            return; // cancelled
        };
        let state = handle.state::<AppState>();
        match folder.to_str() {
            Some(root) => state.bridge.open(root, state.start.cache_dir.clone(), None),
            // The backend takes UTF-8 paths only; say so rather than open the wrong thing.
            None => state.sink.emit(UiEvent::Failure(
                leoht_ui_model::ErrorKind::FolderNotReadable.into(),
            )),
        }
    });
}

/// The user selected a folder (list or tile).
#[tauri::command]
pub fn select_folder(state: State<'_, AppState>, path: String) {
    state.bridge.select(&path);
}

/// The user opened or closed a folder in the list.
#[tauri::command]
pub fn toggle_folder(state: State<'_, AppState>, path: String) {
    state.bridge.toggle(&path);
}

/// A key pressed in the folder list: `up`, `down`, `left` or `right`.
#[tauri::command]
pub fn folder_key(state: State<'_, AppState>, key: String) {
    let action = match key.as_str() {
        "up" => Action::PreviousFolder,
        "down" => Action::NextFolder,
        "left" => Action::CollapseFolder,
        "right" => Action::ExpandFolder,
        _ => return,
    };
    state.bridge.key(action);
}

/// The web view wants photos `start..start + len` of the selected folder.
#[tauri::command]
pub fn request_rows(state: State<'_, AppState>, generation: u64, start: usize, len: usize) {
    state.bridge.rows(generation, start, len);
}

/// The grid's layout, from the model's arithmetic.
#[tauri::command]
#[must_use]
pub fn grid_layout(width: f32, tile: f32, count: usize, scale: f32) -> Layout {
    layout(width, tile, count, scale)
}

/// Benchmark mode: write the report and quit.
#[tauri::command]
pub fn bench_report(app: AppHandle, state: State<'_, AppState>, report: serde_json::Value) {
    let Some(out) = &state.start.bench_out else {
        return;
    };
    let full = crate::bench::complete(report, &state.bridge.thumbs().latencies_us());
    let written = serde_json::to_vec_pretty(&full)
        .ok()
        .and_then(|bytes| std::fs::write(out, bytes).ok());
    app.exit(i32::from(written.is_none()));
}

/// Colour check: write the web view's pixel readings (the window stays open for a screenshot).
#[tauri::command]
pub fn colour_report(state: State<'_, AppState>, report: serde_json::Value) {
    if let Some(out) = &state.start.colour_out
        && let Ok(bytes) = serde_json::to_vec_pretty(&report)
    {
        // Nothing to tell the user if a CI file cannot be written; the CI step notices.
        let _ = std::fs::write(out, bytes);
    }
}
