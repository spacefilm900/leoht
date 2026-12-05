//! Turns the thumbnail workers' answers into events, and sends what they learned to be saved.

use std::sync::mpsc::{Receiver, Sender};
use std::thread;

use leoht_library::ondemand::{ThumbOutcome, ThumbResult};
use leoht_ui_model::ErrorKind;

use crate::emitter::Emitter;
use crate::messages::Event;
use crate::query::QueryMsg;
use crate::writer::WriterMsg;

/// The event for one answer.
fn event_for(result: &ThumbResult) -> Event {
    let path = result.key.path.as_str().to_owned();
    let generation = result.generation;
    let kind = match &result.outcome {
        ThumbOutcome::Ready { file, .. } => {
            return Event::ThumbnailReady {
                path,
                edge: result.key.edge,
                generation,
                file: file.to_string(),
            };
        }
        ThumbOutcome::Damaged(damage) => ErrorKind::from_damage(damage.kind),
        ThumbOutcome::Unsupported => result
            .updated
            .as_ref()
            .and_then(|p| ErrorKind::for_format(p.format))
            .unwrap_or(ErrorKind::UnsupportedFormat),
        ThumbOutcome::NoPreview => ErrorKind::UnsupportedFormat,
        ThumbOutcome::Failed(_) => ErrorKind::Unexpected,
    };
    Event::ThumbnailPlaceholder {
        path,
        generation,
        kind,
    }
}

/// Starts the pump thread for the library opened as `epoch`. It ends when the service (and so
/// the answers channel) is gone. What the workers learn is tagged with `epoch`, so neither the
/// query thread nor the writer applies it to a library opened later.
///
/// # Errors
/// The system would not start the thread.
pub fn spawn(
    epoch: u64,
    answers: Receiver<ThumbResult>,
    emit: Emitter,
    query: Sender<QueryMsg>,
    writer: Sender<WriterMsg>,
) -> std::io::Result<()> {
    thread::Builder::new()
        .name("leoht-pump".into())
        .spawn(move || {
            for result in answers {
                if let Some(photo) = result.updated.clone() {
                    let _ = query.send(QueryMsg::Updated {
                        epoch,
                        photos: vec![photo.clone()],
                    });
                    let _ = writer.send(WriterMsg::Save {
                        epoch,
                        photos: vec![photo],
                    });
                }
                emit.emit(event_for(&result));
            }
        })
        .map(drop)
}
