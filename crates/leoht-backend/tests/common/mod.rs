//! Helpers shared by the backend's end-to-end tests: a session over a real folder, real threads
//! and a real catalog.

// Test code: a failed setup step should stop the test with its message.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::assert_is_empty)]
// Each test file uses some of these helpers, not all.
#![allow(dead_code)]

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use camino::Utf8PathBuf;
use leoht_backend::{Backend, Command, Event};
use leoht_testkit::{LibrarySpec, generate_library};
use leoht_ui_model::Sort;

pub const WAIT: Duration = Duration::from_secs(60);

pub struct Session {
    pub _dirs: (tempfile::TempDir, tempfile::TempDir),
    pub root: Utf8PathBuf,
    pub cache: Utf8PathBuf,
    pub backend: Backend,
    pub events: Receiver<Event>,
    pub seen: Vec<Event>,
}

pub fn utf8(d: &tempfile::TempDir) -> Utf8PathBuf {
    Utf8PathBuf::from_path_buf(d.path().to_path_buf()).unwrap()
}

/// A session over a folder filled by `fill`, opened and fully scanned.
pub fn session(fill: impl FnOnce(&Utf8PathBuf)) -> Session {
    let (lib, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (root, cache_dir) = (utf8(&lib), utf8(&cache));
    fill(&root);
    let (backend, events) = Backend::start(Arc::new(|| {}));
    let mut s = Session {
        _dirs: (lib, cache),
        root: root.clone(),
        cache: cache_dir.clone(),
        backend,
        events,
        seen: Vec::new(),
    };
    s.backend.send(Command::Open {
        root: root.to_string(),
        cache_dir: Some(cache_dir.to_string()),
        opening: 1,
    });
    s.settle();
    s
}

impl Session {
    /// Waits for the scan to finish and for the folder list to show everything it found.
    pub fn settle(&mut self) {
        let Event::ScanFinished { photos, .. } =
            self.wait(|e| matches!(e, Event::ScanFinished { .. }))
        else {
            unreachable!()
        };
        while self.folders().iter().map(|f| f.1).sum::<u64>() != photos {
            self.wait(|e| matches!(e, Event::Folders { .. }));
        }
    }

    /// Waits for an event matching `want`, keeping every event seen on the way.
    pub fn wait(&mut self, want: impl Fn(&Event) -> bool) -> Event {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let event = self.events.recv_timeout(left).expect("an event in time");
            self.seen.push(event.clone());
            if want(&event) {
                return event;
            }
        }
    }

    pub fn folders(&mut self) -> Vec<(String, u64)> {
        let last = self.seen.iter().rev().find_map(|e| match e {
            Event::Folders { folders, .. } => Some(folders.clone()),
            _ => None,
        });
        last.unwrap_or_default()
            .into_iter()
            .map(|f| (f.path, f.photo_count))
            .collect()
    }

    pub fn rows(
        &mut self,
        folder: &str,
        sort: Sort,
        start: usize,
        len: usize,
        generation: u64,
    ) -> Vec<String> {
        self.backend.send(Command::Rows {
            folder: folder.to_owned(),
            sort,
            start,
            len,
            generation,
        });
        let Event::Rows {
            photos,
            generation: echoed,
            start: s,
            ..
        } = self.wait(|e| matches!(e, Event::Rows { generation: g, .. } if *g == generation))
        else {
            unreachable!()
        };
        assert_eq!((echoed, s), (generation, start));
        photos.into_iter().map(|p| p.path).collect()
    }
}

pub fn volume(root: &Utf8PathBuf) {
    generate_library(root, &LibrarySpec::volume(60)).unwrap();
}

pub fn first_folder(s: &mut Session) -> (String, u64) {
    s.folders()
        .into_iter()
        .find(|f| f.1 >= 5)
        .expect("a folder with photos")
}
