//! Tests for the on-demand thumbnail service: ordering, cancelling, merging, the cache,
//! write-back of what a worker learned, and bounded work and memory.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use camino::Utf8PathBuf;
use leoht_core::{Damage, DamageKind, Photo, PhotoFormat};
use leoht_testkit::{LibrarySpec, generate_library};
use leoht_thumb::MemoryBudget;

use super::queue::Priority;
use super::*;
use crate::Library;

const WAIT: Duration = Duration::from_secs(60);

struct Fixture {
    _dirs: (tempfile::TempDir, tempfile::TempDir),
    lib: Library,
    photos: Vec<Photo>,
}

/// A scanned library of `count` generated photos (mostly JPEG, some PNG, HEIC and RAW).
fn fixture(count: usize) -> Fixture {
    let (lib_dir, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let utf8 = |d: &tempfile::TempDir| Utf8PathBuf::from_path_buf(d.path().to_path_buf()).unwrap();
    generate_library(&utf8(&lib_dir), &LibrarySpec::volume(count)).unwrap();
    let mut lib = Library::open(&utf8(&lib_dir), Some(&utf8(&cache))).unwrap();
    lib.scan(|_| {}).unwrap();
    let photos = lib.catalog().photos().unwrap();
    Fixture {
        _dirs: (lib_dir, cache),
        lib,
        photos,
    }
}

fn jpegs(f: &Fixture, n: usize) -> Vec<Photo> {
    let list: Vec<Photo> = f
        .photos
        .iter()
        .filter(|p| p.format == PhotoFormat::Jpeg)
        .take(n)
        .cloned()
        .collect();
    assert_eq!(list.len(), n, "the fixture has enough JPEGs");
    list
}

fn start(
    f: &Fixture,
    workers: usize,
    capacity: usize,
) -> (ThumbService, Receiver<ThumbResult>, Arc<AtomicUsize>) {
    let (tx, rx) = mpsc::channel();
    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&wakes);
    let service = f
        .lib
        .start_thumb_service(
            ServiceOptions {
                workers: Some(workers),
                queue_capacity: capacity,
            },
            tx,
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .expect("the workers start");
    (service, rx, wakes)
}

fn job(photo: &Photo, priority: Priority, generation: u64) -> Job {
    Job {
        photo: photo.clone(),
        edge: 128,
        priority,
        generation,
    }
}

fn collect(rx: &Receiver<ThumbResult>, n: usize) -> Vec<ThumbResult> {
    (0..n)
        .map(|_| rx.recv_timeout(WAIT).expect("a result in time"))
        .collect()
}

#[test]
fn visible_photos_are_served_before_prefetch_and_the_newest_first() {
    let f = fixture(30);
    let p = jpegs(&f, 4);
    let (service, rx, _) = start(&f, 1, 100);
    service.pause();
    service.request(job(&p[0], Priority::Prefetch, 1));
    service.request(job(&p[1], Priority::Visible, 1));
    service.request(job(&p[2], Priority::Prefetch, 1));
    service.request(job(&p[3], Priority::Visible, 1));
    service.resume();
    let order: Vec<String> = collect(&rx, 4)
        .into_iter()
        .map(|r| r.key.path.as_str().to_owned())
        .collect();
    let want: Vec<String> = [3, 1, 2, 0]
        .iter()
        .map(|i| p[*i].path.as_str().to_owned())
        .collect();
    assert_eq!(order, want);
}

#[test]
fn a_photo_asked_for_twice_is_made_once() {
    let f = fixture(30);
    let p = jpegs(&f, 1);
    let (service, rx, _) = start(&f, 2, 100);
    service.pause();
    for generation in 1..=3 {
        service.request(job(&p[0], Priority::Visible, generation));
    }
    service.resume();
    let results = collect(&rx, 1);
    assert!(service.wait_idle(WAIT));
    assert!(rx.try_recv().is_err(), "only one answer");
    assert_eq!(
        results[0].generation, 3,
        "the newest asker is the one answered"
    );
    let stats = service.stats();
    assert_eq!((stats.requested, stats.merged, stats.rendered), (3, 2, 1));
}

#[test]
fn a_thumbnail_already_in_the_cache_is_not_rendered_again() {
    let f = fixture(30);
    let p = jpegs(&f, 1);
    let (service, rx, _) = start(&f, 1, 100);
    service.request(job(&p[0], Priority::Visible, 1));
    let first = collect(&rx, 1).remove(0);
    // The worker learned the hash; a later request carries the updated row.
    let learned = first.updated.clone().expect("hash learned on first sight");
    assert!(matches!(
        first.outcome,
        ThumbOutcome::Ready {
            from_cache: false,
            ..
        }
    ));
    service.request(job(&learned, Priority::Visible, 2));
    let second = collect(&rx, 1).remove(0);
    assert!(matches!(
        second.outcome,
        ThumbOutcome::Ready {
            from_cache: true,
            ..
        }
    ));
    assert!(second.updated.is_none(), "nothing new to save");
    let stats = service.stats();
    assert_eq!((stats.rendered, stats.cache_hits), (1, 1));
}

#[test]
fn the_result_names_a_real_thumbnail_file_and_reports_the_new_hash() {
    let f = fixture(30);
    let p = jpegs(&f, 1);
    assert!(p[0].hash.is_none());
    let (service, rx, _) = start(&f, 1, 100);
    service.request(job(&p[0], Priority::Visible, 1));
    let result = collect(&rx, 1).remove(0);
    let ThumbOutcome::Ready { file, .. } = &result.outcome else {
        panic!("expected a thumbnail, got {:?}", result.outcome);
    };
    assert!(file.is_file());
    let hash = result.updated.unwrap().hash.unwrap();
    assert_eq!(*file, f.lib.thumbnail_path(&hash, 128));
}

#[test]
fn cancelling_an_old_view_drops_its_waiting_work_only() {
    let f = fixture(40);
    let p = jpegs(&f, 7);
    let (service, rx, _) = start(&f, 1, 100);
    service.pause();
    for photo in &p[..5] {
        service.request(job(photo, Priority::Visible, 1));
    }
    for photo in &p[5..] {
        service.request(job(photo, Priority::Visible, 2));
    }
    assert_eq!(service.cancel_older_than(2), 5);
    assert_eq!(service.waiting(), 2);
    service.resume();
    let results = collect(&rx, 2);
    assert!(results.iter().all(|r| r.generation == 2));
    assert!(service.wait_idle(WAIT));
    assert!(rx.try_recv().is_err());
    assert_eq!(service.stats().cancelled, 5);
}

#[test]
fn damaged_and_unsupported_photos_get_an_answer_without_any_work() {
    let f = fixture(60);
    let mut damaged = jpegs(&f, 1).remove(0);
    damaged.damage = Some(Damage::new(DamageKind::DecodeFailed, "known"));
    let heic = f
        .photos
        .iter()
        .find(|p| p.format == PhotoFormat::Heic)
        .cloned();
    let (service, rx, _) = start(&f, 1, 100);
    service.request(job(&damaged, Priority::Visible, 1));
    let r = collect(&rx, 1).remove(0);
    assert!(matches!(r.outcome, ThumbOutcome::Damaged(_)));
    assert!(r.updated.is_none());
    if let Some(heic) = heic {
        service.request(job(&heic, Priority::Visible, 1));
        assert_eq!(collect(&rx, 1)[0].outcome, ThumbOutcome::Unsupported);
    }
    assert_eq!(service.stats().rendered, 0);
}

#[test]
fn a_photo_that_will_not_decode_is_reported_damaged_with_the_new_row() {
    let f = fixture(30);
    let mut photo = jpegs(&f, 1).remove(0);
    let file = f.lib.paths().root.join(photo.path.as_str());
    std::fs::write(&file, b"not a picture at all").unwrap();
    photo.hash = None;
    let (service, rx, _) = start(&f, 1, 100);
    service.request(job(&photo, Priority::Visible, 1));
    let r = collect(&rx, 1).remove(0);
    assert!(
        matches!(r.outcome, ThumbOutcome::Damaged(_)),
        "{:?}",
        r.outcome
    );
    assert!(
        r.updated.unwrap().damage.is_some(),
        "the owner of the catalog can record it"
    );
}

#[test]
fn every_answer_wakes_the_interface() {
    let f = fixture(30);
    let p = jpegs(&f, 3);
    let (service, rx, wakes) = start(&f, 2, 100);
    for photo in &p {
        service.request(job(photo, Priority::Visible, 1));
    }
    collect(&rx, 3);
    assert!(service.wait_idle(WAIT));
    // The wake-up follows the send, so give the last one a moment.
    for _ in 0..200 {
        if wakes.load(Ordering::SeqCst) == 3 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(wakes.load(Ordering::SeqCst), 3);
}

#[test]
fn a_burst_of_requests_stays_inside_the_worker_queue_and_memory_limits() {
    let f = fixture(120);
    let photos = jpegs(&f, 60);
    let (service, rx, _) = start(&f, 2, 10);
    service.pause();
    for (i, photo) in photos.iter().enumerate() {
        let priority = if i % 2 == 0 {
            Priority::Visible
        } else {
            Priority::Prefetch
        };
        service.request(job(photo, priority, 1));
        assert!(service.waiting() <= 10, "the line is capped");
    }
    // Paused, so nothing is running: everything still waiting will be answered once.
    let retained = service.waiting();
    service.resume();
    let budget = MemoryBudget::shared();
    let mut answered = 0;
    for _ in 0..retained {
        assert!(
            budget.in_use() <= budget.limit(),
            "decode memory stays within the budget"
        );
        rx.recv_timeout(WAIT)
            .expect("every retained job is answered");
        answered += 1;
    }
    let stats = service.stats();
    assert!(stats.max_in_flight <= 2, "{stats:?}");
    // Every request ended exactly one way.
    assert_eq!(stats.requested, photos.len());
    assert_eq!(
        answered + stats.dropped + stats.merged + stats.cancelled,
        photos.len(),
        "{stats:?}"
    );
    assert!(
        stats.dropped >= photos.len() - 10 - 2,
        "most of the burst was shed: {stats:?}"
    );
}

#[test]
fn dropping_the_service_stops_the_workers_even_with_work_waiting() {
    let f = fixture(30);
    let p = jpegs(&f, 5);
    let (service, _rx, _) = start(&f, 2, 100);
    service.pause();
    for photo in &p {
        service.request(job(photo, Priority::Visible, 1));
    }
    drop(service); // must return, not hang
}

#[test]
fn the_default_worker_count_leaves_the_interface_a_core() {
    let n = default_workers();
    assert!((1..=6).contains(&n));
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    assert!(n <= cores.max(1));
}

#[test]
fn waiting_with_the_longest_timeout_does_not_panic() {
    let f = fixture(10);
    let (service, _rx, _) = start(&f, 1, 10);
    assert!(service.wait_idle(Duration::MAX));
}

#[test]
fn a_wake_function_that_panics_does_not_stop_the_workers() {
    let f = fixture(30);
    let p = jpegs(&f, 3);
    let (tx, rx) = mpsc::channel();
    let service = f
        .lib
        .start_thumb_service(
            ServiceOptions {
                workers: Some(1),
                queue_capacity: 10,
            },
            tx,
            Arc::new(|| panic!("wake failed")),
        )
        .unwrap();
    for (i, photo) in p.iter().enumerate() {
        service.request(job(photo, Priority::Visible, i as u64 + 1));
        let result = rx.recv_timeout(WAIT).expect("the worker is still serving");
        assert_eq!(result.key.path, photo.path);
    }
}
