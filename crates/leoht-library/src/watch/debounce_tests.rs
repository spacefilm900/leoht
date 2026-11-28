//! Unit tests for the debouncer, driven with a fake clock.

use super::*;

const QUIET: Duration = Duration::from_millis(300);
const MAX: Duration = Duration::from_secs(2);

fn deb() -> (Debouncer, Instant) {
    (Debouncer::new(QUIET, MAX, 100), Instant::now())
}

fn p(s: &str) -> Utf8PathBuf {
    Utf8PathBuf::from(s)
}

#[test]
fn nothing_is_ready_when_nothing_happened() {
    let (mut d, t0) = deb();
    assert!(d.is_empty());
    assert_eq!(d.deadline(), None);
    assert_eq!(d.take_ready(t0 + MAX), None);
}

#[test]
fn a_batch_is_released_after_the_quiet_period() {
    let (mut d, t0) = deb();
    d.push_path(t0, p("/lib/a.jpg"));
    assert_eq!(d.take_ready(t0 + Duration::from_millis(299)), None);
    assert_eq!(
        d.take_ready(t0 + QUIET),
        Some(Batch::Paths(vec![p("/lib/a.jpg")]))
    );
    assert!(d.is_empty(), "taking a batch empties the debouncer");
}

#[test]
fn every_new_event_restarts_the_quiet_period() {
    let (mut d, t0) = deb();
    d.push_path(t0, p("/lib/a.jpg"));
    d.push_path(t0 + Duration::from_millis(200), p("/lib/b.jpg"));
    assert_eq!(d.take_ready(t0 + Duration::from_millis(400)), None);
    let batch = d.take_ready(t0 + Duration::from_millis(500));
    assert_eq!(
        batch,
        Some(Batch::Paths(vec![p("/lib/a.jpg"), p("/lib/b.jpg")]))
    );
}

#[test]
fn a_steady_stream_is_still_released_after_max_wait() {
    let (mut d, t0) = deb();
    // An event every 100 ms for a long copy: the quiet period never elapses.
    for i in 0..30 {
        d.push_path(t0 + Duration::from_millis(i * 100), p("/lib/a.jpg"));
    }
    assert_eq!(d.take_ready(t0 + Duration::from_millis(1_999)), None);
    assert!(matches!(
        d.take_ready(t0 + MAX),
        Some(Batch::Paths(paths)) if paths == vec![p("/lib/a.jpg")]
    ));
}

#[test]
fn the_same_path_is_reported_once() {
    let (mut d, t0) = deb();
    for _ in 0..10 {
        d.push_path(t0, p("/lib/a.jpg"));
    }
    assert_eq!(
        d.take_ready(t0 + QUIET),
        Some(Batch::Paths(vec![p("/lib/a.jpg")]))
    );
}

#[test]
fn paths_below_a_listed_folder_are_dropped_but_lookalikes_are_not() {
    let (mut d, t0) = deb();
    for path in [
        "/lib/trip",
        "/lib/trip/1.jpg",
        "/lib/trip/day2/2.jpg",
        "/lib/trip2/3.jpg", // shares a string prefix, not a folder
        "/lib/trip.jpg",
    ] {
        d.push_path(t0, p(path));
    }
    let Some(Batch::Paths(paths)) = d.take_ready(t0 + QUIET) else {
        panic!("expected paths");
    };
    assert_eq!(
        paths,
        vec![p("/lib/trip"), p("/lib/trip.jpg"), p("/lib/trip2/3.jpg")]
    );
}

#[test]
fn too_many_paths_become_a_full_rescan() {
    let mut d = Debouncer::new(QUIET, MAX, 3);
    let t0 = Instant::now();
    for i in 0..4 {
        d.push_path(t0, p(&format!("/lib/{i}.jpg")));
    }
    assert_eq!(d.take_ready(t0 + QUIET), Some(Batch::Rescan));
    // And the next batch starts clean.
    d.push_path(t0 + QUIET, p("/lib/x.jpg"));
    assert_eq!(
        d.take_ready(t0 + QUIET * 2),
        Some(Batch::Paths(vec![p("/lib/x.jpg")]))
    );
}

#[test]
fn a_rescan_request_swallows_the_paths_around_it() {
    let (mut d, t0) = deb();
    d.push_path(t0, p("/lib/a.jpg"));
    d.push_rescan(t0);
    d.push_path(t0, p("/lib/b.jpg"));
    assert_eq!(d.take_ready(t0 + QUIET), Some(Batch::Rescan));
    assert_eq!(d.take_ready(t0 + MAX * 2), None);
}

#[test]
fn lost_events_are_reconciled_at_once_but_overflow_and_config_changes_wait_for_quiet() {
    let (mut d, t0) = deb();
    d.push_path(t0, p("/lib/a.jpg"));
    d.push_rescan(t0);
    assert_eq!(
        d.take_ready(t0),
        Some(Batch::Rescan),
        "lost events: no waiting"
    );
    assert_eq!(d.take_ready(t0 + MAX), None, "and nothing is left over");

    d.request_rescan(t0);
    assert_eq!(d.take_ready(t0 + Duration::from_millis(299)), None);
    assert_eq!(d.take_ready(t0 + QUIET), Some(Batch::Rescan));

    // The urgency is forgotten once taken.
    d.push_path(t0, p("/lib/b.jpg"));
    assert_eq!(d.take_ready(t0), None);
}
