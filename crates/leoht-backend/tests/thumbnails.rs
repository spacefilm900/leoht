//! The backend's thumbnail path end to end: files, placeholders, cancelling.

// Test code: a failed setup step should stop the test with its message.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::assert_is_empty)]

mod common;

use std::time::{Duration, Instant};

use common::*;
use leoht_backend::{Command, Event, Want};
use leoht_catalog::Catalog;
use leoht_testkit::corpus::write_metadata_corpus;
use leoht_ui_model::{ErrorKind, Sort};

#[test]
fn thumbnails_arrive_as_files_and_what_the_workers_learn_is_saved() {
    let mut s = session(volume);
    let (folder, _) = first_folder(&mut s);
    let paths: Vec<String> = s
        .rows(&folder, Sort::default(), 0, 4, 1)
        .into_iter()
        .filter(|p| p.to_lowercase().ends_with(".jpg"))
        .collect();
    assert!(!paths.is_empty());
    s.backend.send(Command::Thumbnails {
        paths: paths.clone(),
        edge: 128,
        want: Want::Visible,
        generation: 2,
    });
    let mut ready = Vec::new();
    while ready.len() < paths.len() {
        if let Event::ThumbnailReady {
            path,
            edge,
            generation,
            file,
        } = s.wait(|e| {
            matches!(
                e,
                Event::ThumbnailReady { .. } | Event::ThumbnailPlaceholder { .. }
            )
        }) {
            assert_eq!((edge, generation), (128, 2));
            assert!(std::path::Path::new(&file).is_file(), "{file}");
            ready.push(path);
        }
    }
    // The hashes the workers found reach the catalog through the writer, a moment later.
    let catalog_path = leoht_library::Library::open(&s.root, Some(&s.cache))
        .unwrap()
        .paths()
        .catalog
        .clone();
    let reader = Catalog::open_read_only(&catalog_path).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let hashed = reader
            .photos()
            .unwrap()
            .iter()
            .filter(|p| paths.contains(&p.path.as_str().to_owned()) && p.hash.is_some())
            .count();
        if hashed == paths.len() {
            break;
        }
        assert!(Instant::now() < deadline, "hashes were never saved");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(ready.len(), paths.len());
}

#[test]
fn damaged_and_unsupported_photos_get_placeholders_with_their_reason() {
    let mut s = session(|root| {
        write_metadata_corpus(root).unwrap();
    });
    let mut all: Vec<String> = Vec::new();
    for (folder, count) in s.folders() {
        all.extend(s.rows(
            &folder,
            Sort::default(),
            0,
            usize::try_from(count).unwrap(),
            1,
        ));
    }
    s.backend.send(Command::Thumbnails {
        paths: all.clone(),
        edge: 128,
        want: Want::Visible,
        generation: 5,
    });
    // Every photo gets exactly one final answer; count distinct paths so that a repeated event
    // could never hide a missing one, and fail with a message rather than wait for ever.
    let mut kinds = std::collections::HashMap::new();
    let mut answered = std::collections::HashSet::new();
    let deadline = Instant::now() + WAIT;
    while answered.len() < all.len() {
        assert!(
            Instant::now() < deadline,
            "no final answer for some photos: {} of {} answered",
            answered.len(),
            all.len()
        );
        match s.wait(|e| {
            matches!(
                e,
                Event::ThumbnailReady { .. } | Event::ThumbnailPlaceholder { .. }
            )
        }) {
            Event::ThumbnailReady { path, .. } => {
                assert!(answered.insert(path.clone()), "two answers for {path}");
            }
            Event::ThumbnailPlaceholder {
                path,
                kind,
                generation,
                ..
            } => {
                assert_eq!(generation, 5);
                assert!(answered.insert(path.clone()), "two answers for {path}");
                kinds.insert(path, kind);
            }
            _ => unreachable!(),
        }
    }
    let ready = answered.len() - kinds.len();
    assert!(
        ready >= 8,
        "the readable JPEGs and PNGs got thumbnails: {ready}"
    );
    let heic = kinds
        .iter()
        .filter(|(p, _)| p.to_lowercase().ends_with(".heic"))
        .collect::<Vec<_>>();
    assert!(!heic.is_empty());
    assert!(heic.iter().all(|(_, k)| **k == ErrorKind::UnsupportedHeic));
    // Every photo ends as a thumbnail or a placeholder with a reason: never silence.
    let wanted: std::collections::HashSet<String> = all.iter().cloned().collect();
    assert_eq!(answered, wanted);
}

#[test]
fn a_photo_that_is_not_in_the_list_gets_a_placeholder_not_silence() {
    let mut s = session(volume);
    s.backend.send(Command::Thumbnails {
        paths: vec!["nowhere/x.jpg".to_owned()],
        edge: 128,
        want: Want::Visible,
        generation: 1,
    });
    let got = s.wait(|e| matches!(e, Event::ThumbnailPlaceholder { .. }));
    assert!(matches!(
        got,
        Event::ThumbnailPlaceholder {
            kind: ErrorKind::PhotoMissing,
            ..
        }
    ));
}

#[test]
fn old_views_waiting_work_can_be_cancelled_and_no_stale_answer_has_a_new_generation() {
    let mut s = session(volume);
    let (folder, count) = first_folder(&mut s);
    let paths = s.rows(
        &folder,
        Sort::default(),
        0,
        usize::try_from(count).unwrap(),
        1,
    );
    s.backend.send(Command::Thumbnails {
        paths: paths.clone(),
        edge: 96,
        want: Want::Prefetch,
        generation: 1,
    });
    s.backend.send(Command::CancelOlderThan { generation: 2 });
    s.backend.send(Command::Count {
        folder,
        generation: 2,
    });
    let before = s.seen.len();
    s.wait(|e| matches!(e, Event::Count { generation: 2, .. }));
    // Anything that arrives belongs to generation 1 (work already running); nothing is
    // labelled with a generation that did not ask. That includes the answers the wait for
    // `Count` read on its way.
    let mut answers: Vec<Event> = s.seen[before..].to_vec();
    while let Ok(event) = s.events.recv_timeout(Duration::from_millis(500)) {
        answers.push(event);
    }
    for event in answers {
        if let Event::ThumbnailReady { generation, .. }
        | Event::ThumbnailPlaceholder { generation, .. } = event
        {
            assert_eq!(generation, 1);
        }
    }
}
