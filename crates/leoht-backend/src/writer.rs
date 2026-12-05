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
use crate::source::same_file;

/// During a scan the query thread is asked to re-read at most this often, so a big first scan
/// fills the grid in steps without the reader re-reading the whole list for every batch.
const RELOAD_EVERY: Duration = Duration::from_millis(250);

/// What the writer thread is told.
pub enum WriterMsg {
    /// Open a folder and look through it.
    Open {
        root: String,
        cache_dir: Option<String>,
        opening: u64,
    },
    /// Look through the open folder again.
    Rescan,
    /// Save rows the thumbnail workers of the library opened as `epoch` updated.
    Save { epoch: u64, photos: Vec<Photo> },
    /// Finish.
    Stop,
}

struct Open {
    /// Which opening this is (the front end's number from `Command::Open`), so late results
    /// from a library opened earlier are recognised.
    epoch: u64,
    library: Library,
    /// Kept so the workers stay alive while the library is open.
    _service: Arc<ThumbService>,
}

fn scan(open: &mut Open, query: &Sender<QueryMsg>, emit: &Emitter) {
    let mut last_reload: Option<Instant> = None;
    let result = open.library.scan(|progress| {
        emit.emit(Event::Scanning {
            opening: open.epoch,
            found: progress.found,
            committed: progress.committed,
        });
        if last_reload.is_none_or(|at| at.elapsed() >= RELOAD_EVERY) {
            last_reload = Some(Instant::now());
            let _ = query.send(QueryMsg::Reload);
        }
    });
    // The final nudge keeps the throttle too: wait out the rest of the interval if one was
    // sent just now (never more than `RELOAD_EVERY`, and not at all for a scan that sent none).
    if let Some(left) = last_reload.and_then(|at| RELOAD_EVERY.checked_sub(at.elapsed())) {
        std::thread::sleep(left);
    }
    let _ = query.send(QueryMsg::Reload);
    match result
        .map_err(|e| (error_kind(&e), e.to_string()))
        .and_then(|summary| {
            open.library
                .catalog()
                .photo_count()
                .map(|photos| (photos, summary.damaged))
                .map_err(|e| (ErrorKind::WorkspaceUnavailable, e.to_string()))
        }) {
        Ok((photos, damaged)) => emit.emit(Event::ScanFinished {
            opening: open.epoch,
            photos,
            damaged,
        }),
        Err((kind, detail)) => emit.emit(Event::Failed {
            opening: open.epoch,
            generation: None,
            kind,
            detail,
        }),
    }
}

fn open(
    epoch: u64,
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
                opening: epoch,
                generation: None,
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
                opening: epoch,
                generation: None,
                kind: error_kind(&e),
                detail: e.to_string(),
            });
            return None;
        }
    };
    if let Err(e) = pump::spawn(epoch, answers, emit.clone(), query.clone(), writer.clone()) {
        // Without the pump no thumbnail would ever arrive: report it, and stop the new
        // workers (dropping the service) instead of announcing a working folder.
        emit.emit(Event::Failed {
            opening: epoch,
            generation: None,
            kind: ErrorKind::Unexpected,
            detail: format!("thread_not_started: {e}"),
        });
        return None;
    }
    let _ = query.send(QueryMsg::Attach {
        epoch,
        catalog: library.paths().catalog.clone(),
        service: Arc::clone(&service),
    });
    emit.emit(Event::Opened {
        opening: epoch,
        root: root.to_owned(),
    });
    Some(Open {
        epoch,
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
            WriterMsg::Open {
                root,
                cache_dir,
                opening,
            } => {
                drop(current.take()); // stop the old workers before starting new ones
                current = open(opening, &root, cache_dir.as_deref(), query, writer, emit);
                match current.as_mut() {
                    Some(c) => scan(c, query, emit),
                    // The old library is closed here, so the query thread lets it go too: both
                    // threads agree that nothing is open, and questions say so.
                    None => {
                        let _ = query.send(QueryMsg::Detach);
                    }
                }
            }
            WriterMsg::Rescan => {
                if let Some(c) = current.as_mut() {
                    scan(c, query, emit);
                }
            }
            WriterMsg::Save {
                epoch: from,
                photos: first,
            } => {
                let Some(c) = current.as_mut().filter(|c| c.epoch == from) else {
                    continue; // learned in a library that is no longer open
                };
                // Several answers may have arrived while the last write ran: one transaction.
                let (photos, other) = batch_saves(c.epoch, first, messages);
                pending = other;
                let saved = still_current(c.library.catalog(), photos)
                    .and_then(|photos| c.library.catalog_mut().upsert_photos(&photos));
                if let Err(e) = saved {
                    emit.emit(Event::Failed {
                        opening: c.epoch,
                        generation: None,
                        kind: ErrorKind::WorkspaceUnavailable,
                        detail: e.to_string(),
                    });
                }
            }
        }
    }
}

