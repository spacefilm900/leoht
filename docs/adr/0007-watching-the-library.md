# ADR-0007: Watching the library for changes (Phase 1)

* Status: Proposed (needs Keith's approval; the code is in PR "Folder watching")
* Date: 2026-11-28
* Deciders: Keith Haviland (owner), Leoht Master (coordinator)

## Context and problem statement
FR-LIB-02: added, changed, removed and renamed photos must reach the catalog within 5 seconds without a manual rescan, with a
periodic reconcile as a safety net because events can be missed. ADR-0006 fixed how a scan decides what changed; this ADR
fixes how the watcher decides *when* and *what* to look at. The platform watchers (`FSEvents` on macOS, inotify on Linux, via
the `notify` crate that Phase 0 already put behind `leoht-scan`'s `watch` feature) report paths, not meaning, in
platform-specific shapes (a rename is one event with two paths on some systems and two events on others).

## Decision drivers
* FR-LIB-02's 5-second bound, and no wasted work during a big copy.
* A missed or dropped event must never leave the catalog wrong for long.
* FR-FND-01: watching only reads; the cache stays outside the library.
* Works the same on macOS and Linux; small files (ADR-0003).

## Considered options
1. Trust the event kinds (create, modify, remove, rename) and patch the catalog from them.
2. Treat every event as "this path changed, look at it again", debounce, and update from what is on disk now, plus a
   periodic full incremental scan. **(chosen)**
3. Poll with full scans only.

## Decision
### Key decisions
* **Paths, not event kinds.** Any create, modify, remove or rename event just marks its paths dirty; access events are
  ignored. When the batch is applied, each path is inspected as it is now: a folder is re-walked (new, changed and vanished
  files below it are reconciled with the catalog rows under it), a file is probed if new or changed (same size and
  modification time rule as ADR-0006), and a path that no longer exists drops its row and every row below it. A rename is
  simply both of its paths, so it works whichever way the platform reports it. A moved photo is a removal plus an addition
  (the row is keyed by path); the content-hash keyed thumbnail is reused once the hash is known.
* **Debounce.** Paths are held until 300 ms pass without news, or 2 s at most while changes keep arriving (so a long copy
  shows up progressively). The same path is reported once; paths below a listed folder are dropped. More than 2000 distinct
  paths turn the batch into a full incremental scan, which is cheaper at that size.
* **Safety net.** A full incremental scan runs every 60 s (configurable), immediately when the platform reports lost events
  (`need_rescan`) or an error, and after a quiet period when `leoht-library.json` changes (ignore rules or format switches may
  have changed everything; an editor saves a config in several writes, so that one waits like any other burst). A rescan only
  stats unchanged files, so it is cheap (about 100 ms at 10k photos, see the Phase 1 numbers).
* **Edge cases (found in review).** An event for the library folder itself is dropped (the events for the files inside carry
  the news, and a batch holding the root would swallow them); only a vanished root asks for a full reconcile. Nothing below a
  symbolic link is part of the library, so `apply_changes` and `PathFilter::stat_photo` refuse paths whose parent folders
  include a link, exactly as the walk does. A folder that disappears while it is being re-walked is treated as a removed
  path, not as an error that would stop the watch.
* **Order.** The watcher starts before the initial scan, so a change made during the scan is not lost; applying a path twice
  is harmless.
* **Polling mode.** `use_events: false` (`leoht watch --poll`) skips the platform watcher and relies on the periodic scan
  alone, for volumes that deliver no events (some network shares). It is also how the tests prove the safety net repairs
  a catalog that received no notifications at all.
* **Same rules as the scan.** Hidden and ignored paths (and anything below them), symbolic links, switched-off formats and
  non-photo files are skipped by the same rules as the full walk (`PathFilter` in `leoht-scan` applies them to single paths).
* **Read-only.** The watcher opens no file for writing in the library; tests compare the whole tree before and after, also on
  a read-only library.

## Consequences
* Good: bounded work per change; one code path (look at the path now) for all platforms; the safety net bounds how long any
  missed event can matter.
* Bad / costs: a very large folder move is processed as removals plus additions (re-probing the moved files, no rename
  tracking); a held-back batch means up to 2.3 s before a change appears; an event storm in a huge library falls back to a
  full scan.
* Follow-ups: rename tracking by content hash (Phase 4 albums/tags will want stable identity, ADR-0001 follow-up); report
  changed file names (not just counts) from `leoht watch`; use the watcher from the Phase 2 UI.
