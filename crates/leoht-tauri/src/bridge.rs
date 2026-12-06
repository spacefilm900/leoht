//! The glue between the backend's threads and the web view: one [`Bridge`] per window.
//!
//! The backend (`leoht-backend`, unchanged) runs its writer, query and thumbnail threads and
//! reports on a channel. A small thread here reads that channel: thumbnail news answers the
//! waiting `leoht://` requests ([`Thumbs`]); everything else goes through the [`View`], whose
//! messages go to a [`Sink`] (the web view in the app, a recorder in tests).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use leoht_backend::{Backend, Command, Event};
use leoht_ui_model::Action;

use crate::dto::{PlaceholderNews, UiEvent, placeholder_text};
use crate::thumbs::{Request, Respond, Thumbs};
use crate::view::{Out, View};

/// Where messages for the web view go.
pub trait Sink: Send + Sync {
    /// Delivers one message. Must not block for long.
    fn emit(&self, event: UiEvent);
}

struct Shared {
    backend: Backend,
    view: Mutex<Option<View>>,
    thumbs: Thumbs,
    sink: Arc<dyn Sink>,
    /// The largest opening or generation handed out so far.
    last: AtomicU64,
    /// The opening of the folder shown now. Every generation of a later opening is larger than
    /// it, and every one of an earlier opening smaller, so thumbnail news with a smaller
    /// generation belongs to a folder that was left (the same path may exist in the new one).
    opening: AtomicU64,
}

/// The backend, the view and the thumbnail requests of one window.
pub struct Bridge {
    shared: Arc<Shared>,
}

impl Bridge {
    /// Starts the backend and the thread that reads its news.
    #[must_use]
    pub fn start(sink: Arc<dyn Sink>) -> Self {
        let (backend, events) = Backend::start(Arc::new(|| {}));
        let shared = Arc::new(Shared {
            backend,
            view: Mutex::new(None),
            thumbs: Thumbs::default(),
            sink,
            last: AtomicU64::new(0),
            opening: AtomicU64::new(0),
        });
        let weak = Arc::downgrade(&shared);
        // If the thread cannot start, the window still opens but stays empty; the error goes
        // to the web view so the user is told (there is nothing else to do about it).
        let started = std::thread::Builder::new()
            .name("leoht-tauri-events".to_owned())
            .spawn(move || pump(&events, &weak));
        if started.is_err() {
            shared.sink.emit(UiEvent::Failure(
                leoht_ui_model::ErrorKind::Unexpected.into(),
            ));
        }
        Self { shared }
    }

    /// Opens `root` (a folder on disk), selecting `wanted` (library-relative) once it is found.
    pub fn open(&self, root: &str, cache_dir: Option<String>, wanted: Option<String>) {
        // The view is installed and its command sent under one lock, so two opens (the startup
        // one and the folder dialog's) reach the backend in the order they took effect here.
        // Sending does not block: the backend's command channel is unbounded.
        let mut view = self.shared.lock_view();
        let used = view.as_ref().map_or(0, View::generation);
        let opening = self.shared.last.load(Ordering::SeqCst).max(used) + 1;
        let (fresh, command) = View::open(root, cache_dir, wanted, opening);
        *view = Some(fresh);
        self.shared.last.fetch_max(opening, Ordering::SeqCst);
        self.shared.opening.store(opening, Ordering::SeqCst);
        // Requests from the folder left behind are answered "gone" here; the backend itself
        // forgets its old work when the new folder opens (asking it to cancel before anything
        // is open would be answered "no library open").
        let again = self.shared.thumbs.cancel_older_than(opening);
        debug_assert!(
            again.is_empty(),
            "no request can be newer than a new opening"
        );
        self.shared.backend.send(command);
        drop(view);
    }

    /// A web view that reloaded starts empty: tells it again what is open (nothing, if nothing).
    pub fn replay(&self) {
        let events = self.shared.lock_view().as_ref().map(View::replay);
        for event in events.into_iter().flatten() {
            self.shared.sink.emit(event);
        }
    }

    /// The user selected a folder (in the list, or a subfolder tile).
    pub fn select(&self, path: &str) {
        self.with_view(|v| v.select(path));
    }

    /// The user opened or closed a folder in the list.
    pub fn toggle(&self, path: &str) {
        self.with_view(|v| v.toggle(path));
    }

    /// A folder-list key, as a model action.
    pub fn key(&self, action: Action) {
        self.with_view(|v| v.key(action));
    }

    /// The web view wants photos `start..start + len` of the selected folder.
    pub fn rows(&self, generation: u64, start: usize, len: usize) {
        let command = self
            .shared
            .lock_view()
            .as_ref()
            .and_then(|v| v.rows(generation, start, len.min(2_000)));
        if let Some(command) = command {
            self.shared.backend.send(command);
        }
    }

    /// A `leoht://` thumbnail request.
    pub fn thumbnail(&self, request: Request, respond: Respond) {
        if let Some(command) = self.shared.thumbs.ask(request, respond) {
            self.shared.backend.send(command);
        }
    }

    /// The thumbnail requests, for the benchmark report.
    #[must_use]
    pub fn thumbs(&self) -> &Thumbs {
        &self.shared.thumbs
    }

    fn with_view(&self, change: impl FnOnce(&mut View) -> Out) {
        let out = self.shared.lock_view().as_mut().map(change);
        if let Some(out) = out {
            self.shared.apply(out);
        }
    }
}

impl Shared {
    fn lock_view(&self) -> MutexGuard<'_, Option<View>> {
        self.view.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends the commands (cancelling waiting thumbnail requests first where asked) and then
    /// delivers the messages.
    fn apply(&self, out: Out) {
        for command in out.commands {
            if let Command::CancelOlderThan { generation } = command {
                self.last.fetch_max(generation, Ordering::SeqCst);
                self.backend.send(command);
                for again in self.thumbs.cancel_older_than(generation) {
                    self.backend.send(again);
                }
            } else {
                self.backend.send(command);
            }
        }
        for event in out.ui {
            self.sink.emit(event);
        }
    }

    fn on_event(&self, event: Event) {
        let current = self.opening.load(Ordering::SeqCst);
        match event {
            Event::ThumbnailReady {
                path,
                edge,
                generation,
                file,
            } if generation > current => self.thumbs.ready(&path, edge, &file),
            Event::ThumbnailPlaceholder {
                path,
                generation,
                kind,
            } if generation > current => {
                let text = placeholder_text(kind);
                self.thumbs.placeholder(&path, text.clone());
                self.sink
                    .emit(UiEvent::Placeholder(PlaceholderNews { path, text }));
            }
            // News of a folder that was left, whatever its kind.
            Event::ThumbnailReady { .. } | Event::ThumbnailPlaceholder { .. } => {}
            other => {
                let out = self.lock_view().as_mut().map(|v| v.on_event(other));
                if let Some(out) = out {
                    self.apply(out);
                }
            }
        }
    }
}

/// Reads the backend's news until the backend stops (its channel closes) or the window goes.
fn pump(events: &Receiver<Event>, shared: &Weak<Shared>) {
    for event in events {
        let Some(shared) = shared.upgrade() else {
            break;
        };
        shared.on_event(event);
    }
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
