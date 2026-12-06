//! Thumbnails served to the web view over Leoht's own `leoht://` protocol.
//!
//! An `<img>` in the grid asks for `leoht://localhost/<photo path>?e=<edge>&g=<generation>&w=<v|p>`
//! (on Windows, `http://leoht.localhost/…`). The request waits here while the backend's thumbnail
//! service makes or finds the thumbnail, then is answered with the file's bytes: no base64, no
//! JSON, and the web engine decodes the JPEG off its main thread. Several requests for one photo
//! share one backend question (per size). When the user moves to another folder, requests from the old
//! view are answered "gone" so the web engine does not keep them open.
//!
//! No Tauri types here: the answer is a callback, so all of this is tested without a window.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use leoht_backend::{Command, Want};
use percent_encoding::percent_decode_str;

/// The answer to one thumbnail request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// The thumbnail file's bytes and their media type.
    Image {
        /// The file's contents.
        bytes: Vec<u8>,
        /// `image/jpeg` or `image/png`.
        mime: &'static str,
    },
    /// No thumbnail can be made; the words say why (from the error table).
    Placeholder(String),
    /// The view that asked has been left; nothing will come.
    Gone,
    /// The request could not be understood, or the thumbnail file could not be read.
    Bad,
}

/// What answers a request, once.
pub type Respond = Box<dyn FnOnce(Reply) + Send>;

/// One parsed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Library-relative photo path.
    pub path: String,
    /// Longest edge wanted, in pixels.
    pub edge: u32,
    /// The view asking.
    pub generation: u64,
    /// On screen now, or just ahead.
    pub want: Want,
}

/// Reads a request from the URL's path (`/<percent-encoded photo path>`) and query.
#[must_use]
pub fn parse(path: &str, query: Option<&str>) -> Option<Request> {
    let encoded = path.strip_prefix('/')?;
    let photo = percent_decode_str(encoded).decode_utf8().ok()?.into_owned();
    if photo.is_empty() {
        return None;
    }
    let (mut edge, mut generation, mut want) = (None, None, Want::Visible);
    for pair in query.unwrap_or_default().split('&') {
        match pair.split_once('=') {
            Some(("e", v)) => edge = v.parse().ok(),
            Some(("g", v)) => generation = v.parse().ok(),
            Some(("w", "p")) => want = Want::Prefetch,
            _ => {}
        }
    }
    Some(Request {
        path: photo,
        edge: edge.filter(|e| (16..=4096).contains(e))?,
        generation: generation?,
        want,
    })
}

struct Waiter {
    generation: u64,
    since: Instant,
    respond: Respond,
}

/// What one backend question is about: a photo at one size.
type Key = (String, u32);

#[derive(Default)]
struct Inner {
    /// Requests waiting, by photo and size.
    waiting: HashMap<Key, Vec<Waiter>>,
    /// The generation and priority each photo and size was last asked of the backend with.
    asked: HashMap<Key, (u64, Want)>,
    /// Requests from views older than this are answered "gone".
    oldest: u64,
    /// Microseconds from request to answer, for the benchmark (capped).
    latencies_us: Vec<u32>,
}

/// The requests waiting for thumbnails.
#[derive(Default)]
pub struct Thumbs {
    inner: Mutex<Inner>,
}

/// Most latencies kept for the benchmark report.
const LATENCY_SAMPLES: usize = 200_000;

impl Thumbs {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Registers a request; returns the backend question to send: the first for this photo at
    /// this size, or a repeat when a prefetched photo is now wanted on screen (the backend
    /// merges repeats and keeps the higher priority).
    pub fn ask(&self, request: Request, respond: Respond) -> Option<Command> {
        let mut inner = self.lock();
        if request.generation < inner.oldest {
            drop(inner);
            respond(Reply::Gone);
            return None;
        }
        let key = (request.path.clone(), request.edge);
        let list = inner.waiting.entry(key.clone()).or_default();
        let first = list.is_empty();
        list.push(Waiter {
            generation: request.generation,
            since: Instant::now(),
            respond,
        });
        let promoted = !first
            && request.want == Want::Visible
            && inner
                .asked
                .get(&key)
                .is_some_and(|&(_, w)| w == Want::Prefetch);
        (first || promoted).then(|| {
            inner.asked.insert(key, (request.generation, request.want));
            question(request.path, request.edge, request.want, request.generation)
        })
    }

