//! The backend end to end, with no window: opening, browsing, rescanning and stopping.

// Test code: a failed setup step should stop the test with its message.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::assert_is_empty)]

mod common;

use std::sync::Arc;

use common::*;
use leoht_backend::{Backend, Command, Event};
use leoht_testkit::{LibrarySpec, generate_library};
use leoht_ui_model::{ErrorKind, Sort, SortKey};

#[test]
fn opening_a_folder_lists_it_and_announces_folders_and_counts() {
    let mut s = session(volume);
    assert!(s.seen.iter().any(|e| matches!(e, Event::Opened { .. })));
    assert!(s.seen.iter().any(|e| matches!(e, Event::Scanning { .. })));
    let total: u64 = s.folders().iter().map(|f| f.1).sum();
    assert_eq!(total, 60);
    let (folder, count) = first_folder(&mut s);
    s.backend.send(Command::Count {
        folder: folder.clone(),
        generation: 7,
    });
    let got = s.wait(|e| matches!(e, Event::Count { .. }));
    assert_eq!(
        got,
        Event::Count {
            folder,
            generation: 7,
            count: usize::try_from(count).unwrap()
        }
    );
}

#[test]
fn a_window_of_rows_is_the_slice_of_the_whole_list_in_every_order() {
    let mut s = session(volume);
    let (folder, count) = first_folder(&mut s);
    let count = usize::try_from(count).unwrap();
    for (n, key) in SortKey::ALL.into_iter().enumerate() {
        for descending in [false, true] {
            let sort = Sort { key, descending };
            let generation = 10 + n as u64 * 2 + u64::from(descending);
            let all = s.rows(&folder, sort, 0, count, generation);
            assert_eq!(all.len(), count);
            let slice = s.rows(&folder, sort, 2, 3, generation + 100);
            assert_eq!(slice, all[2..5]);
        }
    }
}

#[test]
fn answers_echo_the_generation_that_asked() {
    let mut s = session(volume);
    let (folder, _) = first_folder(&mut s);
    for generation in [1, 2, 3] {
        s.backend.send(Command::Count {
            folder: folder.clone(),
            generation,
        });
    }
    let mut got = Vec::new();
    while got.len() < 3 {
        if let Event::Count { generation, .. } = s.wait(|e| matches!(e, Event::Count { .. })) {
            got.push(generation);
        }
    }
    assert_eq!(got, [1, 2, 3], "answers come back in the order asked");
}

#[test]
fn opening_a_folder_that_is_not_there_says_so_in_plain_terms() {
    let parent = tempfile::tempdir().unwrap();
    let missing = utf8(&parent).join("not-here");
    let (backend, events) = Backend::start(Arc::new(|| {}));
    backend.send(Command::Open {
        root: missing.to_string(),
        cache_dir: None,
        opening: 1,
    });
    let event = events.recv_timeout(WAIT).unwrap();
    assert!(
        matches!(
            event,
            Event::Failed {
                kind: ErrorKind::FolderMissing,
                ..
            }
        ),
        "{event:?}"
    );
}

#[test]
fn questions_before_a_folder_is_open_get_an_answer_not_silence() {
    let (backend, events) = Backend::start(Arc::new(|| {}));
    backend.send(Command::Count {
        folder: String::new(),
        generation: 1,
    });
    // The failure answers that question, so it carries its generation.
    assert!(matches!(
        events.recv_timeout(WAIT).unwrap(),
        Event::Failed {
            generation: Some(1),
            ..
        }
    ));
}

#[test]
fn a_rescan_notices_a_new_photo() {
    let mut s = session(volume);
    let before: u64 = s.folders().iter().map(|f| f.1).sum();
    let source = std::fs::read_dir(s.root.join("year-2000").join("folder-00000"))
        .unwrap()
        .filter_map(Result::ok)
        .find(|e| e.path().extension().is_some_and(|x| x == "jpg"))
        .unwrap()
        .path();
    std::fs::copy(
        &source,
        s.root
            .join("year-2000")
            .join("folder-00000")
            .join("NEW_PHOTO.jpg"),
    )
    .unwrap();
    s.backend.send(Command::Rescan);
    s.wait(|e| matches!(e, Event::ScanFinished { photos, .. } if *photos == before + 1));
    while s.folders().iter().map(|f| f.1).sum::<u64>() != before + 1 {
        s.wait(|e| matches!(e, Event::Folders { .. }));
    }
}

#[test]
fn sending_never_waits_for_a_scan() {
    let (lib, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    generate_library(&utf8(&lib), &LibrarySpec::volume(80)).unwrap();
    let (backend, _events) = Backend::start(Arc::new(|| {}));
    backend.send(Command::Open {
        root: utf8(&lib).to_string(),
        cache_dir: Some(utf8(&cache).to_string()),
        opening: 1,
    });
    // Sending happens on another thread, which reports when it is done; the timeout is only a
    // guard against a deadlock, not a speed measurement.
    let backend = Arc::new(backend);
    let sender = Arc::clone(&backend);
    let (done, sent) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for generation in 0..200 {
            sender.send(Command::Rows {
                folder: String::new(),
                sort: Sort::default(),
                start: 0,
                len: 50,
                generation,
            });
        }
        done.send(()).unwrap();
    });
    sent.recv_timeout(WAIT)
        .expect("every send returned while the scan was running");
}

#[test]
fn dropping_the_backend_stops_its_threads_even_in_the_middle_of_a_scan() {
    let (lib, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    generate_library(&utf8(&lib), &LibrarySpec::volume(40)).unwrap();
    let (backend, _events) = Backend::start(Arc::new(|| {}));
    backend.send(Command::Open {
        root: utf8(&lib).to_string(),
        cache_dir: Some(utf8(&cache).to_string()),
        opening: 1,
    });
    drop(backend); // must return
}

#[test]
fn the_wake_up_function_is_called_for_events() {
    let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&woken);
    let (backend, events) = Backend::start(Arc::new(move || {
        counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }));
    backend.send(Command::Count {
        folder: String::new(),
        generation: 1,
    });
    events.recv_timeout(WAIT).unwrap();
    // The event is sent first and the wake-up follows (so a woken front end always finds the
    // event waiting), so the counter may lag the event by a moment: poll for it.
    let deadline = std::time::Instant::now() + WAIT;
    while woken.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        assert!(std::time::Instant::now() < deadline, "wake-up never called");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn news_about_a_folder_carries_the_opening_it_belongs_to() {
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cache = tempfile::tempdir().unwrap();
    generate_library(&utf8(&first), &LibrarySpec::volume(40)).unwrap();
    generate_library(
        &utf8(&second).join("only-in-second"),
        &LibrarySpec::volume(5),
    )
    .unwrap();
    let (backend, events) = Backend::start(Arc::new(|| {}));
    for (opening, dir) in [(1, &first), (2, &second)] {
        backend.send(Command::Open {
            root: utf8(dir).to_string(),
            cache_dir: Some(utf8(&cache).join(opening.to_string()).to_string()),
            opening,
        });
    }
    let mut seen_second = false;
    loop {
        let event = events.recv_timeout(WAIT).expect("an event in time");
        match event {
            Event::Folders { opening, folders } if !folders.is_empty() => {
                let second_only = folders.iter().all(|f| f.path.starts_with("only-in-second"));
                assert_eq!(opening == 2, second_only, "{opening}: {folders:?}");
                seen_second |= opening == 2;
            }
            Event::ScanFinished { opening: 2, .. } if seen_second => break,
            Event::Opened { opening, .. } | Event::Scanning { opening, .. } => {
                assert!(opening == 1 || opening == 2);
            }
            _ => {}
        }
    }
}
