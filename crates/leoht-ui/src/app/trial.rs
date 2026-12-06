//! The trial build's extras (docs/process/trials/gt-brw.md): the first record of the chosen
//! folder for the read-only check, and Help > Copy trial details, which checks the folder
//! again, builds a short report and copies it. All disk work runs on threads of its own.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use camino::{Utf8Path, Utf8PathBuf};
use eframe::egui;
use leoht_ui_model::strings::{scan_done_status, scan_running_status};
use leoht_ui_model::{Menu, Str, display_folder_name};

use super::LeohtApp;
pub(super) use super::baseline::{Baseline, FailUnlessFinished};
use crate::folder_check::{self, Comparison};
use crate::session::Scan;

/// True in the trial build.
pub const TRIAL: bool = cfg!(feature = "trial");

/// The trial details window.
#[derive(Debug, Default)]
pub(super) struct Details {
    /// The report, once ready.
    text: Option<String>,
    /// True if it reached the clipboard.
    copied: bool,
    /// True if the report could not be made.
    failed: bool,
    /// The report being made.
    waiting: Option<Receiver<(String, bool)>>,
    /// The window is open.
    open: bool,
    /// The first record of the folder opened last, and that folder.
    baseline: Option<(Utf8PathBuf, Arc<Baseline>)>,
}

impl Details {
    /// Takes the report if it is ready; a report that can no longer come is a failure.
    fn poll(&mut self) {
        let Some(waiting) = &self.waiting else {
            return;
        };
        match waiting.try_recv() {
            Ok((text, copied)) => {
                self.text = Some(text);
                self.copied = copied;
            }
            Err(TryRecvError::Disconnected) => self.failed = true,
            Err(TryRecvError::Empty) => return,
        }
        self.waiting = None;
    }
}

/// How the folder check came out: `Ok(None)` if no folder of the user's own was opened, or
/// the line saying why it could not be made.
type Check = Result<Option<Comparison>, Str>;

/// What the report says about the folder check.
fn check_line(result: Check) -> (String, Option<usize>) {
    match result {
        Ok(None) => (Str::TrialCheckNotYet.text().to_owned(), None),
        Err(why) => (why.text().to_owned(), None),
        Ok(Some(c)) if c.unchanged() => (Str::TrialCheckUnchanged.text().to_owned(), Some(c.files)),
        Ok(Some(c)) => {
            let mut line = Str::TrialCheckChanged.with_count(c.changed.len() as u64);
            for path in c.changed.iter().take(10) {
                line.push('\n');
                line.push_str("  ");
                line.push_str(path);
            }
            (line, Some(c.files))
        }
    }
}

/// The facts the report needs from the window, gathered on the drawing thread.
struct Facts {
    data_dir: Option<PathBuf>,
    root: Option<Utf8PathBuf>,
    baseline: Option<Arc<Baseline>>,
    folder_name: String,
    scan: Option<Scan>,
    scale: f32,
}

/// Compares the folder with its first record, once that record is made.
fn check(facts: &Facts) -> Check {
    let failed = |_| Str::TrialCheckFailed;
    let Some(root) = &facts.root else {
        return Ok(None);
    };
    // A folder of the user's own is open, so a missing record is a failure, not "not yet".
    let data = facts
        .data_dir
        .as_deref()
        .and_then(Utf8Path::from_path)
        .ok_or(Str::TrialCheckFailed)?;
    if folder_check::overlaps(root, data) {
        return Err(Str::TrialCheckOverlaps);
    }
    if facts.baseline.as_ref().is_some_and(|b| !b.wait()) {
        return Err(Str::TrialCheckFailed);
    }
    let kept = folder_check::read_kept(data, root)
        .map_err(failed)?
        .ok_or(Str::TrialCheckFailed)?;
    let now = folder_check::snapshot(root).map_err(failed)?;
    Ok(Some(folder_check::compare(&kept, &now)))
}

/// One line of the report: its label and its value.
fn line(label: Str, value: &str) -> String {
    [label.text(), value].join(": ")
}

fn report(facts: &Facts) -> String {
    let build = option_env!("LEOHT_BUILD_ID").unwrap_or(env!("CARGO_PKG_VERSION"));
    let mac = std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    let (check, files) = check_line(check(facts));
    let photos = match facts.scan {
        Some(Scan::Done { photos, damaged: 0 }) => scan_done_status(photos),
        Some(Scan::Done { photos, .. }) => [
            scan_done_status(photos).as_str(),
            Str::ScanDamagedStatus.text(),
        ]
        .join(" "),
        Some(Scan::Running { found }) => scan_running_status(found as u64),
        None => String::new(),
    };
    let mut lines = vec![
        Str::TrialLineHeading.text().to_owned(),
        line(Str::TrialLineBuild, build),
        line(Str::TrialLineMac, &mac),
        line(Str::TrialLineFolder, &facts.folder_name),
        line(Str::TrialLinePhotos, &photos),
    ];
    if let Some(files) = files {
        lines.push(line(Str::TrialLineFiles, &files.to_string()));
    }
    lines.push(line(Str::TrialLineCheck, &check));
    lines.push(line(Str::TrialLineScale, &facts.scale.to_string()));
    lines.join("\n")
}

