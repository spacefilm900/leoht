//! The plain types a [`ThumbService`](super::ThumbService) is configured with and answers with.

use std::num::NonZero;

use camino::Utf8PathBuf;
use leoht_core::{Damage, Photo};

use super::queue::Key;

/// Most worker threads: the UI keeps a core, and decoding is memory-hungry (ADR-0010).
pub(super) const MAX_SERVICE_WORKERS: usize = 6;
/// Default size cap of the waiting line.
const DEFAULT_QUEUE_CAPACITY: usize = 2048;

/// How to run the service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceOptions {
    /// Worker threads; `None` picks [`default_workers`].
    pub workers: Option<usize>,
    /// Most requests kept waiting; beyond it the least wanted are dropped.
    pub queue_capacity: usize,
}

impl Default for ServiceOptions {
    fn default() -> Self {
        Self {
            workers: None,
            queue_capacity: DEFAULT_QUEUE_CAPACITY,
        }
    }
}

/// Cores minus two, between one and six, so the interface keeps a core of its own.
#[must_use]
pub fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map_or(1, NonZero::get)
        .saturating_sub(2)
        .clamp(1, MAX_SERVICE_WORKERS)
}

/// What became of one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThumbOutcome {
    /// The thumbnail file exists at `file`.
    Ready {
        /// Where it is, in the thumbnail cache.
        file: Utf8PathBuf,
        /// It was already there; nothing was rendered.
        from_cache: bool,
    },
    /// A RAW photo with no usable embedded preview.
    NoPreview,
    /// The photo is damaged (already known, or found now).
    Damaged(Damage),
    /// A kind of photo this version makes no thumbnail for.
    Unsupported,
    /// The thumbnail could not be made or saved, for a reason that is not the photo's.
    Failed(String),
}

/// The answer to one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbResult {
    /// Which photo and size.
    pub key: Key,
    /// The newest view that asked for it; a receiver drops results from older views.
    pub generation: u64,
    /// What happened.
    pub outcome: ThumbOutcome,
    /// The photo's new catalog row if the worker learned its hash or found it damaged, for the
    /// owner of the catalog to save.
    pub updated: Option<Photo>,
}

/// Counters, for tests and for the performance work-count checks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// Requests received.
    pub requested: usize,
    /// Requests merged into work already waiting or running.
    pub merged: usize,
    /// Waiting requests cancelled.
    pub cancelled: usize,
    /// Waiting requests dropped because the line was full.
    pub dropped: usize,
    /// Thumbnails rendered.
    pub rendered: usize,
    /// Requests answered from thumbnails already in the cache.
    pub cache_hits: usize,
    /// Requests that ended in anything but a thumbnail.
    pub failed: usize,
    /// The most photos being worked on at the same moment.
    pub max_in_flight: usize,
}
