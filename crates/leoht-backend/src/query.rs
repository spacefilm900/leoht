//! The query thread: answers the front end's questions from its own read-only view of the
//! catalog, so it never waits for a scan or a write.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use camino::Utf8PathBuf;
use leoht_catalog::Catalog;
use leoht_core::Photo;
use leoht_library::ondemand::{Job, Priority, ThumbService};
use leoht_ui_model::{BrowseSource, ErrorKind, SourceError};

use crate::emitter::Emitter;
use crate::messages::{Command, Event, Want};
use crate::source::CatalogSource;

/// What the query thread is told.
pub enum QueryMsg {
    /// A library was opened: read this catalog, and use this service for thumbnails.
    Attach {
        catalog: Utf8PathBuf,
        service: Arc<ThumbService>,
    },
    /// The catalog changed: read the photo list again and announce the folders.
    Reload,
    /// Rows the thumbnail workers updated (a hash learned, a photo found damaged).
    Updated(Vec<Photo>),
    /// A question from the front end.
    Ask(Command),
    /// Finish.
    Stop,
}

struct Attached {
    catalog: Catalog,
    service: Arc<ThumbService>,
    source: CatalogSource,
}

fn reload(attached: &mut Attached, emit: &Emitter) {
    match attached.catalog.photos() {
        Ok(photos) => {
            attached.source = CatalogSource::new(photos);
            if let Ok(folders) = attached.source.folders() {
                emit.emit(Event::Folders { folders });
            }
        }
        Err(e) => emit.emit(Event::Failed {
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
            QueryMsg::Attach { catalog, service } => match Catalog::open_read_only(&catalog) {
                Ok(catalog) => {
                    let mut next = Attached {
                        catalog,
                        service,
                        source: CatalogSource::default(),
                    };
                    reload(&mut next, emit);
                    attached = Some(next);
                }
                Err(e) => emit.emit(Event::Failed {
                    kind: ErrorKind::WorkspaceUnavailable,
                    detail: e.to_string(),
                }),
            },
            QueryMsg::Reload => {
                if let Some(a) = attached.as_mut() {
                    reload(a, emit);
                }
            }
            QueryMsg::Updated(photos) => {
                if let Some(a) = attached.as_mut() {
                    a.source.update(photos);
                }
            }
            QueryMsg::Ask(command) => answer(attached.as_ref(), command, emit),
        }
    }
}

fn failed(error: SourceError, emit: &Emitter) {
    emit.emit(Event::Failed {
        kind: error.kind,
        detail: error.detail,
    });
}

/// Answers one question. Commands meant for the writer are ignored here.
fn answer(attached: Option<&Attached>, command: Command, emit: &Emitter) {
    let Some(a) = attached else {
        emit.emit(Event::Failed {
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
            Err(e) => failed(e, emit),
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
            Err(e) => failed(e, emit),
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
