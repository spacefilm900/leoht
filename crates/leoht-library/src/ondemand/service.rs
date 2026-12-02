//! The worker pool behind [`ThumbService`].

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use camino::Utf8PathBuf;

use super::queue::{Job, JobQueue, Key};
use super::types::{
    MAX_SERVICE_WORKERS, ServiceOptions, Stats, ThumbOutcome, ThumbResult, default_workers,
};
use super::work::work;
use crate::Library;

struct State {
    queue: JobQueue,
    /// Keys being worked on, with the newest generation that asked for each.
    in_flight: HashMap<Key, u64>,
    paused: bool,
    closed: bool,
    stats: Stats,
}

struct Shared {
    state: Mutex<State>,
    /// Signalled when work arrives, on resume and on close.
    work: Condvar,
    /// Signalled when the line and the workers are both empty.
    idle: Condvar,
    root: Utf8PathBuf,
    thumbs: Utf8PathBuf,
    results: Sender<ThumbResult>,
    wake: Arc<dyn Fn() + Send + Sync>,
    /// Live count of workers still running, for shutdown tests.
    alive: AtomicUsize,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A pool of thumbnail workers with a priority queue in front of it. Dropping it stops the
/// workers (work still waiting is abandoned; a render in progress finishes first).
pub struct ThumbService {
    shared: Arc<Shared>,
    handles: Vec<JoinHandle<()>>,
}

impl ThumbService {
    /// Starts the workers. Photos are read under `root`; thumbnails go under `thumbs`. Every
    /// result is sent on `results`, and `wake` is called after each one (a UI uses it to ask for
    /// a repaint; it must be cheap and must not block).
    #[must_use]
    pub fn start(
        root: Utf8PathBuf,
        thumbs: Utf8PathBuf,
        options: ServiceOptions,
        results: Sender<ThumbResult>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        let workers = options
            .workers
            .unwrap_or_else(default_workers)
            .clamp(1, MAX_SERVICE_WORKERS);
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                queue: JobQueue::new(options.queue_capacity),
                in_flight: HashMap::new(),
                paused: false,
                closed: false,
                stats: Stats::default(),
            }),
            work: Condvar::new(),
            idle: Condvar::new(),
            root,
            thumbs,
            results,
            wake,
            alive: AtomicUsize::new(0),
        });
        let handles = (0..workers)
            .filter_map(|n| {
                let shared = Arc::clone(&shared);
                shared.alive.fetch_add(1, Ordering::SeqCst);
                let counted = Arc::clone(&shared);
                let started = std::thread::Builder::new()
                    .name(format!("leoht-thumb-{n}"))
                    .spawn(move || {
                        worker(&shared);
                        shared.alive.fetch_sub(1, Ordering::SeqCst);
                    });
                // A thread the system would not start: the pool is one worker smaller.
                if started.is_err() {
                    counted.alive.fetch_sub(1, Ordering::SeqCst);
                }
                started.ok()
            })
            .collect();
        Self { shared, handles }
    }

    /// Asks for a thumbnail. Repeated requests for the same photo and size are merged.
    pub fn request(&self, job: Job) {
        let mut state = self.shared.lock();
        state.stats.requested += 1;
        let key = job.key();
        if let Some(generation) = state.in_flight.get_mut(&key) {
            *generation = (*generation).max(job.generation);
            state.stats.merged += 1;
            return;
        }
        let pushed = state.queue.push(job);
        state.stats.merged += usize::from(pushed.merged);
        state.stats.dropped += pushed.dropped;
        drop(state);
        self.shared.work.notify_one();
    }

    /// Cancels every waiting request from a view older than `generation`; returns how many.
    /// Work already running finishes (its result may still be useful in the cache), and its
    /// result carries the old generation so the receiver can drop it.
    #[allow(clippy::must_use_candidate, reason = "the count is only informational")]
    pub fn cancel_older_than(&self, generation: u64) -> usize {
        let mut state = self.shared.lock();
        let n = state.queue.cancel_older_than(generation);
        state.stats.cancelled += n;
        self.notify_if_idle(&state);
        n
    }

    /// Cancels the waiting request for `key`, if there is one.
    #[allow(
        clippy::must_use_candidate,
        reason = "whether anything was waiting is only informational"
    )]
    pub fn cancel(&self, key: &Key) -> bool {
        let mut state = self.shared.lock();
        let found = state.queue.cancel(key);
        state.stats.cancelled += usize::from(found);
        self.notify_if_idle(&state);
        found
    }

    /// Holds the workers from starting new work (running work finishes). For tests, and for a
    /// caller that wants to settle a burst of requests before any is served.
    pub fn pause(&self) {
        self.shared.lock().paused = true;
    }

    /// Lets the workers go on.
    pub fn resume(&self) {
        self.shared.lock().paused = false;
        self.shared.work.notify_all();
    }

    /// Requests waiting.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.shared.lock().queue.len()
    }

    /// The counters so far.
    #[must_use]
    pub fn stats(&self) -> Stats {
        self.shared.lock().stats
    }

    /// Waits until nothing is waiting or running, or `timeout` passes. True if it went idle.
    #[must_use]
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut state = self.shared.lock();
        while !(state.queue.is_empty() && state.in_flight.is_empty()) {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            state = self
                .shared
                .idle
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }

    fn notify_if_idle(&self, state: &State) {
        if state.queue.is_empty() && state.in_flight.is_empty() {
            self.shared.idle.notify_all();
        }
    }
}

impl Drop for ThumbService {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.work.notify_all();
        for handle in self.handles.drain(..) {
            // A worker that panicked has already reported nothing useful; there is no one to tell.
            let _ = handle.join();
        }
    }
}

impl Library {
    /// Starts a [`ThumbService`] for this library's photos and thumbnail cache. The service has
    /// its own threads and never touches the catalog; the caller keeps ownership of the library.
    #[must_use]
    pub fn start_thumb_service(
        &self,
        options: ServiceOptions,
        results: Sender<ThumbResult>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> ThumbService {
        ThumbService::start(
            self.paths.root.clone(),
            self.paths.thumbs.clone(),
            options,
            results,
            wake,
        )
    }
}

/// One worker: take the best job, do it, report, repeat until closed.
fn worker(shared: &Shared) {
    loop {
        let job = {
            let mut state = shared.lock();
            loop {
                if state.closed {
                    return;
                }
                if !state.paused
                    && let Some(job) = state.queue.pop()
                {
                    state.in_flight.insert(job.key(), job.generation);
                    state.stats.max_in_flight =
                        state.stats.max_in_flight.max(state.in_flight.len());
                    break job;
                }
                state = shared
                    .work
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        let key = job.key();
        let (outcome, updated) = catch_unwind(AssertUnwindSafe(|| {
            work(&shared.root, &shared.thumbs, &job)
        }))
        .unwrap_or_else(|_| (ThumbOutcome::Failed("worker_stopped".to_owned()), None));
        let generation = {
            let mut state = shared.lock();
            let generation = state.in_flight.remove(&key).unwrap_or(job.generation);
            match &outcome {
                ThumbOutcome::Ready {
                    from_cache: true, ..
                } => state.stats.cache_hits += 1,
                ThumbOutcome::Ready { .. } => state.stats.rendered += 1,
                _ => state.stats.failed += 1,
            }
            if state.queue.is_empty() && state.in_flight.is_empty() {
                shared.idle.notify_all();
            }
            generation
        };
        // The receiver may be gone (the window closed); the work is in the cache all the same.
        let _ = shared.results.send(ThumbResult {
            key,
            generation,
            outcome,
            updated,
        });
        (shared.wake)();
    }
}
