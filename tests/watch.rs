//! FR-LIB-02: changes on disk appear in the catalog without a manual rescan.
//!
//! These tests run the real watcher on a real folder: they add, change, rename
//! and remove photos and assert the catalog follows within 5 seconds (the
//! requirement's bound). They also prove that a burst is debounced, that the
//! reconcile scan repairs a catalog when notifications are lost (here: polling
//! mode, which delivers none), and that watching never modifies the library
//! (FR-FND-01), also when the whole library is read-only.

mod common;

use std::fs;
use std::time::Duration;

use camino::{Utf8Path, Utf8PathBuf};
use common::session::Session;
use common::{TempLibrary, set_tree_readonly, tree_fingerprint};
use leoht_library::{Library, WatchEvent, WatchOptions};
use leoht_testkit::{LibrarySpec, generate_library};

fn has(lib: &Library, rel: &str) -> bool {
    let rel = leoht_core::RelPath::new(rel).unwrap();
    lib.catalog().photo(&rel).unwrap().is_some()
}

fn library_with(count: usize) -> TempLibrary {
    let lib = TempLibrary::new();
    generate_library(
        &lib.root.join("photos"),
        &LibrarySpec {
            count,
            photos_per_folder: 10,
            ..LibrarySpec::default()
        },
    )
    .unwrap();
    lib
}

/// Some existing JPEG in the library, as an absolute path.
fn a_jpeg(root: &Utf8Path) -> Utf8PathBuf {
    // The scratch cache is deleted when this function returns; only the photo's path is kept.
    let cache = tempfile::tempdir().unwrap();
    let cache_path = Utf8Path::from_path(cache.path()).unwrap();
    let mut lib = Library::open(root, Some(cache_path)).unwrap();
    lib.scan(|_| {}).unwrap();
    let photo = lib
        .catalog()
        .photos()
        .unwrap()
        .into_iter()
        .find(|p| p.format == leoht_core::PhotoFormat::Jpeg)
        .unwrap();
    photo.path.to_absolute(&lib.paths().root)
}

#[test]
fn added_changed_renamed_and_removed_photos_reach_the_catalog_within_5_seconds() {
    let lib = library_with(30);
    let source = a_jpeg(&lib.root);
    let session = Session::start(&lib.root, WatchOptions::default());
    let root = session.reader().paths().root.clone();

    // Added.
    let added = root.join("photos/new-arrival.jpg");
    fs::copy(&source, &added).unwrap();
    session.wait_for("added photo", |l| has(l, "photos/new-arrival.jpg"));

    // Renamed: the old name vanishes and the new one appears.
    let renamed = root.join("photos/renamed.jpg");
    fs::rename(&added, &renamed).unwrap();
    session.wait_for("renamed photo", |l| {
        has(l, "photos/renamed.jpg") && !has(l, "photos/new-arrival.jpg")
    });

    // Changed: new size, new metadata row.
    let before = session
        .reader()
        .catalog()
        .photo(&leoht_core::RelPath::new("photos/renamed.jpg").unwrap())
        .unwrap()
        .unwrap()
        .size_bytes;
    let mut bytes = fs::read(&renamed).unwrap();
    bytes.extend_from_slice(b"appended");
    fs::write(&renamed, bytes).unwrap();
    session.wait_for("changed photo", |l| {
        l.catalog()
            .photo(&leoht_core::RelPath::new("photos/renamed.jpg").unwrap())
            .unwrap()
            .is_some_and(|p| p.size_bytes != before)
    });

    // A whole folder copied in, then renamed, then removed.
    let folder = root.join("photos/trip");
    fs::create_dir_all(folder.join("day1")).unwrap();
    for n in 0..3 {
        fs::copy(&source, folder.join(format!("day1/{n}.jpg"))).unwrap();
    }
    session.wait_for("folder of photos", |l| has(l, "photos/trip/day1/2.jpg"));
    fs::rename(&folder, root.join("photos/holiday")).unwrap();
    session.wait_for("renamed folder", |l| {
        has(l, "photos/holiday/day1/0.jpg") && !has(l, "photos/trip/day1/0.jpg")
    });
    fs::remove_dir_all(root.join("photos/holiday")).unwrap();
    session.wait_for("removed folder", |l| !has(l, "photos/holiday/day1/0.jpg"));

    // Removed.
    fs::remove_file(&renamed).unwrap();
    session.wait_for("removed photo", |l| !has(l, "photos/renamed.jpg"));

    // The catalog now matches the disk exactly, and the watch never fell back to a full scan.
    let report = session.reader().verify(false).unwrap();
    assert!(report.in_sync(), "{report:?}");
    let events = session.finish();
    assert!(
        events.iter().any(|e| matches!(e, WatchEvent::Changed(_))),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, WatchEvent::Reconciled(_))),
        "changes should have arrived as events, not through a reconcile: {events:?}"
    );
}

