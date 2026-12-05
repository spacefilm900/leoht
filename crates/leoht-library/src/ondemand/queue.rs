//! The waiting line for on-demand thumbnails: a priority queue that can merge, cancel and cap.
//!
//! Rules (ADR-0010 section 2):
//! * photos on screen go before photos in the prefetch margin;
//! * within a priority, the **newest** request goes first, so scrolling away abandons old work;
//! * a request for something already waiting is merged into it, never queued twice, and never
//!   lowers its priority;
//! * work for an old view (an older generation) can be cancelled in one call;
//! * the line has a size cap: when it overflows, the least wanted entries are dropped.
//!
//! This is plain data structures with no threads, so every rule is unit-tested directly.

use std::collections::{BTreeMap, HashMap};

use leoht_core::{Photo, RelPath};

/// How badly a thumbnail is wanted. The order is the order of service: `Visible` first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    /// In the rows just ahead of the visible ones.
    Prefetch,
    /// On screen now.
    Visible,
}

/// What a request is about: one photo at one size. Two requests with the same key are the same
/// work.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    /// The photo's library-relative path.
    pub path: RelPath,
    /// Longest edge of the thumbnail, in pixels.
    pub edge: u32,
}

/// One request for a thumbnail.
#[derive(Debug, Clone)]
pub struct Job {
    /// The photo, as the catalog has it (format, orientation, and hash if known).
    pub photo: Photo,
    /// Longest edge wanted, in pixels.
    pub edge: u32,
    /// How badly it is wanted.
    pub priority: Priority,
    /// The view this was asked for; results for older views can be dropped by the receiver.
    pub generation: u64,
}

impl Job {
    /// What this job is about.
    #[must_use]
    pub fn key(&self) -> Key {
        Key {
            path: self.photo.path.clone(),
            edge: self.edge,
        }
    }
}

/// What happened to a pushed job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pushed {
    /// It was already waiting and was merged into the existing entry.
    pub merged: bool,
    /// Entries dropped because the line was over its size cap.
    pub dropped: usize,
}

struct Entry {
    job: Job,
    seq: u64,
}

/// The line itself.
pub struct JobQueue {
    capacity: usize,
    next_seq: u64,
    /// Service order: the last entry is served first (highest priority, then newest).
    order: BTreeMap<(Priority, u64), Key>,
    entries: HashMap<Key, Entry>,
}

impl JobQueue {
    /// An empty line holding at most `capacity` jobs (at least one).
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            next_seq: 0,
            order: BTreeMap::new(),
            entries: HashMap::new(),
        }
    }

    /// Jobs waiting.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True if nothing is waiting.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// True if a job for `key` is waiting.
    #[must_use]
    pub fn contains(&self, key: &Key) -> bool {
        self.entries.contains_key(key)
    }

    /// Adds a job, merging with a waiting one for the same key (keeping the higher priority, and
    /// the generation and photo snapshot of whichever request is newer, so a merged job always
    /// describes one request; it becomes the newest in its priority). If the line is then over its cap, the
    /// least wanted jobs (lowest priority, oldest) are dropped.
    pub fn push(&mut self, mut job: Job) -> Pushed {
        let key = job.key();
        let merged = if let Some(old) = self.entries.remove(&key) {
            self.order.remove(&(old.job.priority, old.seq));
            job.priority = job.priority.max(old.job.priority);
            if old.job.generation > job.generation {
                job.generation = old.job.generation;
                job.photo = old.job.photo;
            }
            true
        } else {
            false
        };
        self.next_seq += 1;
        self.order
            .insert((job.priority, self.next_seq), key.clone());
        self.entries.insert(
            key,
            Entry {
                job,
                seq: self.next_seq,
            },
        );
        let mut dropped = 0;
        while self.entries.len() > self.capacity {
            let Some((_, key)) = self.order.pop_first() else {
                break;
            };
            self.entries.remove(&key);
            dropped += 1;
        }
        Pushed { merged, dropped }
    }

    /// Takes the job to serve next: the highest priority, and within it the newest.
    pub fn pop(&mut self) -> Option<Job> {
        self.pop_ready(|_| false)
    }

    /// Like [`pop`](Self::pop), but skips jobs whose key is `busy` (already being worked on);
    /// they stay waiting, in their place.
    pub fn pop_ready(&mut self, busy: impl Fn(&Key) -> bool) -> Option<Job> {
        let (&slot, _) = self.order.iter().rev().find(|(_, key)| !busy(key))?;
        let key = self.order.remove(&slot)?;
        self.entries.remove(&key).map(|e| e.job)
    }

    /// Removes every waiting job asked for by a view older than `generation`; returns how many.
    pub fn cancel_older_than(&mut self, generation: u64) -> usize {
        let stale: Vec<Key> = self
            .entries
            .iter()
            .filter(|(_, e)| e.job.generation < generation)
            .map(|(k, _)| k.clone())
            .collect();
        for key in &stale {
            self.remove(key);
        }
        stale.len()
    }

    /// Removes the waiting job for `key`, if any.
    pub fn cancel(&mut self, key: &Key) -> bool {
        self.remove(key)
    }

    fn remove(&mut self, key: &Key) -> bool {
        self.entries.remove(key).is_some_and(|e| {
            self.order.remove(&(e.job.priority, e.seq));
            true
        })
    }
}

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;
