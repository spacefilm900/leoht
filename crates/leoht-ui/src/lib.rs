//! The first graphical front end for Leoht (egui, ADR-0010).
//!
//! Phase 2.0 skeleton: a window with a title and one line of text. It exists to prove that the
//! toolkit builds, passes the dependency checks and opens a window. Browsing, thumbnails and the
//! viewer arrive in later sub-phases; none of the view logic lives here (it goes in
//! `leoht-ui-model`, which must never depend on egui).

pub mod demo;
pub mod session;
mod window_test;

pub use window_test::{WindowReport, run_window_test};

/// The text of the window title.
pub const WINDOW_TITLE: &str = "Leoht";

/// The one line the skeleton shows.
pub const WELCOME_LINE: &str = "Leoht is starting up. Nothing to show yet.";

/// The application state (none yet).
#[derive(Debug, Default)]
pub struct LeohtApp;

impl LeohtApp {
    /// Draws one frame of the skeleton into `ui`, the root of the window.
    pub fn draw(&self, ui: &mut eframe::egui::Ui) {
        eframe::egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(WINDOW_TITLE);
            ui.label(WELCOME_LINE);
        });
    }
}

impl eframe::App for LeohtApp {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

/// Opens the window and runs until it is closed.
///
/// # Errors
/// Returns the toolkit's error when the window or the graphics surface cannot be created.
pub fn run_window() -> eframe::Result {
    eframe::run_native(
        WINDOW_TITLE,
        native_options(),
        Box::new(|_cc| Ok(Box::new(LeohtApp))),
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
    let app = LeohtApp;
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
