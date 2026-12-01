# Phase 2 test strategy: viewer and grid UI

Status: **proposed 2026-12-01** with the Phase 2 plan, for Keith's review. Builds on `docs/spec/` (FR-BRW, FR-FND), ADR-0003
(quality standards), ADR-0010 (UI architecture) and the Phase 1 harness (`leoht-testkit`, `cargo xtask gen-library`, the `Volume`
and `Full-size` workflows). A requirement is not "done" in Phase 2 until every `Auto` line of its entry in `docs/spec/` (FR-BRW and FR-FND) is implemented by a test at one of the levels in the "Levels" table and runs in CI; each `Judge` line is answered by Keith in a trial and recorded on the trial issue, and each `usability` line by the usability review.

## The idea in one paragraph
Put as much of the UI as possible where it can be tested as plain Rust (`leoht-ui-model`), drive the rest headless with
`egui_kittest`, take a **small** number of picture snapshots on the CI Mac, count work instead of timing it wherever a
count proves the same thing, and keep wall-clock performance checks **advisory** until baselines exist (the lesson of Phase 1: single
runs on shared runners are noisy, see `perf/README.md`). Keith's eyes cover what no test can: speed feel, colour next to
Preview, and whether the folders look like Finder.

## Levels
| Level | What it checks | Tooling | Runs in | Required (`CI OK`)? |
|---|---|---|---|---|
| 1. Model unit and property tests | layout maths, selection, key table, folder-tree model and diffs, viewer state, preferences, string table | `cargo test`, `proptest`, `insta` | `leoht-ui-model`, Linux and macOS | **Yes** |
| 2. Backend integration tests | windowed queries, thumbnail service, watcher bridge, view decode, originals untouched | `cargo test` on fixture libraries and `leoht-testkit` | Linux and macOS | **Yes** |
| 3. UI interaction tests | clicks and key events produce the expected end state; accessibility tree has names and roles; keyboard-only flows | `egui_kittest::Harness` (no GPU needed) | macOS and Linux | **Yes** |
| 4. Snapshot (picture) tests | a few views at 1x and 2x, light and dark | `egui_kittest` with `wgpu` and `snapshot`, software rasteriser preferred | **macOS only** (authoritative) | **Yes, once the spike shows they are deterministic**; until then advisory |
| 5. Work-count tests | cells drawn, thumbnails requested and textures held do not grow with the library size | counters in the model and the harness | both | **Yes** |
| 6. Performance checks | frame preparation, jump, warm start, lightbox open, memory, at 1k, 10k, 100k | `criterion`, the harness, `Volume` workflow style | macOS (and Linux for memory) | **Advisory**, becoming required per row after five recorded runs (rule in `perf/README.md`) |
| 7. Judge (Keith) | speed feel, colour vs Preview, Finder match, keyboard feel, VoiceOver, "could you tell what to do?" | trial checklists | Keith's Mac | Gate Gt and Gx-ux |
| 8. Usability review (AI) | task flows and heuristics on walkthrough screenshots (FR-FND-15) | [`usability-review.md`](usability-review.md), `--walkthrough` capture | Master or another AI agent | Before each trial hand-off and at phase exit; no open blocker or major |

## 1. Model tests (the bulk of UI logic)
* **Layout:** for any width, tile size and count, columns are at least 1, rows times columns cover every item, the visible range is
  within bounds and contains the viewport, and moving the scroll anchor keeps the same photo on top (property test).
* **Selection:** scripted sequences of click, Shift-click, Command-click, select all, deselect, first and last produce the expected
  set; the count is always right; the selection is a subset of the current items; selection survives items being added or
  removed above it (kept by path).
* **Action and key table:** every action has a key or a stated reason for none; no two actions share a key in the same context; the
  shortcut sheet is **generated from the table** and a test compares them (FR-BRW-03).
* **Folder tree:** a fixture tree renders in order for each sort; empty folders are hidden; expand and collapse from the keyboard
  work; **applying a delta equals rebuilding** (property test over random add and remove sequences); a vanished selected folder moves to its nearest ancestor.
