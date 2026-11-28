//! Single-path checks that apply the walk's rules to one path at a time.
//!
//! The file watcher learns about individual paths. [`PathFilter`] answers, for
//! one path, the same questions the full walk answers while descending: is it
//! hidden or ignored (nor any folder above it), and if it is a photo file, what
//! are its size and modification time. Like the walk, it only reads metadata.

use camino::Utf8Path;
use ignore::gitignore::Gitignore;
use leoht_core::PhotoFormat;

use crate::walk::{build_ignore, found_from_meta};
use crate::{FoundFile, LibraryConfig, ScanError, SkipReason};

/// The walk's listing rules, applied to single paths under one library root.
pub struct PathFilter {
    root: camino::Utf8PathBuf,
    config: LibraryConfig,
    ignore: Gitignore,
}

impl PathFilter {
    /// Compiles `config`'s rules for the library at `root`.
    ///
    /// # Errors
    /// [`ScanError::Config`] if an ignore pattern is invalid.
    pub fn new(root: &Utf8Path, config: &LibraryConfig) -> Result<Self, ScanError> {
        Ok(Self {
            root: root.to_owned(),
            config: config.clone(),
            ignore: build_ignore(root, config)?,
        })
    }

    /// The library-relative form of `abs`, or `None` if it is outside the library.
    #[must_use]
    pub fn relative<'a>(&self, abs: &'a Utf8Path) -> Option<&'a Utf8Path> {
        abs.strip_prefix(&self.root).ok()
    }

    /// True if the walk would reach `abs`: no folder from the root down to it
    /// (and not `abs` itself) is hidden or matches an ignore pattern.
    /// `is_dir` says whether `abs` itself is a folder. The root is always listed.
    #[must_use]
    pub fn is_listed(&self, abs: &Utf8Path, is_dir: bool) -> bool {
        let Some(rel) = self.relative(abs) else {
            return false;
        };
        let mut path = self.root.clone();
        let count = rel.components().count();
        for (i, part) in rel.components().enumerate() {
            path.push(part);
            if part.as_str().starts_with('.') {
                return false;
            }
            let dir = i + 1 < count || is_dir;
            if self.ignore.matched(&path, dir).is_ignore() {
                return false;
            }
        }
        true
    }

    /// True if a folder between the library root and `abs` (not `abs` itself) is a
    /// symbolic link. The walk never follows links, so nothing below one is part
    /// of the library, but the operating system would happily read through it.
    #[must_use]
    pub fn through_symlink(&self, abs: &Utf8Path) -> bool {
        let mut dir = abs.parent();
        while let Some(d) = dir {
            if d == self.root || !d.starts_with(&self.root) {
                return false;
            }
            if std::fs::symlink_metadata(d).is_ok_and(|m| m.file_type().is_symlink()) {
                return true;
            }
            dir = d.parent();
        }
        false
    }

    /// The photo at `abs`, if it is a regular file with a wanted extension.
    /// `Ok(None)`: not a photo, not a file, gone, or the format is switched off.
    ///
    /// # Errors
    /// [`SkipReason`] for a symbolic link, or when the file's facts cannot be read.
    pub fn stat_photo(&self, abs: &Utf8Path) -> Result<Option<FoundFile>, SkipReason> {
        let Some(format) = abs.extension().and_then(PhotoFormat::from_extension) else {
            return Ok(None);
        };
        if !self.config.format_enabled(format) {
            return Ok(None);
        }
        let Some(rel) = self.relative(abs) else {
            return Ok(None);
        };
        if self.through_symlink(abs) {
            return Err(SkipReason::Symlink);
        }
        let meta = match std::fs::symlink_metadata(abs) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(SkipReason::Unreadable(e.to_string())),
        };
        if meta.file_type().is_symlink() {
            return Err(SkipReason::Symlink);
        }
        if !meta.is_file() {
            return Ok(None);
        }
        found_from_meta(abs, rel, format, &meta).map(Some)
    }
}

#[cfg(test)]
#[path = "filter_tests.rs"]
mod tests;
