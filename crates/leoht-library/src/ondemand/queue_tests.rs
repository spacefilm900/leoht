//! Tests for the thumbnail waiting line.

use leoht_core::{PhotoFormat, RelPath};
use proptest::prelude::*;

use super::*;

fn job(name: &str, priority: Priority, generation: u64) -> Job {
    job_at(name, 256, priority, generation)
}

fn job_at(name: &str, edge: u32, priority: Priority, generation: u64) -> Job {
    Job {
        photo: Photo::new(RelPath::new(name).unwrap(), PhotoFormat::Jpeg, 1, 0),
        edge,
        priority,
        generation,
    }
}

fn drain(queue: &mut JobQueue) -> Vec<String> {
    std::iter::from_fn(|| queue.pop())
        .map(|j| j.photo.path.as_str().to_owned())
        .collect()
}

fn sized(name: &str, size: u64, generation: u64) -> Job {
    Job {
        photo: Photo::new(RelPath::new(name).unwrap(), PhotoFormat::Jpeg, size, 0),
        edge: 256,
        priority: Priority::Visible,
        generation,
    }
}

#[test]
fn a_late_request_from_an_older_view_keeps_the_newer_snapshot() {
    let mut q = JobQueue::new(100);
    q.push(sized("a", 2, 2));
    assert!(q.push(sized("a", 1, 1)).merged);
    let job = q.pop().unwrap();
    assert_eq!((job.generation, job.photo.size_bytes), (2, 2));
}

#[test]
fn a_newer_request_brings_its_own_snapshot() {
    let mut q = JobQueue::new(100);
    q.push(sized("a", 1, 1));
    q.push(sized("a", 2, 2));
    let job = q.pop().unwrap();
    assert_eq!((job.generation, job.photo.size_bytes), (2, 2));
}

#[test]
fn a_busy_key_waits_and_the_next_job_is_served() {
    let mut q = JobQueue::new(100);
    q.push(job("a", Priority::Prefetch, 1));
    q.push(job("b", Priority::Visible, 1));
    let busy = job("b", Priority::Visible, 1).key();
    let served = q.pop_ready(|k| *k == busy).unwrap();
    assert_eq!(served.photo.path.as_str(), "a");
    assert_eq!(q.len(), 1, "b is still waiting");
    assert!(q.pop_ready(|k| *k == busy).is_none());
    assert_eq!(q.pop().unwrap().photo.path.as_str(), "b");
}

#[test]
fn visible_goes_before_prefetch_and_the_newest_goes_first() {
    let mut q = JobQueue::new(100);
    q.push(job("a", Priority::Prefetch, 1));
    q.push(job("b", Priority::Visible, 1));
    q.push(job("c", Priority::Prefetch, 1));
    q.push(job("d", Priority::Visible, 1));
    assert_eq!(drain(&mut q), ["d", "b", "c", "a"]);
}

#[test]
fn asking_again_merges_and_never_lowers_the_priority() {
    let mut q = JobQueue::new(100);
    assert!(!q.push(job("a", Priority::Visible, 1)).merged);
    q.push(job("b", Priority::Visible, 1));
    let again = q.push(job("a", Priority::Prefetch, 2));
    assert!(again.merged);
    assert_eq!(q.len(), 2);
    // `a` was asked for most recently, so it is the newest visible job.
    let first = q.pop().unwrap();
    assert_eq!(first.photo.path.as_str(), "a");
    assert_eq!(first.priority, Priority::Visible);
    assert_eq!(first.generation, 2);
}

#[test]
fn asking_again_can_raise_the_priority() {
    let mut q = JobQueue::new(100);
    q.push(job("a", Priority::Prefetch, 1));
    q.push(job("b", Priority::Visible, 1));
    q.push(job("a", Priority::Visible, 1));
    assert_eq!(drain(&mut q), ["a", "b"]);
}

#[test]
fn the_same_photo_at_two_sizes_is_two_jobs() {
    let mut q = JobQueue::new(100);
    q.push(job_at("a", 256, Priority::Visible, 1));
    q.push(job_at("a", 512, Priority::Visible, 1));
    assert_eq!(q.len(), 2);
}

#[test]
fn old_views_can_be_cancelled_in_one_call() {
    let mut q = JobQueue::new(100);
    for (name, generation) in [("a", 1), ("b", 2), ("c", 3), ("d", 3)] {
        q.push(job(name, Priority::Visible, generation));
    }
    assert_eq!(q.cancel_older_than(3), 2);
    assert_eq!(drain(&mut q), ["d", "c"]);
    assert_eq!(q.cancel_older_than(99), 0);
}

#[test]
fn one_job_can_be_cancelled_by_key() {
    let mut q = JobQueue::new(100);
    let a = job("a", Priority::Visible, 1);
    q.push(a.clone());
    assert!(q.contains(&a.key()));
    assert!(q.cancel(&a.key()));
    assert!(!q.cancel(&a.key()));
    assert!(q.is_empty());
}

#[test]
fn an_overfull_line_drops_the_least_wanted_first() {
    let mut q = JobQueue::new(3);
    q.push(job("old-prefetch", Priority::Prefetch, 1));
    q.push(job("new-prefetch", Priority::Prefetch, 1));
    q.push(job("visible", Priority::Visible, 1));
    let pushed = q.push(job("visible-2", Priority::Visible, 1));
    assert_eq!(pushed.dropped, 1);
    assert_eq!(drain(&mut q), ["visible-2", "visible", "new-prefetch"]);
}

#[test]
fn a_zero_capacity_still_holds_one_job() {
    let mut q = JobQueue::new(0);
    q.push(job("a", Priority::Visible, 1));
    q.push(job("b", Priority::Visible, 1));
    assert_eq!(drain(&mut q), ["b"]);
}

proptest! {
    /// Whatever is pushed and cancelled, the line never holds a job twice, never exceeds its
    /// cap, and serves in a non-increasing priority order.
    #[test]
    fn the_line_keeps_its_rules(ops in proptest::collection::vec((0u8..20, 0u8..2, 0u64..6, 0u8..8), 0..200), cap in 1usize..30) {
        let mut q = JobQueue::new(cap);
        for (name, pri, generation, action) in ops {
            let name = format!("p{name}");
            if action == 0 {
                q.cancel_older_than(generation);
            } else {
                let priority = if pri == 0 { Priority::Prefetch } else { Priority::Visible };
                q.push(job(&name, priority, generation));
            }
            prop_assert!(q.len() <= cap);
        }
        let mut seen = std::collections::HashSet::new();
        let mut last = Priority::Visible;
        while let Some(j) = q.pop() {
            prop_assert!(seen.insert(j.key()), "served twice");
            prop_assert!(j.priority <= last);
            last = j.priority;
        }
    }
}
