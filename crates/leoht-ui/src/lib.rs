//! The first graphical front end for Leoht (egui, ADR-0010).
//!
//! Phase 2.2 (Slice A): the app shell. A welcome screen with one main button, a folder list
//! on the left (sortable, keyboard-driven), and the main area. Drawing and input only: view
//! logic lives in `leoht-ui-model` (which must never depend on egui) and in [`session`], and
//! all disk work is done by `leoht-backend` on its own threads.

mod app;
pub mod catalogue;
mod central;
pub mod demo;
pub mod folder_check;
mod grid_panel;
pub mod input;
mod link;
mod loader;
pub mod lru;
mod menu;
pub mod photos;
pub mod places;
pub mod session;
mod shortcuts;
mod smoke;
mod system;
mod tree_panel;
mod window_test;

pub use app::{LeohtApp, StartOptions, status_line};
pub use smoke::{SmokeReport, smoke};
pub use window_test::{WELCOME_LINE, WindowReport, run_window_test};

/// The text of the window title.
pub const WINDOW_TITLE: &str = "Leoht";

/// Reads the preferences file. Never fails: missing or damaged gives the defaults.
#[must_use]
pub fn read_prefs(places: &places::Places) -> leoht_ui_model::prefs::Preferences {
    let text = places
        .prefs_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default();
    leoht_ui_model::prefs::Preferences::from_json(&text)
}

/// Opens the window and runs until it is closed.
///
/// # Errors
/// Returns the toolkit's error when the window or the graphics surface cannot be created.
pub fn run_window(mut options: StartOptions) -> eframe::Result {
    let places = options
        .places
        .get_or_insert_with(|| places::Places::find(&places::Clues::from_process()))
        .clone();
    let prefs = read_prefs(&places);
    eframe::run_native(
        WINDOW_TITLE,
        native_options(),
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(eframe::egui::ThemePreference::System);
            Ok(Box::new(LeohtApp::new(options, prefs)))
        }),
    )
}

/// Window size, title and the default (wgpu) renderer, shared by the app and the window test.
pub(crate) fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size([960.0, 600.0])
            .with_min_inner_size([480.0, 320.0]),
        ..Default::default()
    }
}

/// Runs one frame without a window or a graphics device and returns how many shapes were drawn.
///
/// This is what `leoht-ui --smoke` and the tests use: it needs no display, so CI can run it.
#[must_use]
pub fn smoke_frame() -> usize {
    let ctx = eframe::egui::Context::default();
    let mut app = LeohtApp::new(
        StartOptions {
            fresh: true,
            ..StartOptions::default()
        },
        leoht_ui_model::prefs::Preferences::default(),
    );
    let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| app.draw(ui));
    // No renderer will upload the textures, so say so; otherwise egui panics on drop.
    output.textures_delta.clear();
    output.shapes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_draws_something_without_a_window() {
        assert!(smoke_frame() > 0);
    }
}