/// The learned rows that may be saved: those whose file is still in the catalog in the same
/// state (size and modification time) as when the worker read it. A row for a file that has
/// changed or gone since is dropped, never written back or re-inserted.
fn still_current(
    catalog: &leoht_catalog::Catalog,
    photos: Vec<Photo>,
) -> Result<Vec<Photo>, leoht_catalog::CatalogError> {
    let mut kept = Vec::with_capacity(photos.len());
    for photo in photos {
        if catalog
            .photo(&photo.path)?
            .is_some_and(|row| same_file(&row, &photo))
        {
            kept.push(photo);
        }
    }
    Ok(kept)
}

/// Gathers the saves for library `epoch` already waiting behind `first` into one batch; saves
/// for another library are dropped. The first message that is not a save ends the batch and is
/// handed back: it must still be handled (a `Stop` read here and dropped would leave the
/// thread, and whoever joins it, waiting for ever).
fn batch_saves(
    epoch: u64,
    mut photos: Vec<Photo>,
    messages: &Receiver<WriterMsg>,
) -> (Vec<Photo>, Option<WriterMsg>) {
    loop {
        match messages.try_recv() {
            Ok(WriterMsg::Save {
                epoch: from,
                photos: more,
            }) => {
                if from == epoch {
                    photos.extend(more);
                }
            }
            Ok(other) => return (photos, Some(other)),
            Err(_) => return (photos, None),
        }
    }
}

impl From<Command> for Option<WriterMsg> {
    fn from(command: Command) -> Self {
        match command {
            Command::Open {
                root,
                cache_dir,
                opening,
            } => Some(WriterMsg::Open {
                root,
                cache_dir,
                opening,
            }),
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

    fn save(epoch: u64, path: &str) -> WriterMsg {
        WriterMsg::Save {
            epoch,
            photos: vec![photo(path)],
        }
    }

    #[test]
    fn saves_from_another_library_are_left_out_of_the_batch() {
        let (send, receive) = channel();
        send.send(save(1, "old.jpg")).unwrap();
        send.send(save(2, "b.jpg")).unwrap();
        let (photos, other) = batch_saves(2, vec![photo("a.jpg")], &receive);
        let names: Vec<&str> = photos.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(names, ["a.jpg", "b.jpg"]);
        assert!(other.is_none());
    }

    #[test]
    fn only_learned_rows_for_unchanged_files_that_still_exist_are_saved() {
        let mut catalog = leoht_catalog::Catalog::open_in_memory().unwrap();
        let mut grown = photo("grown.jpg");
        grown.size_bytes = 9;
        catalog.upsert_photos(&[photo("same.jpg"), grown]).unwrap();
        let learned = vec![photo("same.jpg"), photo("grown.jpg"), photo("gone.jpg")];
        let kept = still_current(&catalog, learned).unwrap();
        let names: Vec<&str> = kept.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(names, ["same.jpg"]);
    }

    #[test]
    fn saves_are_batched_and_the_message_after_them_is_kept() {
        let (send, receive) = channel();
        send.send(save(1, "b.jpg")).unwrap();
        send.send(save(1, "c.jpg")).unwrap();
        send.send(WriterMsg::Stop).unwrap();
        send.send(save(1, "d.jpg")).unwrap();
        let (photos, other) = batch_saves(1, vec![photo("a.jpg")], &receive);
        assert_eq!(photos.len(), 3);
        assert!(
            matches!(other, Some(WriterMsg::Stop)),
            "Stop must not be lost"
        );
        // What came after the Stop is still waiting for its turn.
        assert!(matches!(receive.try_recv(), Ok(WriterMsg::Save { .. })));
    }

    #[test]
    fn with_nothing_behind_it_a_save_is_a_batch_of_one() {
        let (_send, receive) = channel();
        let (photos, other) = batch_saves(1, vec![photo("a.jpg")], &receive);
        assert_eq!(photos.len(), 1);
        assert!(other.is_none());
    }
}
