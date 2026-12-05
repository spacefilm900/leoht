//! How threads tell the front end something: send the event, then wake it.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::messages::Event;

/// Sends events to the front end and calls its wake-up function after each (a UI uses it to
/// ask for a repaint; it must be cheap and must not block).
#[derive(Clone)]
pub struct Emitter {
    events: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Emitter {
    /// An emitter for `events` that calls `wake` after every event.
    #[must_use]
    pub fn new(events: Sender<Event>, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { events, wake }
    }

    /// Sends one event. If the front end has gone away there is no one to tell, so it is dropped.
    pub fn emit(&self, event: Event) {
        if self.events.send(event).is_ok() {
            (self.wake)();
        }
    }
}
