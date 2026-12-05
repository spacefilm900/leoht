//! The writer thread: the one place that owns the [`Library`] and writes the catalog.
//!
//! It opens libraries, looks through them (scan), and saves what the thumbnail workers learn.
//! Everything else reads through the query thread's own connection, so reading never waits for
//! writing.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use camino::Utf8Path;
use leoht_core::Photo;
use leoht_library::Library;
use leoht_library::ondemand::{ServiceOptions, ThumbService};
use leoht_ui_model::ErrorKind;

use crate::emitter::Emitter;
use crate::errors::error_kind;
use crate::messages::{Command, Event};
use crate::pump;
use crate::query::QueryMsg;

/// During a scan the query thread is asked to re-read at most this often, so a big first scan
/// fills the grid in steps without the reader re-reading the whole list for every batch.
const RELOAD_EVERY: Duration = Duration::from_millis(250);

/// What the writer thread is told.
pub enum WriterMsg {
    /// Open a folder and look through it.
    Open {
        root: String,
        cache_dir: Option<String>,
    },
    /// Look through the open folder again.
    Rescan,
    /// Save rows the thumbnail workers updated.
    Save(Vec<Photo>),
    /// Finish.
    Stop,
}

struct Open {
    library: Library,
    /// Kept so the workers stay alive while the library is open.
    _service: Arc<ThumbService>,
}

fn scan(open: &mut Open, query: &Sender<QueryMsg>, emit: &Emitter) {
    let mut last_reload = Instant::now();
    let result = open.library.scan(|progress| {
        emit.emit(Event::Scanning {
            found: progress.found,
            committed: progress.committed,
        });
        if last_reload.elapsed() >= RELOAD_EVERY {
            last_reload = Instant::now();
            let _ = query.send(QueryMsg::Reload);
        }
    });
    let _ = query.send(QueryMsg::Reload);
    match result {
        Ok(summary) => emit.emit(Event::ScanFinished {
            photos: open.library.catalog().photo_count().unwrap_or(0),
            damaged: summary.damaged,
        }),
        Err(e) => emit.emit(Event::Failed {
            kind: error_kind(&e),
            detail: e.to_string(),
        }),
    }
}

fn open(
    root: &str,
    cache_dir: Option<&str>,
    query: &Sender<QueryMsg>,
    writer: &Sender<WriterMsg>,
    emit: &Emitter,
) -> Option<Open> {
    let library = match Library::open(Utf8Path::new(root), cache_dir.map(Utf8Path::new)) {
        Ok(library) => library,
        Err(e) => {
            emit.emit(Event::Failed {
                kind: error_kind(&e),
                detail: e.to_string(),
            });
            return None;
        }
    };
    let (results, answers) = channel();
    // The pump emits the events (and so the wake-ups); the service's own has nothing to add.
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
    let service = match library.start_thumb_service(ServiceOptions::default(), results, wake) {
        Ok(service) => Arc::new(service),
        Err(e) => {
            emit.emit(Event::Failed {
                kind: error_kind(&e),
                detail: e.to_string(),
            });
            return None;
        }
    };
    pump::spawn(answers, emit.clone(), query.clone(), writer.clone());
    let _ = query.send(QueryMsg::Attach {
        catalog: library.paths().catalog.clone(),
        service: Arc::clone(&service),
    });
    emit.emit(Event::Opened {
        root: root.to_owned(),
    });
    Some(Open {
        library,
        _service: service,
    })
}

/// The thread body. `writer` is this thread's own sender, handed to the pump so thumbnail
/// results can come back as [`WriterMsg::Save`].
pub fn run(
    messages: &Receiver<WriterMsg>,
    writer: &Sender<WriterMsg>,
    query: &Sender<QueryMsg>,
    emit: &Emitter,
) {
    let mut current: Option<Open> = None;
    // A message read while batching saves that was not a save: handled next, never dropped.
    let mut pending: Option<WriterMsg> = None;
    loop {
        let message = match pending.take() {
            Some(message) => message,
            None => match messages.recv() {
                Ok(message) => message,
                Err(_) => return,
            },
        };
        match message {
            WriterMsg::Stop => return,
            WriterMsg::Open { root, cache_dir } => {
                drop(current.take()); // stop the old workers before starting new ones
                current = open(&root, cache_dir.as_deref(), query, writer, emit);
                if let Some(c) = current.as_mut() {
                    scan(c, query, emit);
                }
            }
            WriterMsg::Rescan => {
                if let Some(c) = current.as_mut() {
                    scan(c, query, emit);
                }
            }
            WriterMsg::Save(first) => {
                // Several answers may have arrived while the last write ran: one transaction.
                let (photos, other) = batch_saves(first, messages);
                pending = other;
                if let Some(c) = current.as_mut()
                    && let Err(e) = c.library.catalog_mut().upsert_photos(&photos)
                {
                    emit.emit(Event::Failed {
                        kind: ErrorKind::WorkspaceUnavailable,
                        detail: e.to_string(),
                    });
                }
            }
        }
    }
}

/// Gathers the saves already waiting behind `first` into one batch. The first message that is
/// not a save ends the batch and is handed back: it must still be handled (a `Stop` read here
/// and dropped would leave the thread, and whoever joins it, waiting for ever).
fn batch_saves(
    mut photos: Vec<Photo>,
    messages: &Receiver<WriterMsg>,
) -> (Vec<Photo>, Option<WriterMsg>) {
    loop {
        match messages.try_recv() {
            Ok(WriterMsg::Save(more)) => photos.extend(more),
            Ok(other) => return (photos, Some(other)),
            Err(_) => return (photos, None),
        }
    }
}

impl From<Command> for Option<WriterMsg> {
    fn from(command: Command) -> Self {
        match command {
            Command::Open { root, cache_dir } => Some(WriterMsg::Open { root, cache_dir }),
            Command::Rescan => Some(WriterMsg::Rescan),
            _ => None,
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "test code: a failed setup should stop the test"
)]
mod tests {
    use super::*;

    fn photo(path: &str) -> Photo {
        let path = leoht_core::RelPath::new(path).unwrap();
        Photo::new(path, leoht_core::PhotoFormat::Jpeg, 1, 0)
    }

    #[test]
    fn saves_are_batched_and_the_message_after_them_is_kept() {
        let (send, receive) = channel();
        send.send(WriterMsg::Save(vec![photo("b.jpg")])).unwrap();
        send.send(WriterMsg::Save(vec![photo("c.jpg")])).unwrap();
        send.send(WriterMsg::Stop).unwrap();
        send.send(WriterMsg::Save(vec![photo("d.jpg")])).unwrap();
        let (photos, other) = batch_saves(vec![photo("a.jpg")], &receive);
        assert_eq!(photos.len(), 3);
        assert!(
            matches!(other, Some(WriterMsg::Stop)),
            "Stop must not be lost"
        );
        // What came after the Stop is still waiting for its turn.
        assert!(matches!(receive.try_recv(), Ok(WriterMsg::Save(_))));
    }

    #[test]
    fn with_nothing_behind_it_a_save_is_a_batch_of_one() {
        let (_send, receive) = channel();
        let (photos, other) = batch_saves(vec![photo("a.jpg")], &receive);
        assert_eq!(photos.len(), 1);
        assert!(other.is_none());
    }
}
