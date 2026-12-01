# ADR-0010: UI architecture for the viewer and grid (Phase 2)

* Status: **Proposed** (needs Keith's approval, gate Gx-arch)
* Date: 2026-12-01
* Deciders: Keith Haviland (owner), Leoht Master (coordinator)

## Context and problem statement
Phase 2 adds the first graphical front end: a folder tree that mirrors the disk, a thumbnail grid that stays smooth on
10,000 photos and further, a lightbox, and keyboard navigation (FR-BRW-01 to -11, FR-FND-05 to -07, -12). The plan fixed
egui for Phases 1 and 2 (`LEOHT_PLAN.md`) and ADR-0001 fixed that `leoht-core` stays UI-agnostic. What is still open is how
the UI talks to a catalog and thumbnail engine that today expects one owner (`Library` takes `&mut self`, SQLite
connections are not shared between threads), how a grid shows only what is visible, how the tree follows the watcher, and
how all of it is tested without a person looking at it.

What exists today, which this ADR builds on: `Library::open`, `scan`, `watch` (blocks the calling thread and reports
summaries), `make_thumbnails` (a batch job), `Catalog::photos()` (the whole list), `folder_counts()`, a hash-keyed
thumbnail cache outside the library (ADR-0006), a decode `MemoryBudget` (ADR-0009), and a catalog in WAL mode so a reader
can run while a writer writes. What does not exist: queries for a window of photos, a per-photo on-demand thumbnail call,
a report of *which folders* a watcher batch changed, and a decode for viewing (not thumbnailing).

## Decision drivers
* Every FR-FND-07 row that touches the UI: frame preparation 8 ms, jump to a position 200/300/500 ms (1k/10k/100k), warm
  start 1 s / 1.5 s / 3 s, lightbox next image 50 ms, memory 500 MB / 800 MB / 1.5 GB.
* The UI thread must never wait for SQLite, the disk or a decoder.
* Most of the UI logic (layout, selection, keys, tree, viewer state) must be testable as plain Rust, with no window and no GPU.
* Originals are never written (FR-FND-01); the UI adds no hidden data (FR-FND-04): view state lives in an app preferences file.
* Trials T1 to T10 (ADR-0008), unsigned build for Keith only, macOS 15+ on Apple Silicon (FR-FND-11).
* A later toolkit change (Tauri, SwiftUI over FFI) must not mean rewriting the logic (ADR-0001, FR-FND-06 reassessment in Phase 5).
* Clean-room: behaviour from our requirements only (`CLEAN_ROOM.md`).

## Considered options
1. **egui and eframe, with the logic in a toolkit-free crate. (chosen for Phase 2)**
2. egui with the logic written inside the egui code (fastest first week, untestable and locked in).
3. Tauri (web front end) now: richer look, but a second language and a bridge before the engine API has settled.
4. SwiftUI over FFI now: most native, but unverified licence and tooling terms (Appendix A.2), a Swift toolchain in CI, and slower agent iteration.

Not evaluated in depth: other Rust toolkits (iced, Slint and so on). The plan already chose egui for Phases 1 and 2, and
FR-FND-06 makes Phase 5 the point to reassess; the model split below is what keeps that reassessment cheap.

## Decision
### 1. Crates
* **`leoht-ui-model`** (new, no GUI dependency, no unsafe): everything that decides what the UI shows: the folder-tree model
  and its diffs, grid layout arithmetic (columns, rows, visible range, scroll anchor), selection, the action and key table,
  viewer state (current photo, zoom, preload set), preferences (de)serialisation, the string table (FR-FND-12) and the
  `BrowseSource` trait the UI reads photos through. All of it is unit-tested.
* **`leoht-ui`** (new, `eframe` and `egui`): only drawing and input. A thin layer that turns the model into widgets and key
  events into model actions, plus the backend glue below. The app binary is `leoht-ui`.
* **Engine additions stay in the engine crates**, so the CLI and tests use them too (FR-FND-09): windowed queries in
  `leoht-catalog`, the on-demand thumbnail service and the watcher bridge in `leoht-library`, the view decode in `leoht-thumb`.
* **Layering is checked:** engine crates never depend on `leoht-ui*`; `leoht-ui-model` never depends on egui; an `xtask`
  check reads `cargo metadata` and fails otherwise. The trial is a `trial` cargo feature on `leoht-ui`, off in normal builds (T10).
* **Rust version:** eframe 0.37 and egui_kittest 0.37 need Rust 1.95 (`rfd` 0.18 needs 1.92), above the workspace MSRV of 1.91.
  `leoht-ui` therefore sets its own `rust-version = "1.95"`; the engine crates keep 1.91. The pinned toolchain (1.100.0) is unaffected.

### 2. Threads and messages (UI never blocks)
* **UI thread:** egui, the model, textures. It owns no SQLite connection and does no file I/O.
* **Backend, one place that owns the library:** a writer thread owns the `Library` and runs the scan and the watcher
  (`Library::watch`, which already blocks and reports). A **query thread** owns a separate read-only catalog connection
  (WAL lets it read while the writer writes) and answers tree and window queries. Content hashes found by the thumbnail
  workers are written back through short write connections with a busy timeout, which SQLite serialises; contention is measured (see the test strategy).
* **Thumbnail workers:** a small pool (cores minus two, at most 6, so the UI keeps a core) draws from a **priority queue**: visible
  cells first, newest request first (scrolling away abandons old work), then a margin of a few rows ahead in the scroll direction. A request is
  de-duplicated by (content hash or path, edge) and carries a generation number. Decoding goes through the existing
  `MemoryBudget`, so the UI cannot exceed the decode budget however fast the scrollbar is dragged.
* **View workers (lightbox):** one or two threads with priority over thumbnails; they decode the open photo and preload its neighbours.
* **Messages, not shared state:** the UI sends `Command`s (open library, show folder, set sort, visible range, open photo,
  cancel) and receives `Event`s (tree changed, count changed, rows ready, thumbnail ready, view image ready, scan progress,
  error) over `std::sync::mpsc` channels. Workers hold an `egui::Context` clone only to call `request_repaint()`. No lock is
  held across a frame. Every folder or sort change bumps a generation number; replies with an older generation are dropped.
* **Per-frame limits:** at most a fixed number of texture uploads per frame (starting point: 8) so a burst of finished thumbnails cannot blow the 8 ms budget.

### 3. Virtualised grid
* The model computes the layout from the available width, the tile size and the item count: `rows = ceil(n / columns)`, a fixed row height, so the
  scroll height is known without looking at any item. egui's viewport scroll area draws only the rows inside the viewport plus a margin.
  Work per frame depends on the screen, not on the library size; a test counts cells drawn and requests made at 1k and 100k and requires the same numbers.
* **Sparse page cache:** the grid holds `total_count` and pages of 256 rows fetched on demand from the query thread, keyed by (query generation, page). Pages
  far from the viewport are dropped. A page not yet loaded draws as an empty tile, never blocks.
* **Scroll anchor:** the grid remembers the *path* of the photo at the top, not its index, so when the watcher adds or removes
  photos above it the view does not jump. Selection is also kept by path.
* **Fast scrolling:** while the scroll offset changes faster than a threshold (a drag of the scrollbar), thumbnails are drawn only if already in memory; requests are issued once the speed drops (about 50 ms). A jump therefore costs the visible cells only.
* **Limit stated:** positions are `f32` in egui, exact to about 16 million pixels; at 100k photos and 3 columns that is about 6.6 million, fine. Beyond roughly a million photos the grid would need chunked scroll coordinates. Out of scope until Phase 6.

### 4. Thumbnail cache and textures
* **On disk:** the existing cache (ADR-0006), keyed by content hash and edge. Two tiers are used: 256 px (default) and 512 px (generated only when a tile is larger than 128 points on a 2x screen), because a 256 px picture
  drawn 256 points wide on a Retina screen would be soft. The cache path already includes the edge.
* **First sight of a photo:** today the hash is computed before the cache is looked up, which means reading every visible
  file once. For full-size originals on a slow drive that is the dominant cost. The spike measures it; if it is too slow the service reads the file once and
  hashes it while the decoder streams it, and stores the hash so that every later look-up is free (no second read).
* **In memory:** decoded RGBA thumbnails become egui textures in an **LRU capped by bytes** (starting point 128 MiB, about 700 tiles at 256 px), not by count. Textures
  outside the viewport and margin are the first to go. The cap is part of the memory budget in FR-FND-07 and is tested.
* **Placeholders:** a tile is one of: loading, thumbnail, unsupported (with the format), damaged (with the reason from FR-LIB-10), or unreadable. Never blank (FR-BRW-10).

### 5. Folder tree mirrors the disk, and follows the watcher
* The tree is built from the catalog (`folder_counts` plus ancestors), with recursive counts, so it shows the folders the library
  knows, hides folders with no photos (FR-BRW-01), and sorts by name, date or size (aggregates come from one grouped query).
* **Changes:** the watcher bridge reports the *set of folders* each applied batch touched (new in `leoht-library`; today it reports counts only). The backend recomputes counts for those
  folders, diffs against the previous tree and sends a **tree delta**. The UI applies the delta in place, so expansion, selection
  and scroll are kept; a property test requires "apply delta" to equal "rebuild". A folder that disappears while selected moves the selection to its nearest surviving ancestor with a visible notice.
* **Renames:** a renamed folder arrives as one removal and one addition (rows are keyed by path, ADR-0007); its expansion state is not carried over. Documented, not hidden.
* **Browse while indexing (FR-LIB-09):** a library that was scanned before opens from the catalog at once; the backend rescans in the background and sends deltas. A first scan sends a delta per committed batch (500 photos), so the tree and grid fill in as photos are found, with a progress indicator.

### 6. Lightbox
* **First paint fast, then sharp:** a JPEG is first decoded reduced (the Phase 1 decoder; it took about 0.1 s of CPU per 24 MP photo at 1/8 size, and the 1/4 size the viewer needs is to be measured) and shown at once, then the full-size decode replaces it. Next and
  previous photos (two each way) are preloaded by the view workers, within the shared `MemoryBudget`.
* **Big photos:** a 24 MP picture is 96 MB as RGBA and exceeds some GPUs' texture limit, so the viewer uploads **tiles** (for example 2048 px squares) and draws the visible ones; a small LRU keeps the current and neighbouring photos only.
* **Never writes:** viewing creates no sidecar (FR-BRW-04); the FR-FND-01 hash matrix gains "open and view" in this phase.
* **RAW:** the embedded preview is shown (full RAW decode is FR-ENG-10, Phase 3); HEIC follows the trial rule (below).

### 7. Colour on screen (FR-BRW-06)
egui draws sRGB values. The viewer converts a photo from its embedded profile (or sRGB if untagged) to sRGB with a pure-Rust colour library (candidate: `moxcms`; `lcms2` as fallback) before upload. Wide-gamut photos are
therefore shown clipped to sRGB for now; true wide-gamut output (a Display P3 surface) is deferred.
**Unverified, to be settled by the spike:** third-party reports say eframe's wgpu surface on macOS left the layer's colour space unset in wgpu 30.0.1, so sRGB content looked too vivid on Display P3 screens, and that wgpu 30.0.2 (released 2026-11-12) sets sRGB
explicitly (see Sources). eframe 0.37 asks for `wgpu ^30.0`, so a lockfile update may be enough. If it is not, the fallback is a small, reviewed exception to `unsafe_code = "forbid"` in one file, which would need Keith's approval; we do not add it silently.

### 8. Keyboard, actions and accessibility
* **One action table** in `leoht-ui-model` lists every action with its name, default key, menu text and accessible description. Key handling, the
  shortcut sheet (FR-BRW-03) and the accessibility labels are all generated from it, so they cannot drift. Mac conventions: Command-click, Shift-click, arrows, Space, Return, Escape.
* **Focus:** exactly one focus owner (tree, grid, lightbox, panel) is held in the model, drawn with a visible ring; Tab moves between owners; no trap (FR-FND-05).
* **Accessibility:** egui exposes an AccessKit tree and eframe enables it by default; egui_kittest 0.37 already fails a test when an input widget has no accessible name. How far VoiceOver gets with a custom virtual grid is **unverified**; spike 2.0 reports it and Phase 5 reassesses the toolkit (FR-FND-06).
* **Strings:** all user-visible text is in the model's string table; a lint-style test fails on literals elsewhere (FR-FND-12).

### 9. State and preferences
Last folder, scroll anchor (a path), tile size, panel state and sort order are written to a small `preferences.json` in the platform's application-support folder
(**in the trial: the `data/` folder next to the app**, so deleting the trial folder removes everything, T9). Deleting it gives defaults (FR-BRW-11). Preferences never go in the library folder. Writes are atomic (temp file and rename).

### 10. Trial builds (extends ADR-0008, which covers command-line trials only)
* The trial is `leoht-trial-macos-arm64.zip` holding `Leoht.app` (arm64 only, minimum system 15.0), `samples/` (generated JPEG and PNG, two damaged on purpose) and a short README; one folder to get, one folder to delete.
* **Unsigned build with a one-line step, for Keith's trials only:** `xattr -dr com.apple.quarantine ~/Downloads/leoht-trial && open ~/Downloads/leoht-trial/Leoht.app`.
  The build is ad-hoc signed (an Apple Silicon requirement that needs no developer account; **unverified** until the rehearsal checks it). Developer ID signing and notarisation stay required before anyone else tries it.
* **Reading Keith's own folder:** the app opens photos read-only and writes nothing beside them. It records size and modification time of every file in the chosen folder when it
  opens it and compares them when it quits, and the "Copy trial details" menu item (T7) includes that result. The samples additionally get the full byte-hash check in CI (T5).
* **HEIC:** trial builds exclude HEIC decoding (SQ-1, ADR-0004), so HEIC photos appear as "not supported in this trial" tiles; see the open decision in `docs/process/phase-2-plan.md`.
* **Rehearsal:** `trial/rehearse.sh` gains an app mode: builds the bundle, checks arm64, minimum version and the signature, removes `quarantine` as the README says, starts the app with `--smoke` (opens the samples, renders a fixed number of frames, writes a report, exits)
  and compares hashes before and after. It cannot show the real window, Gatekeeper or a person; where it cannot, the record says "NOT TESTED" or "PARTIAL".

## Consequences
* Good: the UI never blocks and its logic is testable without a window; the grid's work does not grow with the library; the same engine calls serve the CLI and tests; a later toolkit swap reuses the model.
* Good: a thin first slice (tree and grid on the existing engine) can reach Keith early because the model reads photos through `BrowseSource`; the scalable implementation replaces the simple one behind the same trait.
* Bad / costs: two new crates, a backend with several threads (more to test: ordering, cancellation, stale replies), a separate Rust version for `leoht-ui`, and a much larger dependency tree from wgpu and winit that `cargo-deny` and the size check must accept.
* Bad / risks (all unverified until the spike): macOS colour management on wide-gamut screens, VoiceOver on a virtual grid, deterministic headless snapshots on the CI Mac, first-sight cost of hashing full-size photos, and a possible `unsafe` need.
* Follow-ups: ADR-0008 addendum for the app bundle; `xtask check-layering`; Appendix A.2 rows (done in the planning PR); a Phase 5 toolkit reassessment.

## Sources (clean-room rule 4)
Our requirements (`docs/spec/01-foundations.md`, `02-library-and-viewing.md`) and ADR-0001, -0006, -0007, -0008, -0009. egui and eframe 0.37.0 and egui_kittest 0.37.0 metadata (crates.io API, 2026-12-01; changelog of
egui_kittest on GitHub). egui issue 2712 "Correct color on wide-gamut displays". wgpu pull request 10286 and issue figcraft 1538 on the macOS layer colour space (third-party reports; **not yet verified by us**). No Picasa software, screenshots or assets were used.
