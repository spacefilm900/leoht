//! The connection to the backend: commands go out, events come back, and each event wakes the
//! window so it is drawn again. Dropping the link stops the backend's threads.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use eframe::egui;
use leoht_backend::{Backend, Command, Event};

/// A running backend.
pub struct Link {
    backend: Backend,
    events: Receiver<Event>,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Link").finish_non_exhaustive()
    }
}

impl Link {
    /// Starts the backend; its events ask `ctx` to draw again.
    #[must_use]
    pub fn start(ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        let (backend, events) = Backend::start(Arc::new(move || ctx.request_repaint()));
        Self { backend, events }
    }

    /// Sends commands. Never blocks.
    pub fn send(&self, commands: impl IntoIterator<Item = Command>) {
        for command in commands {
            self.backend.send(command);
        }
    }

    /// The events that have arrived since last time. Never blocks.
    #[must_use]
    pub fn drain(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }
}
