//! The bridge with the real backend on a generated library: what the web view would be sent,
//! and a thumbnail served as bytes. No window.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use camino::Utf8PathBuf;
use leoht_backend::Want;
use leoht_testkit::{LibrarySpec, generate_library};

use super::{Bridge, Sink};
use crate::dto::UiEvent;
use crate::thumbs::{Reply, Request};

const WAIT: Duration = Duration::from_secs(30);

struct Recorder(Mutex<Sender<UiEvent>>);

impl Sink for Recorder {
    fn emit(&self, event: UiEvent) {
        let _ = self.0.lock().unwrap().send(event);
    }
}

fn wait_for(events: &Receiver<UiEvent>, want: impl Fn(&UiEvent) -> bool) -> UiEvent {
    let deadline = Instant::now() + WAIT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let event = events.recv_timeout(left).expect("the event in time");
        if want(&event) {
            return event;
        }
    }
}

#[test]
fn a_generated_library_opens_shows_tiles_rows_and_serves_a_thumbnail() {
    let dir = tempfile::tempdir().unwrap();
    let root = Utf8PathBuf::from_path_buf(dir.path().join("lib")).unwrap();
    let spec = LibrarySpec {
        count: 40,
        photos_per_folder: 20,
        width: 64,
        height: 48,
        ..LibrarySpec::default()
    };
    generate_library(&root, &spec).unwrap();
    let cache = dir.path().join("cache").to_str().unwrap().to_owned();
    let (tx, events) = channel();
    let bridge = Bridge::start(Arc::new(Recorder(Mutex::new(tx))));
    bridge.open(root.as_str(), Some(cache), None);

    // The top folder has no photos of its own: it is shown as tiles.
    let UiEvent::Folder(top) = wait_for(
        &events,
        |e| matches!(e, UiEvent::Folder(f) if f.path.is_empty() && !f.subfolders.is_empty()),
    ) else {
        unreachable!()
    };
    let tile = top.subfolders[0].path.clone();
    wait_for(&events, |e| matches!(e, UiEvent::Scan(s) if s.done));

    // Go down to a folder with photos, as a click on tiles would.
    let leaf = {
        bridge.select(&tile);
        let UiEvent::Folder(f) = wait_for(
            &events,
            |e| matches!(e, UiEvent::Folder(f) if f.path == tile),
        ) else {
            unreachable!()
        };
        f.subfolders[0].path.clone()
    };
    bridge.select(&leaf);
    let UiEvent::Folder(f) = wait_for(
        &events,
        |e| matches!(e, UiEvent::Folder(f) if f.path == leaf && f.count.is_some()),
    ) else {
        unreachable!()
    };
    assert_eq!(f.count, Some(20));
    bridge.rows(f.generation, 0, 5);
    let UiEvent::Rows(rows) = wait_for(&events, |e| matches!(e, UiEvent::Rows(_))) else {
        unreachable!()
    };
    assert_eq!(rows.photos.len(), 5);

    // A thumbnail request is answered with the JPEG's bytes.
    let (tx, got) = channel();
    bridge.thumbnail(
        Request {
            path: rows.photos[0].path.clone(),
            edge: 256,
            generation: f.generation,
            want: Want::Visible,
        },
        Box::new(move |reply| {
            let _ = tx.send(reply);
        }),
    );
    match got.recv_timeout(WAIT).unwrap() {
        Reply::Image { bytes, mime } => {
            assert_eq!(mime, "image/jpeg");
            assert_eq!(&bytes[..2], [0xFF, 0xD8], "a JPEG");
        }
        other => panic!("expected a picture, got {other:?}"),
    }
}

#[test]
fn thumbnail_news_from_a_folder_that_was_left_is_ignored() {
    let (tx, events) = channel();
    let bridge = Bridge::start(Arc::new(Recorder(Mutex::new(tx))));
    // Nothing needs to open: only the routing is tested. Opening 5 is "now".
    bridge
        .shared
        .opening
        .store(5, std::sync::atomic::Ordering::SeqCst);
    let got = Arc::new(Mutex::new(Vec::new()));
    let respond = |got: &Arc<Mutex<Vec<Reply>>>| -> crate::thumbs::Respond {
        let got = Arc::clone(got);
        Box::new(move |r| got.lock().unwrap().push(r))
    };
    let request = |generation| Request {
        path: "x.jpg".to_owned(),
        edge: 256,
        generation,
        want: Want::Visible,
    };
    // Library B (opening 5) waits for x.jpg; a late answer from library A (generation 3)
    // for a photo with the same path must not complete B's request.
    let _ = bridge.shared.thumbs.ask(request(6), respond(&got));
    bridge
        .shared
        .on_event(leoht_backend::Event::ThumbnailPlaceholder {
            path: "x.jpg".to_owned(),
            generation: 3,
            kind: leoht_ui_model::ErrorKind::Unexpected,
        });
    assert!(got.lock().unwrap().is_empty());
    assert!(events.try_recv().is_err(), "and the web view hears nothing");
    // The answer for the current opening is delivered.
    bridge
        .shared
        .on_event(leoht_backend::Event::ThumbnailPlaceholder {
            path: "x.jpg".to_owned(),
            generation: 6,
            kind: leoht_ui_model::ErrorKind::Unexpected,
        });
    assert_eq!(got.lock().unwrap().len(), 1);
}
