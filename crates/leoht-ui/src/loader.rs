//! Turns thumbnail files into pictures on a thread of its own, so the drawing thread never
//! reads or decodes a file. Pictures come back a few per frame (ADR-0010: at most
//! [`UPLOADS_PER_FRAME`] texture uploads per frame), so a fast scroll never stalls a frame.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;

/// Most pictures handed over (and so uploaded to the GPU) per frame.
pub const UPLOADS_PER_FRAME: usize = 8;

struct Job {
    path: String,
    file: String,
    edge: u32,
    generation: u64,
}

/// What decoding a thumbnail file gave.
pub enum Picture {
    /// The picture.
    Ready(egui::ColorImage),
    /// The file could not be read or decoded (the tile then says so).
    Unreadable,
    /// Not decoded: the view that asked has been left.
    Skipped,
}

/// A decoded thumbnail.
pub struct Decoded {
    /// Which photo.
    pub path: String,
    /// The size it was made at.
    pub edge: u32,
    /// The view that asked; a result for any other view (or another library) is dropped.
    pub generation: u64,
    /// What came of it.
    pub picture: Picture,
}

/// The decoding thread and what is waiting for it.
pub struct Loader {
    jobs: Option<Sender<Job>>,
    done: Receiver<Decoded>,
    in_flight: HashSet<String>,
    oldest_wanted: Arc<AtomicU64>,
}

impl std::fmt::Debug for Loader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Loader")
            .field("in_flight", &self.in_flight.len())
            .finish_non_exhaustive()
    }
}

fn decode(file: &str) -> Option<egui::ColorImage> {
    let picture = image::open(file).ok()?.to_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        picture.as_raw(),
    ))
}

impl Loader {
    /// Starts the thread; each finished picture asks `ctx` to draw again.
    #[must_use]
    pub fn start(ctx: &egui::Context) -> Self {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, done) = channel();
        let oldest_wanted = Arc::new(AtomicU64::new(0));
        let (ctx, oldest) = (ctx.clone(), Arc::clone(&oldest_wanted));
        let started = std::thread::Builder::new()
            .name("leoht-tiles".to_owned())
            .spawn(move || {
                for job in inbox {
                    // Work for a view the user has left is skipped, not done.
                    let picture = if job.generation < oldest.load(Ordering::Relaxed) {
                        Picture::Skipped
                    } else {
                        decode(&job.file).map_or(Picture::Unreadable, Picture::Ready)
                    };
                    let decoded = Decoded {
                        path: job.path,
                        edge: job.edge,
                        generation: job.generation,
                        picture,
                    };
                    if outbox.send(decoded).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        Self {
            jobs: started.is_ok().then_some(jobs),
            done,
            in_flight: HashSet::new(),
            oldest_wanted,
        }
    }

    /// Asks for `file` to be decoded for `path`, unless it already is being.
    pub fn request(&mut self, path: &str, file: &str, edge: u32, generation: u64) {
        let Some(jobs) = &self.jobs else { return };
        if self.in_flight.insert(path.to_owned()) {
            let _ = jobs.send(Job {
                path: path.to_owned(),
                file: file.to_owned(),
                edge,
                generation,
            });
        }
    }

    /// True if `path` is waiting to be decoded.
    #[must_use]
    pub fn is_waiting(&self, path: &str) -> bool {
        self.in_flight.contains(path)
    }

    /// Work for views older than `generation` is no longer wanted.
    pub fn cancel_older_than(&self, generation: u64) {
        self.oldest_wanted.store(generation, Ordering::Relaxed);
    }

    /// Up to [`UPLOADS_PER_FRAME`] finished pictures. Never blocks.
    pub fn take(&mut self) -> Vec<Decoded> {
        let ready: Vec<Decoded> = self.done.try_iter().take(UPLOADS_PER_FRAME).collect();
        for decoded in &ready {
            self.in_flight.remove(&decoded.path);
        }
        ready
    }
}
