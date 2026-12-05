//! The few things done through the Mac itself: the folder dialog, Show in Finder, and saving
//! preferences. Each runs off the drawing thread or is a dialog the user is waiting on.

use std::path::{Path, PathBuf};

use leoht_ui_model::Str;

/// Asks the user for a folder with the Mac's own folder dialog. Blocks while the dialog is
/// open, which is what a modal dialog does; `None` if they cancel or there is no dialog on
/// this system (then a folder can be given on the command line instead).
#[must_use]
pub fn choose_folder(start: Option<&Path>) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let mut dialog = rfd::FileDialog::new().set_title(Str::ChooseFolderDialogTitle.text());
        if let Some(start) = start {
            dialog = dialog.set_directory(start);
        }
        dialog.pick_folder()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (start, Str::ChooseFolderDialogTitle);
        None
    }
}

/// True where [`choose_folder`] can show a dialog.
#[must_use]
pub const fn has_folder_dialog() -> bool {
    cfg!(target_os = "macos")
}

/// True where [`show_in_finder`] works.
#[must_use]
pub const fn has_finder() -> bool {
    cfg!(target_os = "macos")
}

/// Shows `path` selected in a Finder window (`open -R`). Does not wait for Finder.
pub fn show_in_finder(path: &Path) {
    if has_finder() {
        // Nothing useful to tell the user if Finder does not come up; it is their own app.
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn();
    }
}

/// Writes `text` to `file` in the background, through a temporary file and a rename so a
/// crash never leaves half a file. Failures are ignored: preferences are a convenience, and
/// reading a missing or damaged file gives the defaults (`Preferences::from_json`).
pub fn save_in_background(file: PathBuf, text: String) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("leoht-prefs".to_owned())
        .spawn(move || {
            let _ = write_atomically(&file, &text);
        })
        .ok()
}

/// Writes `text` to `file` through a temporary file beside it and a rename.
///
/// # Errors
/// Any error from creating the folder, writing or renaming.
pub fn write_atomically(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = file.with_extension("json.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, file)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]
    use super::*;

    #[test]
    fn an_atomic_write_leaves_only_the_finished_file() {
        let dir = std::env::temp_dir().join(format!("leoht-ui-prefs-{}", std::process::id()));
        let file = dir.join("deeper").join("preferences.json");
        write_atomically(&file, "{}").unwrap();
        write_atomically(&file, "{\"a\":1}").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"a\":1}");
        let names: Vec<_> = std::fs::read_dir(file.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("preferences.json")]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