    /// The thumbnail for `path` at `edge` is in `file`: answers everyone waiting for it.
    pub fn ready(&self, path: &str, edge: u32, file: &str) {
        let waiters = self.take(|(p, e)| p == path && *e == edge);
        if waiters.is_empty() {
            return;
        }
        let reply = std::fs::read(file).map_or(Reply::Bad, |bytes| Reply::Image {
            bytes,
            mime: mime_of(file),
        });
        self.answer(waiters, &reply);
    }

    /// No thumbnail can be made for `path` (at any size).
    pub fn placeholder(&self, path: &str, words: String) {
        let waiters = self.take(|(p, _)| p == path);
        self.answer(waiters, &Reply::Placeholder(words));
    }

    /// Requests from views older than `generation` are answered "gone". Returns the questions to
    /// ask again for photos still wanted by a newer view whose backend question was cancelled.
    pub fn cancel_older_than(&self, generation: u64) -> Vec<Command> {
        let mut gone = Vec::new();
        let mut again = Vec::new();
        {
            let mut inner = self.lock();
            inner.oldest = inner.oldest.max(generation);
            let Inner { waiting, asked, .. } = &mut *inner;
            waiting.retain(|key, list| {
                let (old, new): (Vec<_>, Vec<_>) =
                    list.drain(..).partition(|w| w.generation < generation);
                gone.extend(old);
                *list = new;
                if let (Some(newest), Some(&(was, want))) =
                    (list.iter().map(|w| w.generation).max(), asked.get(key))
                    && was < generation
                {
                    asked.insert(key.clone(), (newest, want));
                    again.push(question(key.0.clone(), key.1, want, newest));
                }
                !list.is_empty()
            });
            asked.retain(|key, _| waiting.contains_key(key));
        }
        for waiter in gone {
            (waiter.respond)(Reply::Gone);
        }
        again
    }

    /// Requests still waiting (for tests and the benchmark).
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.lock().waiting.values().map(Vec::len).sum()
    }

    /// Request-to-answer times so far, in microseconds.
    #[must_use]
    pub fn latencies_us(&self) -> Vec<u32> {
        self.lock().latencies_us.clone()
    }

    /// Removes and returns the waiters of every question that `matches`.
    fn take(&self, matches: impl Fn(&Key) -> bool) -> Vec<Waiter> {
        let mut inner = self.lock();
        let keys: Vec<Key> = inner
            .waiting
            .keys()
            .filter(|k| matches(k))
            .cloned()
            .collect();
        let mut waiters = Vec::new();
        for key in keys {
            inner.asked.remove(&key);
            waiters.extend(inner.waiting.remove(&key).unwrap_or_default());
        }
        waiters
    }

    fn answer(&self, waiters: Vec<Waiter>, reply: &Reply) {
        let now = Instant::now();
        {
            let mut inner = self.lock();
            for w in &waiters {
                if inner.latencies_us.len() < LATENCY_SAMPLES {
                    let us = now.duration_since(w.since).as_micros();
                    inner
                        .latencies_us
                        .push(u32::try_from(us).unwrap_or(u32::MAX));
                }
            }
        }
        for waiter in waiters {
            (waiter.respond)(reply.clone());
        }
    }
}

fn question(path: String, edge: u32, want: Want, generation: u64) -> Command {
    Command::Thumbnails {
        paths: vec![path],
        edge,
        want,
        generation,
    }
}

/// The media type of a thumbnail file, from its name.
#[must_use]
pub fn mime_of(file: &str) -> &'static str {
    if file.to_ascii_lowercase().ends_with(".png") {
        "image/png"
    } else {
        "image/jpeg"
    }
}

#[cfg(test)]
#[path = "thumbs_tests.rs"]
mod tests;
