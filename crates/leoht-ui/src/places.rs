//! Where Leoht keeps its things: preferences, working files and (in the trial) the sample
//! photos. Worked out once at start-up from the environment and the program's own path, as
//! plain data, so it is tested without touching the disk.
//!
//! In the trial build everything sits beside `Leoht.app` in the unzipped folder (ADR-0010:
//! `data/` for preferences, `data/cache` for working files, `samples/` for the sample photos),
//! so deleting that one folder removes every trace. A normal build uses the Mac's usual places.

use std::path::{Path, PathBuf};

/// The Mac's usual place for an app's own files, under the home folder.
const MAC_APP_DATA: &str = "Library/Application Support"; // not screen text

/// The folders Leoht uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// Where preferences are saved.
    pub data_dir: Option<PathBuf>,
    /// Where working files (catalogue, thumbnails) go; `None` lets the backend choose.
    pub cache_dir: Option<PathBuf>,
    /// The sample photos, when this build has them.
    pub samples_dir: Option<PathBuf>,
}

/// What [`Places::find`] looks at, gathered by the caller.
#[derive(Debug, Clone, Default)]
pub struct Clues {
    /// `LEOHT_DATA_DIR`.
    pub data_env: Option<PathBuf>,
    /// `LEOHT_CACHE_DIR`.
    pub cache_env: Option<PathBuf>,
    /// `LEOHT_SAMPLES_DIR`.
    pub samples_env: Option<PathBuf>,
    /// The running program's path.
    pub exe: Option<PathBuf>,
    /// The home folder.
    pub home: Option<PathBuf>,
    /// True in the trial build.
    pub trial: bool,
}

impl Clues {
    /// The clues for this process.
    #[must_use]
    pub fn from_process() -> Self {
        let env = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Self {
            data_env: env("LEOHT_DATA_DIR"),
            cache_env: env("LEOHT_CACHE_DIR"),
            samples_env: env("LEOHT_SAMPLES_DIR"),
            exe: std::env::current_exe().ok(),
            home: env("HOME"),
            trial: cfg!(feature = "trial"),
        }
    }
}

/// The folder that holds `Leoht.app`, if `exe` is inside an app bundle
/// (`…/Leoht.app/Contents/MacOS/leoht-ui`).
#[must_use]
pub fn beside_app(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_bundle = macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app";
    is_bundle.then(|| bundle.parent().map(Path::to_path_buf))?
}

impl Places {
    /// Works the folders out. Environment variables win; then the trial folder; then the usual
    /// Mac places.
    #[must_use]
    pub fn find(clues: &Clues) -> Self {
        let trial_dir = if clues.trial {
            clues.exe.as_deref().and_then(beside_app)
        } else {
            None
        };
        let data_dir = clues
            .data_env
            .clone()
            .or_else(|| trial_dir.as_ref().map(|d| d.join("data")))
            .or_else(|| {
                clues
                    .home
                    .as_ref()
                    .map(|h| h.join(MAC_APP_DATA).join("Leoht"))
            });
        let cache_dir = clues
            .cache_env
            .clone()
            .or_else(|| trial_dir.as_ref().map(|d| d.join("data").join("cache")));
        let samples_dir = clues
            .samples_env
            .clone()
            .or_else(|| trial_dir.as_ref().map(|d| d.join("samples")));
        Self {
            data_dir,
            cache_dir,
            samples_dir,
        }
    }

    /// The preferences file.
    #[must_use]
    pub fn prefs_file(&self) -> Option<PathBuf> {
        self.data_dir.as_ref().map(|d| d.join("preferences.json"))
    }
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;
