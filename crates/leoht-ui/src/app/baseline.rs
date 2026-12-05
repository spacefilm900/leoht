//! The trial's first record of a folder (see `trial`), made on a thread of its own; the
//! trial details report waits for it.

use std::sync::{Arc, Condvar, Mutex, PoisonError};

/// The first record of a folder, being made on a thread of its own: the report waits for it.
#[derive(Debug, Default)]
pub(super) struct Baseline {
    /// `Some(true)` once kept, `Some(false)` if it could not be made.
    done: Mutex<Option<bool>>,
    ready: Condvar,
}

impl Baseline {
    /// Records the outcome; only the first one counts.
    pub(super) fn finish(&self, ok: bool) {
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        if done.is_none() {
            *done = Some(ok);
            self.ready.notify_all();
        }
    }

    /// Waits for the outcome (off the drawing thread only).
    pub(super) fn wait(&self) -> bool {
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(ok) = *done {
                return ok;
            }
            done = self
                .ready
                .wait(done)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// Finishes a baseline as failed if its thread ends (or panics) before finishing it.
pub(super) struct FailUnlessFinished(pub(super) Arc<Baseline>);

impl Drop for FailUnlessFinished {
    fn drop(&mut self) {
        self.0.finish(false);
    }
}
