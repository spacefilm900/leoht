//! Collecting bursts of file-change notifications into one batch.
//!
//! Saving a photo or copying a folder produces dozens of notifications within
//! milliseconds. The [`Debouncer`] gathers the paths and releases them once
//! things have been quiet for `quiet`, or after `max_wait` if the changes never
//! stop (a long copy), so the catalog catches up during the copy too. It holds
//! no clock of its own: callers pass `now`, which makes it exactly testable.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use camino::{Utf8Path, Utf8PathBuf};

/// What to do after a quiet period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Batch {
    /// Look at these paths (a path below another listed folder is dropped,
    /// because looking at the folder covers it).
    Paths(Vec<Utf8PathBuf>),
    /// Notifications were lost, too many arrived, or the library config
    /// changed: reconcile the whole library instead.
    Rescan,
}

/// Gathers changed paths until the library has been quiet for a while.
#[derive(Debug)]
pub struct Debouncer {
    quiet: Duration,
    max_wait: Duration,
    max_paths: usize,
    pending: BTreeSet<Utf8PathBuf>,
    rescan: bool,
    first: Option<Instant>,
    last: Option<Instant>,
}

impl Debouncer {
    /// `quiet`: how long without news before a batch is released. `max_wait`:
    /// the longest a batch is held back. `max_paths`: more distinct paths than
    /// this turn the batch into a full rescan, which is cheaper than that many
    /// single lookups.
    #[must_use]
    pub fn new(quiet: Duration, max_wait: Duration, max_paths: usize) -> Self {
        Self {
            quiet,
            max_wait,
            max_paths,
            pending: BTreeSet::new(),
            rescan: false,
            first: None,
            last: None,
        }
    }

    /// Records that something happened at `path`.
    pub fn push_path(&mut self, now: Instant, path: Utf8PathBuf) {
        self.touch(now);
        if self.rescan {
            return;
        }
        self.pending.insert(path);
        if self.pending.len() > self.max_paths {
            self.push_rescan(now);
        }
    }

    /// Records that a full reconcile is needed.
    pub fn push_rescan(&mut self, now: Instant) {
        self.touch(now);
        self.rescan = true;
        self.pending.clear();
    }

    /// True if nothing is waiting.
    #[cfg(test)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.first.is_none()
    }

    /// When the waiting batch becomes ready, if there is one.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        let (first, last) = (self.first?, self.last?);
        Some((last + self.quiet).min(first + self.max_wait))
    }

    /// The batch, if it is ready at `now`; empties the debouncer.
    pub fn take_ready(&mut self, now: Instant) -> Option<Batch> {
        if now < self.deadline()? {
            return None;
        }
        self.first = None;
        self.last = None;
        if std::mem::take(&mut self.rescan) {
            return Some(Batch::Rescan);
        }
        let all = std::mem::take(&mut self.pending);
        let mut kept: Vec<Utf8PathBuf> = Vec::with_capacity(all.len());
        // Sorted component-wise, so everything below a folder follows it.
        for path in all {
            if !kept.last().is_some_and(|k| is_below(&path, k)) {
                kept.push(path);
            }
        }
        Some(Batch::Paths(kept))
    }

    fn touch(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.last = Some(now);
    }
}

fn is_below(path: &Utf8Path, ancestor: &Utf8Path) -> bool {
    path != ancestor && path.starts_with(ancestor)
}

#[cfg(test)]
#[path = "debounce_tests.rs"]
mod tests;