* **Viewer state:** next and previous stop at the ends; the preload set is the two neighbours each way and never includes a photo outside the list; zoom fit and 100% round-trip.
* **Preferences:** write then read gives the same state; a missing, empty or corrupted file gives defaults without panicking (FR-BRW-11).
* **Strings:** a lint-style test fails on a user-visible literal outside the string table (FR-FND-12), as the spec requires.
* **Easy to use (FR-FND-15):** the same lint rejects a listed internal term (catalog, hash, sidecar, cache, index) and a label over a stated length; every error kind in the **error table** has a title, a plain explanation and a next step; every entry in the **empty-state table** offers an action; every action has a visible route and is in the shortcut sheet; the default state has exactly one primary action; every screen state has a way back.
* **Layering (ADR-0010, from Phase 2.1):** `cargo xtask check-ui-boundary` fails if `leoht-ui-model` or any engine crate has a GUI crate anywhere in its dependency closure, or depends on `leoht-ui`. Unit tests use fake `cargo metadata` graphs: clean passes; egui two levels down, as a dev dependency, or behind a feature fails and names the path; plus a run on the real workspace in CI. The forbidden list is the visible file `xtask/gui-crates.txt`.
* **Fakes:** a `BrowseSource` fake with N synthetic photos (no files) drives everything above at 1k, 10k and 100k.

## 2. Backend integration tests
* **Windowed queries:** for random folders, sorts and windows, "the window equals the same slice of the full list" (property test); the count matches.
* **Thumbnail service:** visible requests are served before prefetch-margin requests (the margin is at most two rows ahead in the scroll direction, as in FR-BRW-02); a cancelled request is not decoded; duplicate requests decode once; peak memory stays within the
  decode budget under a burst of 2,000 requests (the Linux `/proc/self/clear_refs` and `VmHWM` technique already used in `tests/thumb_memory.rs`); hash write-back contention with a running scan loses nothing.
* **Watcher bridge:** adding, removing and renaming files and folders in a watched fixture changes the tree within **5 s** (FR-LIB-02, now seen from the UI side); a dropped event is repaired by the reconcile and produces a delta.
* **View decode:** orientation is right for all eight EXIF values; an embedded profile converts to the expected sRGB values within a stated tolerance; a truncated file gives the damaged reason, not a grey picture.
* **Originals untouched (FR-FND-01):** the existing matrix gains "open and view" (Phase 2); hash of bytes and modification time before and after; also with the originals set read-only.

## 3. UI interaction tests (`egui_kittest`)
* Drive each core flow with **key events only** and assert the end state: choose a folder, move through the tree, move through the grid, open the lightbox, step through photos, close it (FR-FND-05).
* **Accessibility tree:** every interactive control has a name and a role (FR-FND-06); egui_kittest 0.37 already fails a test when an input widget has no accessible name. The test also asserts that the focus owner is visible.
* **Reduce motion:** with the system setting on, animations are off (FR-FND-06).
* **Placeholders:** each failure kind draws its placeholder and text, never a blank tile (FR-BRW-10), including every damaged entry from the Phase 1 corpus.

## 3b. Walkthrough capture (feeds the usability review)
`leoht-ui --walkthrough <script>` plays a scripted task flow against the generated samples and writes numbered screenshots (1x and 2x, light and dark) and the event log, using the same headless renderer as the snapshot tests. It is a trial-build and test feature, off in normal builds. It is not a golden test: nothing compares the pictures; a person or an AI reviewer reads them (see [`usability-review.md`](usability-review.md)). Its output folder is a CI artifact, and a check ensures it contains no real photos.

## 4. Snapshot tests: few, small and honest
* **What:** one tile in each state (loading, thumbnail, unsupported, damaged), the folder tree with expanded and collapsed nodes, the grid at three sizes, the lightbox chrome, the properties panel,
  at **1x and 2x**, in **light and dark** (FR-BRW-02, -05, -07, -10). Fixtures are generated pictures (`leoht-testkit`); no real photo is used as a golden.
* **Where:** macOS CI only. Rendering differs between operating systems and GPUs; egui_kittest keeps per-OS thresholds and prefers a software rasteriser, so the macOS goldens are the reference. Linux runs levels 1 to 3 and the work-count tests (level 5) only.
* **Rules:** low resolution, default threshold (no raising `max_failed_pixels` beyond a handful, as the egui_kittest guidance says); a changed golden is a reviewed PR that shows the old and new image; `*.new.png` and `*.diff.png` are git-ignored; a size check keeps all goldens under 5 MB.
* **Spike question (2.0):** is a rendering identical on two runs and on two runners? If not, snapshots stay advisory and the interaction tests carry the load.

