//! The query thread: answers the front end's questions from its own read-only view of the
//! catalog, so it never waits for a scan or a write.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use camino::Utf8PathBuf;
use leoht_catalog::Catalog;
use leoht_core::Photo;
use leoht_library::ondemand::{Job, Priority, ThumbService};
use leoht_ui_model::{BrowseSource, ErrorKind, SourceError};

use crate::emitter::Emitter;
use crate::messages::{Command, Event, Want};
use crate::source::{CatalogSource, same_file};

/// What the query thread is told.
pub enum QueryMsg {
    /// Library `epoch` was opened: read this catalog, and use this service for thumbnails.
    Attach {
        epoch: u64,
        catalog: Utf8PathBuf,
        service: Arc<ThumbService>,
    },
    /// The open library was closed and no other could be opened: answer as if none is open.
    Detach,
    /// The catalog changed: read the photo list again and announce the folders.
    Reload,
    /// Rows the thumbnail workers of library `epoch` updated (a hash learned, a photo found
    /// damaged).
    Updated { epoch: u64, photos: Vec<Photo> },
    /// A question from the front end.
    Ask(Command),
    /// Finish.
    Stop,
}

struct Attached {
    epoch: u64,
    catalog: Catalog,
    service: Arc<ThumbService>,
    source: CatalogSource,
    /// What the workers learned that a reload may not show yet (the writer saves it a moment
    /// later); applied again after each reload while the file is unchanged.
    learned: HashMap<String, Photo>,
}

/// Applies what was learned to a freshly read list, and forgets what the list already has (it
/// was saved) or what no longer applies (the file changed or went).
fn replay(source: &mut CatalogSource, learned: &mut HashMap<String, Photo>) {
    learned.retain(|path, photo| {
        source
            .photo(path)
            .is_some_and(|row| same_file(row, photo) && row != photo)
    });
    source.update(learned.values().cloned().collect());
}

fn reload(attached: &mut Attached, emit: &Emitter) {
    match attached.catalog.photos() {
        Ok(photos) => {
            attached.source = CatalogSource::new(photos);
            replay(&mut attached.source, &mut attached.learned);
            emit.emit(Event::Folders {
                opening: attached.epoch,
                folders: attached.source.folder_stats(),
            });
        }
        Err(e) => emit.emit(Event::Failed {
            opening: attached.epoch,
            generation: None,
            kind: ErrorKind::WorkspaceUnavailable,
            detail: e.to_string(),
        }),
    }
}

/// The thread body: handle messages until told to stop.
pub fn run(messages: &Receiver<QueryMsg>, emit: &Emitter) {
    let mut attached: Option<Attached> = None;
    while let Ok(message) = messages.recv() {
        match message {
            QueryMsg::Stop => return,
            QueryMsg::Attach {
                epoch,
                catalog,
                service,
            } => match Catalog::open_read_only(&catalog) {
                Ok(catalog) => {
                    let mut next = Attached {
                        epoch,
                        catalog,
                        service,
                        source: CatalogSource::default(),
                        learned: HashMap::new(),
                    };
                    reload(&mut next, emit);
                    attached = Some(next);
                }
                // The writer has moved on to the new library: never keep answering for the old
                // one; questions now say that no library is available.
                Err(e) => {
                    attached = None;
                    emit.emit(Event::Failed {
                        opening: epoch,
                        generation: None,
                        kind: ErrorKind::WorkspaceUnavailable,
                        detail: e.to_string(),
                    });
                }
            },
            QueryMsg::Reload => {
                if let Some(a) = attached.as_mut() {
                    reload(a, emit);
                }
            }
            QueryMsg::Detach => attached = None,
            QueryMsg::Updated { epoch, photos } => {
                if let Some(a) = attached.as_mut().filter(|a| a.epoch == epoch) {
                    for photo in &photos {
                        a.learned
                            .insert(photo.path.as_str().to_owned(), photo.clone());
                    }
                    a.source.update(photos);
                }
            }
            QueryMsg::Ask(command) => answer(attached.as_ref(), command, emit),
        }
    }
}

