//! The trial build's extras (docs/process/trials/gt-brw.md): the first record of the chosen
//! folder for the read-only check, and Help > Copy trial details, which checks the folder
//! again, builds a short report and copies it. All disk work runs on threads of its own.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use leoht_ui_model::{Menu, Str};

use super::LeohtApp;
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
    /// The report being made.
    waiting: Option<Receiver<(String, bool)>>,
    /// The window is open.
    open: bool,
}

/// What the report says about the folder check.
fn check_line(result: Option<std::io::Result<Comparison>>) -> (String, Option<usize>) {
    match result {
        None => (Str::TrialCheckNotYet.text().to_owned(), None),
        Some(Err(_)) => (Str::TrialCheckFailed.text().to_owned(), None),
        Some(Ok(c)) if c.unchanged() => (Str::TrialCheckUnchanged.text().to_owned(), Some(c.files)),
        Some(Ok(c)) => {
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
    root: Option<String>,
    folder_name: String,
    scan: Option<Scan>,
    scale: f32,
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
    let check = match (&facts.data_dir, &facts.root) {
        (Some(data), Some(root)) => folder_check::read_kept(data, root).map(|kept| {
            folder_check::snapshot(Path::new(root)).map(|now| folder_check::compare(&kept, &now))
        }),
        _ => None,
    };
    let (check, files) = check_line(check);
    let photos = match facts.scan {
        Some(Scan::Done { photos, damaged }) => format!(
            "{} {}",
            Str::ScanDoneStatus.with_count(photos),
            Str::ScanDamagedStatus.with_count(damaged)
        ),
        Some(Scan::Running { found }) => Str::ScanRunningStatus.with_count(found as u64),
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
    pub(super) fn trial_folder_opened(&self, folder: &Path) {
        let Some(data) = self.places.as_ref().and_then(|p| p.data_dir.clone()) else {
            return;
        };
        let samples = self.places.as_ref().and_then(|p| p.samples_dir.clone());
        if !TRIAL || samples.as_deref() == Some(folder) {
            return;
        }
        let folder = folder.to_path_buf();
        let _ = std::thread::Builder::new()
            .name("leoht-check".to_owned())
            .spawn(move || {
                let _ = folder_check::keep_first(&data, &folder);
            });
    }

    pub(super) fn start_details(&mut self, ctx: &egui::Context) {
        let samples = self.places.as_ref().and_then(|p| p.samples_dir.clone());
        let root = self.session.as_ref().map(|s| s.root().to_owned());
        let own = root.filter(|r| samples.as_deref() != Some(Path::new(r)));
        let facts = Facts {
            data_dir: self.places.as_ref().and_then(|p| p.data_dir.clone()),
            folder_name: self
                .session
                .as_ref()
                .map(|s| s.root_name().to_owned())
                .unwrap_or_default(),
            root: own,
            scan: self.session.as_ref().map(crate::session::Session::scan),
            scale: ctx.pixels_per_point(),
        };
        let (done, waiting) = channel();
        let ctx = ctx.clone();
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
            ..Details::default()
        };
    }

    /// Draws the trial details window while it is open.
    pub(super) fn trial_window(&mut self, ctx: &egui::Context) {
        if let Some((text, copied)) = self
            .details
            .waiting
            .as_ref()
            .and_then(|w| w.try_recv().ok())
        {
            self.details.text = Some(text);
            self.details.copied = copied;
            self.details.waiting = None;
        }
        if !self.details.open {
            return;
        }
        let mut open = true;
        egui::Window::new(Str::TrialDetailsTitle.text())
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| match &self.details.text {
                None => {
                    ui.label(Str::TrialDetailsWorking.text());
                    ui.add(egui::Spinner::new());
                }
                Some(text) => {
                    let note = if self.details.copied {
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
mod tests {
    use super::*;

    #[test]
    fn a_report_without_a_folder_says_it_was_not_checked() {
        let text = report(&Facts {
            data_dir: None,
            root: None,
            folder_name: String::new(),
            scan: None,
            scale: 2.0,
        });
        assert!(text.contains(Str::TrialCheckNotYet.text()), "{text}");
        assert!(text.starts_with(Str::TrialLineHeading.text()));
    }

    #[test]
    fn a_report_on_an_untouched_folder_says_unchanged() {
        let photos = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        std::fs::write(photos.path().join("a.jpg"), b"a").unwrap();
        folder_check::keep_first(data.path(), photos.path()).unwrap();
        let text = report(&Facts {
            data_dir: Some(data.path().to_path_buf()),
            root: Some(photos.path().to_string_lossy().into_owned()),
            folder_name: "Trip".to_owned(),
            scan: Some(Scan::Done {
                photos: 1,
                damaged: 0,
            }),
            scale: 1.0,
        });
        assert!(text.contains(Str::TrialCheckUnchanged.text()), "{text}");
    }
}
