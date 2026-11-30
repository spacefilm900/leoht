//! Keeping the catalog current while the library changes (FR-LIB-02).
//!
//! [`Library::watch`] starts the platform watcher (`FSEvents` on macOS, inotify
//! on Linux), then scans once, then loops: notifications are debounced into
//! batches ([`debounce`]), and each batch updates only the paths involved
//! ([`Library::apply_changes`]). Because events can be missed (a full queue, a
//! network volume, a sleeping laptop), a full incremental scan runs every
//! `reconcile_every` as a safety net, and right away when the platform says it
//! lost events. Only the library is read; nothing in it is ever written.

mod debounce;
mod events;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use crate::{Library, LibraryError, ScanSummary};
use debounce::{Batch, Debouncer};

/// How long to block waiting for events before checking the stop flag.
const STOP_POLL: Duration = Duration::from_millis(100);

/// Timing for [`Library::watch`].
#[derive(Debug, Clone)]
pub struct WatchOptions {
    /// Quiet time after the last notification before a batch is applied.
    pub quiet: Duration,
    /// The longest a batch is held back while changes keep arriving.
    pub max_wait: Duration,
    /// How often a full reconcile scan runs as a safety net; `None` turns it off.
    pub reconcile_every: Option<Duration>,
    /// More distinct changed paths than this in one batch trigger a full scan.
    pub max_pending: usize,
    /// Use the platform's change notifications. Turn off for volumes that
    /// deliver none (some network shares): the library is then only
    /// re-checked every `reconcile_every`, which becomes the polling interval.
    pub use_events: bool,
}

impl Default for WatchOptions {
    /// 300 ms quiet, 2 s at most, a reconcile every minute: changes show up
    /// well inside FR-LIB-02's 5 seconds.
    fn default() -> Self {
        Self {
            quiet: Duration::from_millis(300),
            max_wait: Duration::from_secs(2),
            reconcile_every: Some(Duration::from_secs(60)),
            max_pending: 2_000,
            use_events: true,
        }
    }
}

/// What the watcher reports to its caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchEvent {
    /// The initial scan, after the watcher started.
    Initial(ScanSummary),
    /// A batch of file changes was applied to the catalog.
    Changed(ScanSummary),
    /// A full reconcile scan ran (periodic, or after lost events).
    Reconciled(ScanSummary),
    /// The platform watcher reported a problem; a reconcile follows.
    Problem(String),
}

impl Library {
    /// Watches the library and keeps the catalog current until `stop` is set.
    ///
    /// The watcher starts before the first scan, so a change made during that
    /// scan is not lost. Every applied batch is reported through `on_event`.
    ///
    /// # Errors
    /// The watcher cannot start, or a scan or catalog update fails.
    pub fn watch(
        &mut self,
        options: &WatchOptions,
        stop: &AtomicBool,
        mut on_event: impl FnMut(WatchEvent),
    ) -> Result<(), LibraryError> {
        let (tx, rx) = channel();
        let root = self.paths.root.clone();
        // `tx` stays alive for the whole watch, so a polling-only watch (no
        // platform watcher) simply never receives anything.
        let _watcher = if options.use_events {
            Some(
                leoht_scan::watch_library(&root, tx.clone())
                    .map_err(|e| LibraryError::Watch(e.to_string()))?,
            )
        } else {
            None
        };
        let mut debouncer = Debouncer::new(options.quiet, options.max_wait, options.max_pending);
        on_event(WatchEvent::Initial(self.scan(|_| {})?));
        let mut next_reconcile = options.reconcile_every.map(|d| Instant::now() + d);

        while !stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            let wake = [debouncer.deadline(), next_reconcile]
                .into_iter()
                .flatten()
                .min()
                .map_or(STOP_POLL, |t| {
                    t.saturating_duration_since(now).min(STOP_POLL)
                });
            match rx.recv_timeout(wake) {
                Ok(Ok(event)) => events::feed(&event, &root, Instant::now(), &mut debouncer),
                Ok(Err(e)) => {
                    on_event(WatchEvent::Problem(e.to_string()));
                    debouncer.push_rescan(Instant::now());
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(LibraryError::Watch("the watcher stopped".to_owned()));
                }
            }
            let now = Instant::now();
            match debouncer.take_ready(now) {
                Some(Batch::Paths(paths)) => {
                    let summary = self.apply_changes(&paths)?;
                    // Touched but not different (a re-save with the same
                    // size and time, a non-photo): nothing to report.
                    if summary.added + summary.updated + summary.removed > 0 {
                        on_event(WatchEvent::Changed(summary));
                    }
                }
                Some(Batch::Rescan) => {
                    on_event(WatchEvent::Reconciled(self.scan(|_| {})?));
                    next_reconcile = options.reconcile_every.map(|d| now + d);
                }
                None => {}
            }
            if next_reconcile.is_some_and(|t| now >= t) {
                on_event(WatchEvent::Reconciled(self.scan(|_| {})?));
                next_reconcile = options.reconcile_every.map(|d| now + d);
            }
        }
        Ok(())
    }
}
