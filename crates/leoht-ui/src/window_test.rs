//! `leoht-ui --window-test`: opens the real window, draws a few frames, asks it to close and
//! reports which graphics adapter was used. It is how CI (and Keith) can tell that "a window opens
//! and closes" without anyone watching. It needs a display and a graphics device, unlike `--smoke`.

use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui;

/// How many frames to draw before closing.
const FRAMES_BEFORE_CLOSE: u32 = 30;

/// What the window test saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowReport {
    /// Frames drawn before the window closed.
    pub frames: u32,
    /// The graphics adapter, as "name, backend, device type, driver", when wgpu was in use.
    pub adapter: Option<String>,
}

impl WindowReport {
    /// Whether the window stayed open for the whole test (not closed early by the user or the system).
    #[must_use]
    pub fn completed(&self) -> bool {
        self.frames >= FRAMES_BEFORE_CLOSE
    }
}

struct TestApp {
    frames: u32,
    report: Arc<Mutex<WindowReport>>,
}

impl eframe::App for TestApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        crate::LeohtApp.draw(ui);
        self.frames += 1;
        if self.frames == 1 {
            let adapter = frame.wgpu_render_state().map(|state| {
                let info = state.adapter.get_info();
                format!(
                    "{}, {:?}, {:?}, {}",
                    info.name, info.backend, info.device_type, info.driver
                )
            });
            self.report
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .adapter = adapter;
        }
        if self.frames >= FRAMES_BEFORE_CLOSE {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Keep drawing without waiting for input, so the frames pass quickly.
        ui.ctx().request_repaint();
        self.report
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .frames = self.frames;
    }
}

/// Opens the window, draws about thirty frames, closes it and returns what was seen.
///
/// # Errors
/// Returns the toolkit's error when the window or the graphics surface cannot be created.
pub fn run_window_test() -> eframe::Result<WindowReport> {
    let report = Arc::new(Mutex::new(WindowReport::default()));
    let app_report = Arc::clone(&report);
    eframe::run_native(
        crate::WINDOW_TITLE,
        crate::native_options(),
        Box::new(move |_cc| {
            Ok(Box::new(TestApp {
                frames: 0,
                report: app_report,
            }))
        }),
    )?;
    let seen = report
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    Ok(seen)
}