#[test]
fn a_burst_of_new_photos_is_applied_in_a_few_batches() {
    let lib = library_with(10);
    let source = a_jpeg(&lib.root);
    let session = Session::start(&lib.root, WatchOptions::default());
    let root = session.reader().paths().root.clone();
    fs::create_dir_all(root.join("photos/burst")).unwrap();
    for n in 0..60 {
        fs::copy(&source, root.join(format!("photos/burst/{n:02}.jpg"))).unwrap();
    }
    session.wait_for("all 60 photos of the burst", |l| {
        has(l, "photos/burst/59.jpg") && has(l, "photos/burst/00.jpg")
    });
    session.wait_for("exactly 70 photos", |l| {
        l.catalog().photo_count().unwrap() == 70
    });
    let batches = session
        .finish()
        .iter()
        .filter(|e| matches!(e, WatchEvent::Changed(_)))
        .count();
    assert!(
        (1..=6).contains(&batches),
        "60 files copied in a burst should be debounced into a few batches, got {batches}"
    );
}

#[test]
fn the_reconcile_scan_repairs_the_catalog_when_notifications_are_lost() {
    // Polling mode never receives a notification: exactly the situation of
    // events dropped by a full queue or a network share. Only the reconcile
    // scan can notice the changes.
    let lib = library_with(20);
    let source = a_jpeg(&lib.root);
    let options = WatchOptions {
        use_events: false,
        reconcile_every: Some(Duration::from_millis(500)),
        ..WatchOptions::default()
    };
    let session = Session::start(&lib.root, options);
    let root = session.reader().paths().root.clone();
    fs::copy(&source, root.join("photos/missed-add.jpg")).unwrap();
    let victim = session
        .reader()
        .catalog()
        .photos()
        .unwrap()
        .into_iter()
        .find(|p| {
            p.format == leoht_core::PhotoFormat::Jpeg && p.path.as_str() != "photos/missed-add.jpg"
        })
        .unwrap();
    fs::remove_file(victim.path.to_absolute(&root)).unwrap();
    session.wait_for("reconcile finds the new file and the removal", |l| {
        has(l, "photos/missed-add.jpg") && !has(l, victim.path.as_str())
    });
    let events = session.finish();
    // A reconcile may run between the copy and the removal, so add up what all of them found.
    let (added, removed) = events
        .iter()
        .filter_map(|e| match e {
            WatchEvent::Reconciled(s) => Some((s.added, s.removed)),
            _ => None,
        })
        .fold((0, 0), |(a, r), (sa, sr)| (a + sa, r + sr));
    assert_eq!((added, removed), (1, 1), "{events:?}");
    assert!(!events.iter().any(|e| matches!(e, WatchEvent::Changed(_))));
}

#[test]
fn watching_never_modifies_the_library() {
    let lib = library_with(30);
    let source = a_jpeg(&lib.root);
    let session = Session::start(&lib.root, WatchOptions::default());
    let root = session.reader().paths().root.clone();
    // Untouched part of the library: must be identical at the end, mtimes included.
    let untouched = tree_fingerprint(&root);
    // The test's own edits happen in `incoming/`.
    fs::create_dir_all(root.join("incoming")).unwrap();
    fs::copy(&source, root.join("incoming/a.jpg")).unwrap();
    fs::copy(&source, root.join("incoming/b.jpg")).unwrap();
    fs::rename(root.join("incoming/b.jpg"), root.join("incoming/c.jpg")).unwrap();
    fs::write(root.join("incoming/notes.txt"), b"not a photo").unwrap();
    session.wait_for("incoming photos", |l| {
        has(l, "incoming/a.jpg") && has(l, "incoming/c.jpg") && !has(l, "incoming/b.jpg")
    });
    // The state right after the test's last edit; from here on only Leoht acts.
    let after_edits = tree_fingerprint(&root);
    std::thread::sleep(Duration::from_millis(800));
    session.finish();
    let end = tree_fingerprint(&root);
    assert_eq!(
        end, after_edits,
        "the watcher changed something in the library"
    );
    for (path, fp) in &untouched {
        assert_eq!(end.get(path), Some(fp), "{path} changed");
    }
    let expected: Vec<_> = untouched
        .keys()
        .map(String::as_str)
        .chain([
            "incoming",
            "incoming/a.jpg",
            "incoming/c.jpg",
            "incoming/notes.txt",
        ])
        .collect();
    // Windows paths mix `\\` and `/`; compare with `/` everywhere.
    let normalise = |p: &str| p.replace('\\', "/");
    let mut actual: Vec<_> = end.keys().map(|p| normalise(p)).collect();
    let mut expected: Vec<_> = expected.into_iter().map(normalise).collect();
    actual.sort();
    expected.sort();
    assert_eq!(
        actual, expected,
        "files appeared or vanished that the test did not cause"
    );
}

#[test]
fn a_fully_read_only_library_can_be_watched() {
    let lib = library_with(20);
    set_tree_readonly(&lib.root, true);
    let before = tree_fingerprint(&lib.root);
    let session = Session::start(&lib.root, WatchOptions::default());
    session.wait_for("initial scan on a read-only library", |l| {
        l.catalog().photo_count().unwrap() == 20
    });
    std::thread::sleep(Duration::from_millis(500));
    session.finish();
    let after = tree_fingerprint(&lib.root);
    set_tree_readonly(&lib.root, false);
    assert_eq!(before, after);
}
