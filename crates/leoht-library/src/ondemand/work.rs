//! Making (or finding) one thumbnail: the work a worker does for one job.

use camino::Utf8Path;
use leoht_core::{Photo, PhotoFormat};
use leoht_thumb::cache_path;

use super::queue::Job;
use super::types::ThumbOutcome;
use crate::thumbs::{Outcome, make_one};

/// Whether a photo of this format gets a thumbnail in this version.
fn has_thumbnail(format: PhotoFormat) -> bool {
    matches!(
        format,
        PhotoFormat::Jpeg | PhotoFormat::Png | PhotoFormat::Raw
    )
}

/// Makes (or finds) one thumbnail.
pub(super) fn work(root: &Utf8Path, thumbs: &Utf8Path, job: &Job) -> (ThumbOutcome, Option<Photo>) {
    let photo = &job.photo;
    if let Some(damage) = &photo.damage {
        return (ThumbOutcome::Damaged(damage.clone()), None);
    }
    if !has_thumbnail(photo.format) {
        return (ThumbOutcome::Unsupported, None);
    }
    let (new_hash, outcome) = make_one(root, thumbs, photo, job.edge);
    let mut updated = new_hash.map(|hash| Photo {
        hash: Some(hash),
        ..photo.clone()
    });
    let hash = updated
        .as_ref()
        .and_then(|p| p.hash.clone())
        .or_else(|| photo.hash.clone());
    let result = match outcome {
        Outcome::Generated(_) | Outcome::Cached => match hash {
            Some(hash) => ThumbOutcome::Ready {
                file: cache_path(thumbs, &hash, job.edge),
                from_cache: matches!(outcome, Outcome::Cached),
            },
            None => ThumbOutcome::Failed("no_hash".to_owned()),
        },
        Outcome::NoPreview => ThumbOutcome::NoPreview,
        Outcome::Damaged(damage) => {
            updated.get_or_insert_with(|| photo.clone()).damage = Some(damage.clone());
            ThumbOutcome::Damaged(damage)
        }
        Outcome::WriteError(e) => ThumbOutcome::Failed(e),
    };
    (result, updated)
}