fn failed(error: SourceError, opening: u64, generation: u64, emit: &Emitter) {
    emit.emit(Event::Failed {
        opening,
        generation: Some(generation),
        kind: error.kind,
        detail: error.detail,
    });
}

/// Answers one question. Commands meant for the writer are ignored here.
fn answer(attached: Option<&Attached>, command: Command, emit: &Emitter) {
    let Some(a) = attached else {
        // No folder is open, so no opening owns this; the generation marks it as an answer.
        emit.emit(Event::Failed {
            opening: 0,
            generation: command.generation(),
            kind: ErrorKind::Unexpected,
            detail: "no_library_open".to_owned(),
        });
        return;
    };
    match command {
        Command::Count { folder, generation } => match a.source.photo_count(&folder) {
            Ok(count) => emit.emit(Event::Count {
                folder,
                generation,
                count,
            }),
            Err(e) => failed(e, a.epoch, generation, emit),
        },
        Command::Rows {
            folder,
            sort,
            start,
            len,
            generation,
        } => match a.source.window(&folder, sort, start, len) {
            Ok(photos) => emit.emit(Event::Rows {
                folder,
                generation,
                start,
                photos,
            }),
            Err(e) => failed(e, a.epoch, generation, emit),
        },
        Command::Thumbnails {
            paths,
            edge,
            want,
            generation,
        } => {
            let priority = match want {
                Want::Visible => Priority::Visible,
                Want::Prefetch => Priority::Prefetch,
            };
            for path in paths {
                if let Some(kind) = a.source.placeholder(&path) {
                    // Nothing to render: answer at once, without bothering the workers.
                    emit.emit(Event::ThumbnailPlaceholder {
                        path,
                        generation,
                        kind,
                    });
                } else if let Some(photo) = a.source.photo(&path) {
                    a.service.request(Job {
                        photo: photo.clone(),
                        edge,
                        priority,
                        generation,
                    });
                } else {
                    emit.emit(Event::ThumbnailPlaceholder {
                        path,
                        generation,
                        kind: ErrorKind::PhotoMissing,
                    });
                }
            }
        }
        Command::CancelOlderThan { generation } => {
            let _ = a.service.cancel_older_than(generation);
        }
        Command::Open { .. } | Command::Rescan | Command::Shutdown => {}
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "test code")]
mod tests {
    use leoht_core::{ContentHash, PhotoFormat, RelPath};

    use super::*;

    fn photo(path: &str, size: u64) -> Photo {
        Photo::new(RelPath::new(path).unwrap(), PhotoFormat::Jpeg, size, 0)
    }

    fn hashed(path: &str, size: u64) -> Photo {
        let mut p = photo(path, size);
        p.hash = Some(ContentHash::from_hex(&"cd".repeat(32)).unwrap());
        p
    }

    #[test]
    fn a_reload_before_the_save_keeps_what_was_learned() {
        let mut learned = HashMap::from([("a.jpg".to_owned(), hashed("a.jpg", 1))]);
        let mut source = CatalogSource::new(vec![photo("a.jpg", 1)]);
        replay(&mut source, &mut learned);
        assert!(source.photo("a.jpg").unwrap().hash.is_some());
        assert_eq!(learned.len(), 1, "not saved yet, so still remembered");
    }

    #[test]
    fn learned_rows_are_forgotten_once_saved_or_out_of_date() {
        let mut learned = HashMap::from([
            ("saved.jpg".to_owned(), hashed("saved.jpg", 1)),
            ("changed.jpg".to_owned(), hashed("changed.jpg", 1)),
            ("gone.jpg".to_owned(), hashed("gone.jpg", 1)),
        ]);
        let mut source = CatalogSource::new(vec![hashed("saved.jpg", 1), photo("changed.jpg", 2)]);
        replay(&mut source, &mut learned);
        assert!(learned.is_empty(), "{learned:?}");
        assert_eq!(source.photo("changed.jpg").unwrap().hash, None);
    }
}
