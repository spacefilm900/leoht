//! A watcher running on its own thread, plus a separate reader of the same
//! catalog (as another process or a UI would have), for the watch tests.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use camino::{Utf8Path, Utf8PathBuf};
use leoht_library::{Library, WatchEvent, WatchOptions};

/// FR-LIB-02: "within 5 seconds".
pub const WITHIN: Duration = Duration::from_secs(5);

/// A watch running on its own thread, plus a separate reader of the same catalog.
pub struct Session {
    root: Utf8PathBuf,
    cache: Utf8PathBuf,
    _cache_dir: tempfile::TempDir,
    stop: Arc<AtomicBool>,
    events: Receiver<WatchEvent>,
    thread: Option<JoinHandle<()>>,
}

impl Session {
    /// Starts watching `root` and returns once the initial scan is done.
    pub fn start(root: &Utf8Path, options: WatchOptions) -> Self {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Utf8PathBuf::from_path_buf(cache_dir.path().to_path_buf()).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, events) = channel();
        let thread = {
            let (root, cache, stop) = (root.to_owned(), cache.clone(), Arc::clone(&stop));
            std::thread::spawn(move || {
                let mut lib = Library::open(&root, Some(&cache)).unwrap();
                lib.watch(&options, &stop, |e| {
                    let _ = tx.send(e);
                })
                .unwrap();
            })
        };
        let first = events.recv_timeout(Duration::from_secs(60)).unwrap();
        assert!(matches!(first, WatchEvent::Initial(_)), "{first:?}");
        Self {
            root: root.to_owned(),
            cache,
            _cache_dir: cache_dir,
            stop,
            events,
            thread: Some(thread),
        }
    }

    /// A fresh reader of the catalog (as another process or a UI would have).
    pub fn reader(&self) -> Library {
        Library::open(&self.root, Some(&self.cache)).unwrap()
    }

    /// Waits up to `WITHIN` for `check` to hold on the catalog; panics with `what` otherwise.
    pub fn wait_for(&self, what: &str, check: impl Fn(&Library) -> bool) -> Duration {
        let start = Instant::now();
        loop {
            let lib = self.reader();
            let held = check(&lib);
            let elapsed = start.elapsed();
            // The bound applies to success too: a check that only passes after the
            // deadline is a late update, not an accepted one.
            assert!(
                elapsed <= WITHIN,
                "not within {WITHIN:?}: {what} (took {elapsed:?})"
            );
            if held {
                return elapsed;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Stops the watch and returns every event it reported.
    pub fn finish(mut self) -> Vec<WatchEvent> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().unwrap().join().unwrap();
        self.events.try_iter().collect()
    }
}

impl Drop for Session {
    /// A test that fails before `finish` must not leave the watcher thread running.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // A worker panic must not become a second panic while unwinding.
            let _ = thread.join();
        }
    }
}
