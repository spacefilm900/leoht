//! Bringing the catalog up to date for a handful of changed paths.
//!
//! A file watcher reports *where* something happened, not *what*. So each path
//! is looked at as it is now: a folder is re-walked (new, changed and vanished
//! files below it are reconciled), a file is probed if it is new or changed,
//! and a path that no longer exists drops its row and any rows below it. A
//! rename is simply both of its paths. Everything here only reads the library.

use std::fs;
use std::time::Instant;

use camino::{Utf8Path, Utf8PathBuf};
use leoht_catalog::FileState;
use leoht_scan::{LibraryConfig, PathFilter, SkipReason, probe_file};

use crate::{Library, LibraryError, ScanSummary};

impl Library {
    /// Updates the catalog for `paths` (absolute paths inside the library, for
    /// example from a file watcher) without walking the rest of the library.
    ///
    /// Paths outside the library, hidden or ignored paths and non-photo files
    /// are skipped. The summary counts only what these paths caused.
    ///
    /// # Errors
    /// The library config is unusable or the catalog failed. Problems with
    /// single files become damage records, as in [`Library::scan`].
    pub fn apply_changes(&mut self, paths: &[Utf8PathBuf]) -> Result<ScanSummary, LibraryError> {
        let start = Instant::now();
        let config = LibraryConfig::load(&self.paths.root)?;
        let filter = PathFilter::new(&self.paths.root, &config)?;
        let mut summary = ScanSummary::default();
        for abs in paths {
            self.apply_one(&config, &filter, abs, &mut summary)?;
        }
        summary.damaged = self.catalog.damaged_count()?;
        summary.elapsed = start.elapsed();
        Ok(summary)
    }

    fn apply_one(
        &mut self,
        config: &LibraryConfig,
        filter: &PathFilter,
        abs: &Utf8Path,
        summary: &mut ScanSummary,
    ) -> Result<(), LibraryError> {
        let Some(rel) = filter.relative(abs).filter(|r| !r.as_str().is_empty()) else {
            return Ok(()); // outside the library, or the root itself
        };
        let rel = rel.as_str().replace('\\', "/");
        // Nothing below a symbolic link belongs to the library (the walk never follows links).
        let is_dir =
            fs::symlink_metadata(abs).is_ok_and(|m| m.is_dir()) && !filter.through_symlink(abs);
        if !filter.is_listed(abs, is_dir) {
            return Ok(());
        }
        let mut known = self.catalog.file_states_under(&rel)?;
        if is_dir {
            match self.sync_tree(config, abs, &mut known, false, summary, &mut |_| {}) {
                Ok(skipped) => {
                    self.remove_gone(&known, &skipped, summary)?;
                    return Ok(());
                }
                // A real failure while the folder is still there.
                Err(e) if fs::symlink_metadata(abs).is_ok_and(|m| m.is_dir()) => return Err(e),
                // The folder vanished (or became a file) after we looked at it: treat it
                // like any other path that is gone, below.
                Err(_) => known = self.catalog.file_states_under(&rel)?,
            }
        }
        // A file, or a path that is gone (maybe a folder that was removed).
        match filter.stat_photo(abs) {
            Ok(Some(found)) => {
                summary.found += 1;
                let previous = known.remove(&found.rel);
                if previous.is_some_and(|s| same_file(s, &found)) {
                    summary.unchanged += 1;
                } else {
                    if previous.is_some() {
                        summary.updated += 1;
                    } else {
                        summary.added += 1;
                    }
                    self.catalog.upsert_photos(&[probe_file(&found)])?;
                    summary.probed += 1;
                }
            }
            Ok(None) | Err(SkipReason::Symlink | SkipReason::NonUtf8Name) => {}
            // Cannot read it right now: keep what the catalog has; a later
            // change or the periodic reconcile settles it.
            Err(SkipReason::Unreadable(_)) => return Ok(()),
        }
        // Rows below a path that is now a file or gone have lost their files.
        self.remove_gone(&known, &[], summary)?;
        Ok(())
    }
}

fn same_file(state: FileState, found: &leoht_scan::FoundFile) -> bool {
    state.size_bytes == found.size_bytes
        && state.modified_unix_secs == found.modified_unix_secs
        && state.modified_nanos == found.modified_nanos
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;
