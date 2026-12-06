# ADR-0010: UI architecture for the viewer and grid (Phase 2)

* Status: **Accepted** (Keith, 2026-12-01, t77u: "that's okay. Go ahead on that basis."; gate Gx-arch cleared)
* Date: 2026-12-01 (revised the same day after Keith's decisions t70u to t74u; accepted by Keith the same day)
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

**Why egui, said plainly.** egui is chosen because it is the **fastest route to seeing Keith's photos on screen** and because it also runs on
Windows and Linux (Phase 6). It is **not** chosen for native feel: an egui window does not look or behave like a Mac app, and Keith's design goal is
that the Mac version ultimately does. The agreed strategy is therefore two front ends over one engine: egui first, then a native Mac UI in Swift in a later named
phase (Phase 5b, FR-MAC-09). Building the second UI is also a deliberate test of the engine and UI separation and a case-study milestone, which is why
the boundary rules below are enforced by CI rather than left to good intentions. **Rust stays the permanent engine.**

## Decision drivers
* Every FR-FND-07 row that touches the UI: frame preparation 8 ms, jump to a position 200/300/500 ms (1k/10k/100k), warm
  start 1 s / 1.5 s / 3 s, lightbox next image 50 ms, memory 500 MB / 800 MB / 1.5 GB.
* The UI thread must never wait for SQLite, the disk or a decoder.
* Most of the UI logic (layout, selection, keys, tree, viewer state) must be testable as plain Rust, with no window and no GPU.
* Originals are never written (FR-FND-01); the UI adds no hidden data (FR-FND-04): view state lives in an app preferences file.
* Trials T1 to T10 (ADR-0008), unsigned build for Keith only, macOS 15+ on Apple Silicon (FR-FND-11).
* A second, native front end (Swift, Phase 5b) must be possible **without engine changes**, and any leak found must be documented (FR-MAC-09, ADR-0001).
* The UI must be easy to understand and use (FR-FND-15), which the model's action, string and error tables make checkable.
* Clean-room: behaviour from our requirements only (`CLEAN_ROOM.md`).

## Considered options
1. **egui and eframe, with the logic in a toolkit-free crate. (chosen for Phase 2)**
2. egui with the logic written inside the egui code (fastest first week, untestable and locked in).
3. Tauri (web front end) now: richer look, but a second language and a bridge before the engine API has settled. No longer the planned later UI (Keith, 2026-12-01).
4. SwiftUI and AppKit over a Rust-to-Swift boundary **now**: most native, but a Swift toolchain in CI, unreviewed Apple terms (Appendix A.2), a boundary designed before the engine API has settled, and a slower route to Keith seeing his photos. **Not now: this becomes Phase 5b** (section 11).

Not evaluated in depth: other Rust toolkits (iced, Slint and so on). The plan already chose egui for Phases 1 and 2; the model split below is what keeps a second front end cheap.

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
* **Layering is enforced by CI, from Phase 2.1:** `cargo xtask check-ui-boundary` (new, part of `cargo xtask ci`, in the same style as `check-trial` and its
  list file) reads `cargo metadata` for the **whole dependency closure** (normal, build and dev dependencies, all features) of `leoht-core`, `leoht-catalog`, `leoht-scan`,
  `leoht-edit`, `leoht-thumb`, `leoht-library`, `leoht-testkit` and `leoht-ui-model`, and **fails if any GUI crate appears**. The forbidden list is a visible file (`xtask/gui-crates.txt`): `egui`, `eframe`
  and every `egui-*` and `egui_*` crate, `winit`, `wgpu`, `glutin`, `raw-window-handle`, `accesskit*`, `iced*`, `slint*`, `tauri*`, `objc2-app-kit` and similar, extended in the same PR that adds any
  GUI dependency. It also fails if an engine crate or `leoht-ui-model` depends on `leoht-ui` or any `leoht-ui*` crate other than the model. The check has unit tests on fake metadata (a clean graph passes; a graph with
  egui two levels down, as a dev dependency, or behind a feature fails with the offending path in the message) and runs on the real workspace in CI. The trial is a `trial` cargo feature on `leoht-ui`, off in normal builds (T10).
* **Plain data across the line:** the commands, events and query results that cross between the model, the backend and the screens use plain owned data (paths, numbers, strings, enums, byte buffers),
  with no UI types, no lifetimes and no generics in public signatures, so that a second front end (section 11) can use the same shapes.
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
* **Strings:** all user-visible text is in the model's string table; a lint-style test fails on literals elsewhere (FR-FND-12), and on internal terms and over-long labels (FR-FND-15).
* **Easy to use (FR-FND-15):** the model also holds an **error table** (title, plain explanation, next step for every error kind) and an **empty-state table** (what the screen says and the action it offers); tests require every entry to be complete, every action to have a visible route, and the first screen to have one primary action. The periodic usability review (`docs/process/usability-review.md`) checks the rest.

### 9. State and preferences
Last folder, scroll anchor (a path), tile size, panel state and sort order are written to a small `preferences.json` in the platform's application-support folder
(**in the trial: the `data/` folder next to the app**, so deleting the trial folder removes everything, T9). The trial build also sets the **cache root** (catalog and thumbnails, ADR-0006) to `data/cache` through the override ADR-0006 already defines (`LEOHT_CACHE_DIR` / the `--cache-dir` equivalent), because the default `~/Library/Caches/Leoht` lies outside the trial folder; a rehearsal check fails if anything is written outside `leoht-trial/` (apart from the saved window state macOS keeps, which the checklist removes). Deleting it gives defaults (FR-BRW-11). Preferences never go in the library folder. Writes are atomic (temp file and rename).

### 10. Trial builds (extends ADR-0008, which covers command-line trials only)
* The trial is `leoht-trial-macos-arm64.zip` holding `Leoht.app` (arm64 only, minimum system 15.0), `samples/` (generated JPEG and PNG, two damaged on purpose) and a short README; one folder to get, one folder to delete.
* **Unsigned build with a one-line step, for Keith's trials only:** `APP="$(find ~/Downloads -maxdepth 3 -name Leoht.app -print)"; COUNT=$(printf '%s\n' "$APP" | grep -c .); if [ "$COUNT" -eq 1 ]; then echo "$APP" && xattr -dr com.apple.quarantine "$APP" && open "$APP"; elif [ "$COUNT" -eq 0 ]; then echo "Leoht.app was not found in Downloads"; else echo "More than one Leoht.app found:"; printf '%s\n' "$APP"; echo "Drag the old folder to the Bin and try again, or open the one you want."; fi`.
  (Updated 2026-12-06 after the Gt-BRW-1 trial, UX-011: the line finds `Leoht.app` under Downloads rather than assuming the folder is named `leoht-trial`, and does not open anything if more than one copy is present.)
  The build is ad-hoc signed (an Apple Silicon requirement that needs no developer account; **unverified** until the rehearsal checks it). Developer ID signing and notarisation stay required before anyone else tries it.
* **Reading Keith's own folder:** the app opens photos read-only and writes nothing beside them. It records size and modification time of every file in the chosen folder when it
  opens it and compares them when it quits, and the "Copy trial details" menu item (T7) includes that result. The samples additionally get the full byte-hash check in CI (T5).
* **HEIC:** trial builds exclude HEIC decoding (SQ-1, ADR-0004), so HEIC photos appear as "not supported in this trial" tiles; see the decision (placeholder tiles, decided 2026-12-01) in `docs/process/phase-2-plan.md`.
* **Rehearsal:** `trial/rehearse.sh` gains an app mode: builds the bundle, checks arm64, minimum version and the signature, removes `quarantine` as the README says, starts the app with `--smoke` (opens the samples, renders a fixed number of frames, writes a report, exits)
  and compares hashes before and after. It cannot show the real window, Gatekeeper or a person; where it cannot, the record says "NOT TESTED" or "PARTIAL".

### 11. A second UI: native Mac, in Swift (Phase 5b), and the boundary
Keith's strategy (2026-12-01): egui first; later, a native Mac UI in SwiftUI and AppKit over the same Rust engine, as a test of the separation. This ADR does **not** fix the technology of that boundary; it fixes what the Phase 2 work must leave true and what the later phase has to decide.
* **What must be true after Phase 2:** the engine and the model have no GUI dependency (section 1, CI), cross the line in plain data, report events from background threads without needing a UI object, and hand pictures over as files in the thumbnail cache or as byte buffers, never as toolkit textures.
* **Shape of the boundary (at a high level):** a thin Rust crate (say `leoht-ffi`) exposes the engine and, where useful, the model to Swift: open a library, tree and window queries, thumbnail and view-image requests, watcher events, preferences, reveal in Finder. Swift owns windows, menus, lists and appearance.
  Two reuse levels are possible and are an **open choice for that phase**: *thin*, where Swift calls engine-level queries and does its own layout, selection and keys with native controls (likely, since AppKit has virtualised collection views and standard selection), and *thick*, where Swift renders the model's layout and selection. Thumbnails are ordinary image files in the cache, which Swift can load directly.
* **Technology options, open for that phase:** a C ABI (hand-written header, or generated with `cbindgen`) or a UniFFI-style generated binding layer. Both need `unsafe` in the glue; the workspace forbids it (`unsafe_code = "forbid"`), so the glue lives in its own crate with a scoped, reviewed exception that Keith approves in that phase's ADR, and the engine and model crates keep the ban.
  Questions that ADR must answer: how Rust background events reach the Swift main actor, who owns image buffers, error mapping, how the Swift build runs in CI on `macos-15`, and whether the Swift UI is launched from Xcode or built by `xtask`.
* **Success measure:** the Swift UI needs no engine changes, or every leak is found, documented (what leaked, why, how it was fixed) and counted in the phase's exit report (FR-MAC-09). The usability findings logged against egui that are Mac-convention gaps become part of the Swift UI's checklist.
* **What is not decided here:** timing (default after the focused core; Keith may pull it forward), the boundary technology, whether Windows and Linux keep using egui (assumed), and how Phase 5's Mac polish is split between the two UIs (decided at Phase 5 entry; FR-MAC-05 already allows "a native layer").

## Consequences
* Good: the UI never blocks and its logic is testable without a window; the grid's work does not grow with the library; the same engine calls serve the CLI and tests; a later toolkit swap reuses the model.
* Good: a thin first slice (tree and grid on the existing engine) can reach Keith early because the model reads photos through `BrowseSource`; the scalable implementation replaces the simple one behind the same trait.
* Bad / costs: two new crates, a backend with several threads (more to test: ordering, cancellation, stale replies), a separate Rust version for `leoht-ui`, and a much larger dependency tree from wgpu and winit that `cargo-deny` and the size check must accept.
* Good: the case study gets a real test of the separation: the second UI either needs no engine changes or the leaks are on record.
* Bad / risks (all unverified until the spike): the egui UI will not feel Mac-native (known, accepted by Keith as the cost of speed); macOS colour management on wide-gamut screens, VoiceOver on a virtual grid, deterministic headless snapshots on the CI Mac, first-sight cost of hashing full-size photos, and a possible `unsafe` need.
* Follow-ups: ADR-0008 addendum for the app bundle; `cargo xtask check-ui-boundary` and `xtask/gui-crates.txt` (Phase 2.1); Appendix A.2 rows (done in the planning PR); an ADR for the Rust-to-Swift boundary at Phase 5b entry; the usability review log (`docs/process/usability/`).

## Sources (clean-room rule 4)
Keith's decisions of 2026-12-01 (t70u to t74u: egui first, native Swift UI later, boundary check, easy-to-use requirement, periodic usability review; t75u to t77u: thin slice first, HEIC placeholder tiles, real folder in place read-only, and acceptance of this ADR). Our requirements (`docs/spec/01-foundations.md`, `02-library-and-viewing.md`) and ADR-0001, -0006, -0007, -0008, -0009. egui and eframe 0.37.0 and egui_kittest 0.37.0 metadata (crates.io API, 2026-12-01; changelog of
egui_kittest on GitHub). egui issue 2712 "Correct color on wide-gamut displays". wgpu pull request 10286 and issue figcraft 1538 on the macOS layer colour space (third-party reports; **not yet verified by us**). No Picasa software, screenshots or assets were used.