## 5. Work-count tests (required, cheap, deterministic)
The most useful proof that the grid is virtualised is a count, not a timer:
* With 1k and 100k fake photos at the same window size and scroll position, the grid **lays out the same number of cells**, **requests the same number of thumbnails**, and **holds the same number of textures** (±the margin rows). (FR-BRW-02: "only visible items are loaded (counted)".)
* The texture cache never exceeds its byte cap during a scripted 1,000-step scroll.
* At most 8 uploads happen in any one frame.
* After a jump, requests for the rows that were passed are not issued.

## 6. Performance checks and starting-point targets
Targets are **starting points** (Keith accepted the FR-FND-07 table on 2026-11-27 as such). Baselines are recorded as the median of at least five CI runs and a
check fails only when it is more than 25% and 100 ms slower than the baseline **and** slower than the slowest recorded run (the rule in `perf/README.md`). For the memory (RSS) rows the time threshold cannot apply: the check fails when RSS is more than 25% and 50 MiB above the baseline and above the highest recorded run (proposed here; needs Keith's acceptance with this plan). Rows marked *new* are proposed here and need Keith's acceptance with this plan.

| Metric | 1k | 10k | 100k | How it is measured |
|---|---|---|---|---|
| Grid frame preparation (layout and widget emission), p95 | 8 ms | 8 ms | 8 ms | harness without rendering, scripted scroll over fake photos; `criterion` for trend |
| Jump to a position, visible thumbnails drawn (cached) | 200 ms | 300 ms | 500 ms | backend plus harness, thumbnails pre-cached |
| Warm start to a browsable grid | 1 s | 1.5 s | 3 s | open a scanned library, time to first page of rows |
| Memory while browsing (RSS) | 500 MB | 800 MB | 1.5 GB | scripted session; Linux `VmHWM`; macOS via the app's `--smoke` replay under `time -l` |
| Launch to window | 2 s | | | app `--smoke` timing |
| Lightbox: next photo, preloaded | 50 ms | | | view-decode API plus upload simulation, no GPU |
| Lightbox: cold open of a 12 MP JPEG | 300 ms | | | view-decode API on `Full-size` fixtures |
| *New:* lightbox first picture (reduced) of a 24 MP JPEG, cold | 150 ms | | | same |
| *New:* folder tree built from 10,000 folders; one delta applied | 50 ms; 10 ms | | | model benchmark |
| *New:* texture memory cap | 128 MiB | | | work-count test (level 5) |

**100k without 2 GB of photos:** the grid and tree checks use a **catalog-only** synthetic library (100,000 catalog rows, and a thumbnail cache of 64 real small
thumbnails reused through the hash), so the run takes seconds and needs no photo files. It runs in the `Volume` workflow (advisory, also on a weekly schedule) and the **work-count tests at 100k are required** in `CI OK`, because they are cheap. The
full 100k column of FR-FND-07 with real files stays a Phase 6 suite (ADR-0003); Phase 2 reports the 100k grid numbers against the targets above.

**Native-UI readiness (FR-MAC-09, Phase 5b):** a test lists the public items of `leoht-ui-model` and the backend commands and events and fails if one exposes a GUI type (cheap check on the `cargo doc` JSON or a compile-only test crate with no GUI dependency that uses every public item).

## 7. What we do **not** automate, and say so
* Real GPU rendering fidelity, Retina appearance and colour on Keith's display: his trial, compared with Preview (FR-BRW-06).
* VoiceOver reading order and wording: a walk-through by Keith in 2.0 (spike) and again at the exit (FR-FND-06).
* "Does it feel fast?": answered fast, OK or slow on each trial (FR-FND-07).
* Whether a screen makes sense to a newcomer: the AI usability review is a heuristic stand-in and Keith's "could you tell what to do?" answer is the evidence (FR-FND-15).
* The real Gatekeeper dialog and a person following the README: the rehearsal records NOT TESTED or PARTIAL (ADR-0008); Keith's first launch is the evidence.

## Hostile and odd inputs (carry over from Phase 1)
Names with emoji, combining marks, right-to-left text and 400-character paths in tiles and the tree; a folder with 100,000 photos; a folder with one photo; an empty library; a library on a read-only volume; a 60,000 x 60,000 header; a truncated JPEG in the middle of a grid. Each has a test at level 2 or 3, and none may crash or block the UI thread.

## Reporting (FR-FND-13)
The Phase 2 exit report lists the number of tests per level, snapshot changes, the benchmark table above with measured baselines and a proposed recalibration, open defects, and each trial verdict, with the "what went wrong" section of the narrative.
