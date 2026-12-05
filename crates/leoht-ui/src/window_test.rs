//! `leoht-ui --window-test`: opens the real window, draws a few frames, asks it to close and
//! reports which graphics adapter was used. It is how CI (and Keith) can tell that "a window opens
//! and closes" without anyone watching. It needs a display and a graphics device, unlike `--smoke`.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui;

/// The one line the window test draws (it does not start the app or the backend).
pub const WELCOME_LINE: &str = "Leoht is starting up. Nothing to show yet.";

/// How many frames to draw before closing.
const FRAMES_BEFORE_CLOSE: u32 = 30;

/// The frame at which the window's own picture of itself is requested.
const SCREENSHOT_FRAME: u32 = 10;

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
    started: Instant,
    hold: Duration,
    report: Arc<Mutex<WindowReport>>,
}

impl eframe::App for TestApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(crate::WINDOW_TITLE);
            ui.label(WELCOME_LINE);
            crate::demo::colour_chart(ui);
        });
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
        if self.frames == SCREENSHOT_FRAME
            && let Some(path) = std::env::var_os("LEOHT_UI_SCREENSHOT")
        {
            request_screenshot(ui.ctx(), path.into());
        }
        if self.frames >= FRAMES_BEFORE_CLOSE && self.started.elapsed() >= self.hold {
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

/// Opens the window, draws about thirty frames, keeps it open for at least `hold` (so a screenshot
/// can be taken), closes it and returns what was seen. The window shows the skeleton and the
/// colour chart.
///
/// # Errors
/// Returns the toolkit's error when the window or the graphics surface cannot be created.
pub fn run_window_test(hold: Duration) -> eframe::Result<WindowReport> {
    let report = Arc::new(Mutex::new(WindowReport::default()));
    let app_report = Arc::clone(&report);
    eframe::run_native(
        crate::WINDOW_TITLE,
        crate::native_options(),
        Box::new(move |_cc| {
            Ok(Box::new(TestApp {
                frames: 0,
                started: Instant::now(),
                hold,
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

/// Asks the toolkit for the window's picture; the callback writes it to `path` as PNG.
///
/// This is the framebuffer as the app drew it, before the operating system's compositor and
/// colour management; it shows whether text and swatches were drawn, not how a display shows them.
fn request_screenshot(ctx: &egui::Context, path: std::path::PathBuf) {
    let callback = egui::ScreenshotCallback::new(move |shot| {
        let [w, h] = shot.size;
        let rgba: Vec<u8> = shot
            .pixels
            .iter()
            .flat_map(egui::Color32::to_array)
            .collect();
        // This only runs on the window-test path, a diagnostic tool whose output goes to a CI log,
        // so a failure is reported on stderr rather than lost (the artifact step ignores gaps).
        #[allow(clippy::print_stderr)]
        {
            let saved = match (u32::try_from(w), u32::try_from(h)) {
                (Ok(w), Ok(h)) => image::RgbaImage::from_raw(w, h, rgba)
                    .ok_or_else(|| "pixel buffer does not match the size".to_owned())
                    .and_then(|img| img.save(&path).map_err(|e| e.to_string())),
                _ => Err("screenshot size out of range".to_owned()),
            };
            if let Err(err) = saved {
                eprintln!("screenshot to {} failed: {err}", path.display());
            }
        }
    });
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
}