/// Puts `text` on the Mac's clipboard with `pbcopy` (eframe's own clipboard is turned off).
fn copy(text: &str) -> bool {
    use std::io::Write as _;
    let Ok(mut child) = std::process::Command::new("pbcopy")
        .stdin(std::process::Stdio::piped())
        .spawn()
    else {
        return false;
    };
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut input| input.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && wrote
}

/// Draws the trial's items in `menu`; true if Copy trial details was chosen.
pub(super) fn menu_items(menu: Menu, ui: &mut egui::Ui) -> bool {
    if !TRIAL || menu != Menu::Help {
        return false;
    }
    ui.separator();
    let chosen = ui
        .button(Str::TrialDetailsLabel.text())
        .on_hover_text(Str::TrialDetailsHelp.text())
        .clicked();
    if chosen {
        ui.close();
    }
    chosen
}

impl LeohtApp {
    /// In the trial: records the folder's files the first time it is opened (not the bundled
    /// samples, which CI checks byte for byte).
    pub(super) fn trial_folder_opened(&mut self, folder: &Utf8Path) {
        let Some(data) = self.places.as_ref().and_then(|p| p.data_dir.clone()) else {
            return;
        };
        let samples = self.places.as_ref().and_then(|p| p.samples_dir.clone());
        if !TRIAL || samples.as_deref() == Some(folder.as_std_path()) {
            return;
        }
        let baseline = Arc::new(Baseline::default());
        self.details.baseline = Some((folder.to_owned(), Arc::clone(&baseline)));
        let Ok(data) = Utf8PathBuf::from_path_buf(data) else {
            baseline.finish(false);
            return;
        };
        let folder = folder.to_owned();
        let guard = FailUnlessFinished(Arc::clone(&baseline));
        let spawned = std::thread::Builder::new()
            .name("leoht-check".to_owned())
            .spawn(move || {
                guard
                    .0
                    .finish(folder_check::keep_first(&data, &folder).is_ok());
            });
        if spawned.is_err() {
            baseline.finish(false);
        }
    }

    pub(super) fn start_details(&mut self, ctx: &egui::Context) {
        let samples = self.places.as_ref().and_then(|p| p.samples_dir.clone());
        let root = self.session.as_ref().map(|s| Utf8PathBuf::from(s.root()));
        let own = root.filter(|r| samples.as_deref() != Some(r.as_std_path()));
        let baseline = self.details.baseline.take();
        let facts = Facts {
            data_dir: self.places.as_ref().and_then(|p| p.data_dir.clone()),
            baseline: baseline
                .as_ref()
                .filter(|(folder, _)| Some(folder) == own.as_ref())
                .map(|(_, b)| Arc::clone(b)),
            folder_name: self
                .session
                .as_ref()
                .map(|s| display_folder_name(s.root_name()))
                .unwrap_or_default(),
            root: own,
            scan: self.session.as_ref().map(crate::session::Session::scan),
            scale: ctx.pixels_per_point(),
        };
        let (done, waiting) = channel();
        let ctx = ctx.clone();
        // If the thread cannot start, `done` is dropped with it and the window says so.
        let _ = std::thread::Builder::new()
            .name("leoht-details".to_owned())
            .spawn(move || {
                let text = report(&facts);
                let copied = copy(&text);
                let _ = done.send((text, copied));
                ctx.request_repaint();
            });
        self.details = Details {
            waiting: Some(waiting),
            open: true,
            baseline,
            ..Details::default()
        };
    }

    /// Draws the trial details window while it is open.
    pub(super) fn trial_window(&mut self, ctx: &egui::Context) {
        self.details.poll();
        if !self.details.open {
            return;
        }
        let mut open = true;
        let details = &self.details;
        egui::Window::new(Str::TrialDetailsTitle.text())
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| match &details.text {
                None if details.failed => {
                    ui.label(Str::TrialDetailsFailed.text());
                }
                None => {
                    ui.label(Str::TrialDetailsWorking.text());
                    ui.add(egui::Spinner::new());
                }
                Some(text) => {
                    let note = if details.copied {
                        Str::TrialDetailsCopied
                    } else {
                        Str::TrialDetailsNotCopied
                    };
                    ui.label(note.text());
                    let mut shown = text.clone();
                    ui.add(egui::TextEdit::multiline(&mut shown).desired_width(420.0));
                }
            });
        self.details.open = open;
    }
}

#[cfg(test)]
#[path = "trial_tests.rs"]
mod tests;
