//! Turning the platform watcher's events into debouncer input.
//!
//! The kind of event is deliberately ignored: a create, modify, remove or
//! rename all just mean "look at this path again" (see `Library::apply_changes`).
//! That makes renames work on every platform, whether the backend reports one
//! event with two paths or two events with one each.

use std::time::Instant;

use camino::{Utf8Path, Utf8PathBuf};
use leoht_scan::CONFIG_FILE;
use notify::{Event, EventKind};

use super::debounce::Debouncer;

/// Feeds one watcher event into `debouncer`. `root` is the library root.
pub fn feed(event: &Event, root: &Utf8Path, now: Instant, debouncer: &mut Debouncer) {
    if event.need_rescan() {
        debouncer.push_rescan(now);
    }
    // Opening and closing files changes nothing.
    if matches!(event.kind, EventKind::Access(_)) {
        return;
    }
    for path in &event.paths {
        let Ok(path) = Utf8PathBuf::from_path_buf(path.clone()) else {
            continue; // not UTF-8: the walk reports these as skipped entries
        };
        let Ok(rel) = path.strip_prefix(root) else {
            continue;
        };
        if rel.as_str().is_empty() {
            // The library folder itself (its listing changed): the events for the
            // files and folders inside carry the news, and a batch holding the root
            // would swallow them. Only a vanished root needs a full reconcile.
            if !root.exists() {
                debouncer.push_rescan(now);
            }
        } else if rel == Utf8Path::new(CONFIG_FILE) {
            // New ignore patterns or format switches: everything may change.
            debouncer.request_rescan(now);
        } else {
            debouncer.push_path(now, path);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use notify::event::{AccessKind, CreateKind, ModifyKind, RenameMode};

    use super::*;
    use crate::watch::debounce::Batch;

    fn run(events: &[Event]) -> Option<Batch> {
        let mut d = Debouncer::new(Duration::ZERO, Duration::ZERO, 100);
        let now = Instant::now();
        for e in events {
            feed(e, Utf8Path::new("/lib"), now, &mut d);
        }
        d.take_ready(now)
    }

    fn event(kind: EventKind, paths: &[&str]) -> Event {
        let mut e = Event::new(kind);
        e.paths = paths.iter().map(PathBuf::from).collect();
        e
    }

    #[test]
    fn a_rename_with_two_paths_reports_both() {
        let e = event(
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
            &["/lib/a.jpg", "/lib/b.jpg"],
        );
        let Some(Batch::Paths(paths)) = run(&[e]) else {
            panic!("expected paths");
        };
        assert_eq!(paths, ["/lib/a.jpg", "/lib/b.jpg"]);
    }

    #[test]
    fn access_events_and_foreign_paths_are_ignored() {
        let open = event(EventKind::Access(AccessKind::Any), &["/lib/a.jpg"]);
        let elsewhere = event(EventKind::Create(CreateKind::File), &["/other/a.jpg"]);
        assert_eq!(run(&[open, elsewhere]), None);
    }

    #[test]
    fn a_config_change_asks_for_a_full_rescan() {
        let e = event(
            EventKind::Create(CreateKind::File),
            &["/lib/leoht-library.json"],
        );
        assert_eq!(run(&[e]), Some(Batch::Rescan));
    }

    #[test]
    fn an_event_for_the_library_folder_itself_does_not_hide_the_files_inside() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8Path::from_path(dir.path()).unwrap();
        let mut d = Debouncer::new(Duration::ZERO, Duration::ZERO, 100);
        let now = Instant::now();
        feed(
            &event(EventKind::Modify(ModifyKind::Any), &[root.as_str()]),
            root,
            now,
            &mut d,
        );
        let new = root.join("new.jpg");
        feed(
            &event(EventKind::Create(CreateKind::File), &[new.as_str()]),
            root,
            now,
            &mut d,
        );
        assert_eq!(d.take_ready(now), Some(Batch::Paths(vec![new])));
    }

    #[test]
    fn a_vanished_library_folder_asks_for_a_full_rescan() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
        drop(dir); // the folder is gone
        let mut d = Debouncer::new(Duration::from_secs(60), Duration::from_secs(60), 100);
        let now = Instant::now();
        let gone = event(
            EventKind::Remove(notify::event::RemoveKind::Folder),
            &[root.as_str()],
        );
        feed(&gone, &root, now, &mut d);
        assert_eq!(d.take_ready(now), Some(Batch::Rescan), "ready at once");
    }

    #[test]
    fn a_rescan_flag_asks_for_a_full_rescan() {
        let e = Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan);
        assert_eq!(run(&[e]), Some(Batch::Rescan));
    }
}
