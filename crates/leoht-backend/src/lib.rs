//! The threads behind a Leoht window (ADR-0010 section 2), with no GUI in sight.
//!
//! A front end creates a [`Backend`], sends it [`Command`]s and reads [`Event`]s from a channel;
//! it never touches the catalog or a file. Sending never blocks, so the window never waits.
//!
//! * the **writer thread** owns the `Library`: it opens a folder, looks through it (scan, in
//!   committed batches, so photos can be browsed while the first scan runs), and saves what the
//!   thumbnail workers learn (a content hash, a damaged file);
//! * the **query thread** holds its own read-only view of the catalog and answers folder, count
//!   and window questions, and turns thumbnail requests into jobs for the workers;
//! * the **thumbnail workers** are `leoht_library::ondemand::ThumbService`: a priority queue,
//!   cancellable, within the decode memory budget; a small pump thread turns their answers into
//!   events.
//!
//! The front end passes a wake-up function, called after every event, which it uses to ask for a
//! repaint (the only thing a background thread may do to a window).
//!
//! This crate lives apart from the egui front end so it can be tested without a window and
//! reused by a native front end (FR-MAC-09). The messages are plain data ([`messages`]).

mod emitter;
mod errors;
pub mod messages;
mod pump;
mod query;
mod source;
mod writer;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

pub use emitter::Emitter;
pub use errors::error_kind;
pub use messages::{Command, Event, Want};
pub use source::CatalogSource;

use query::QueryMsg;
use writer::WriterMsg;

/// A running backend. Dropping it stops the threads.
pub struct Backend {
    writer: Sender<WriterMsg>,
    query: Sender<QueryMsg>,
    handles: Vec<JoinHandle<()>>,
}

/// Starts a named thread. If the system will not start one, the front end is told (there is
/// nothing else to do about it) and the backend goes on without that thread.
fn spawn_named(
    name: &str,
    emit: &Emitter,
    body: impl FnOnce(&Emitter) + Send + 'static,
) -> Option<JoinHandle<()>> {
    let own = emit.clone();
    let started = std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || body(&own));
    if let Err(e) = &started {
        emit.emit(Event::Failed {
            opening: 0,
            generation: None,
            kind: leoht_ui_model::ErrorKind::Unexpected,
            detail: format!("thread_not_started: {e}"),
        });
    }
    started.ok()
}

impl Backend {
    /// Starts the threads. Events arrive on the returned channel; `wake` is called after each one
    /// (it must be cheap and must not block).
    #[must_use]
    pub fn start(wake: Arc<dyn Fn() + Send + Sync>) -> (Self, Receiver<Event>) {
        let (events, receiver) = channel();
        let emit = Emitter::new(events, wake);
        let (writer, writer_messages) = channel();
        let (query, query_messages) = channel();
        let writer_thread = {
            let (writer, query, emit) = (writer.clone(), query.clone(), emit.clone());
            spawn_named("leoht-writer", &emit, move |emit| {
                writer::run(&writer_messages, &writer, &query, emit);
            })
        };
        let query_thread = spawn_named("leoht-query", &emit, move |emit| {
            query::run(&query_messages, emit);
        });
        (
            Self {
                writer,
                query,
                handles: vec![writer_thread, query_thread]
                    .into_iter()
                    .flatten()
                    .collect(),
            },
            receiver,
        )
    }

    /// Sends a command. Never blocks and never fails visibly: if the backend has stopped there is
    /// nothing left to do.
    pub fn send(&self, command: Command) {
        match command {
            Command::Shutdown => self.stop(),
            Command::Open { .. } | Command::Rescan => {
                if let Some(message) = Option::<WriterMsg>::from(command) {
                    let _ = self.writer.send(message);
                }
            }
            other => {
                let _ = self.query.send(QueryMsg::Ask(other));
            }
        }
    }

    fn stop(&self) {
        let _ = self.writer.send(WriterMsg::Stop);
        let _ = self.query.send(QueryMsg::Stop);
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        self.stop();
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}
