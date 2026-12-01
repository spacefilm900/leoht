# Phase 2 plan: basic viewer and grid UI

Status: **proposed 2026-12-01** (Keith approved starting the planning, t61u). **Planning only: no UI code in this PR.** Reviewed by Keith through this
PR (gate Gx-arch for ADR-0010, plus his answers to the decisions at the end). Plan text lives in `LEOHT_PLAN.md` (Phase 2); this file holds the detail.

Related: [ADR-0010](../adr/0010-ui-architecture.md) (architecture), [test strategy](phase-2-test-strategy.md), [trial plan](trials/gt-brw.md),
requirements in `docs/spec/02-library-and-viewing.md` (FR-BRW) and `01-foundations.md` (FR-FND), phase gates in [phase-gates.md](phase-gates.md).

## Where Phase 1 leaves us (what the UI can and cannot use today)
Usable now: `Library::open`, `scan`, `rebuild`, `watch`, `make_thumbnails`, `Catalog::photos()`, `folder_counts()`, the hash-keyed thumbnail cache,
the decode memory budget, truncated-file detection, and a catalog in WAL mode. **Missing for a UI:** a window of photos by folder and sort, an on-demand thumbnail for one
photo, a report of which folders a watcher batch changed, and a decode meant for viewing. Phase 2.1 and 2.3 add them; the first trial gets by with the simple versions.

## The order, and why
Keith asked when he will see the UI. The shortest honest route is a **thin first slice**: build the window, tree and grid on the engine that exists (whole catalog in memory, a
small on-demand thumbnail service), put everything behind one trait (`BrowseSource`), and hand Keith a trial on his own photos after about **ten PRs**. The scalable engine (2.3) is
then built **behind the same trait**, so it replaces the simple one without touching the screens. The cost of this order is some throw-away code (the in-memory source) and a stated limit in the
first trial (up to roughly 20,000 photos; changes on disk appear after reopening). The alternative (scalable engine first) is about four PRs later for the first screen. See decision 1.

## Sub-phases and pull requests
Each line is one PR of reviewable size (files under the 300-line soft limit, `cargo xtask ci` green, CodeRabbit reviewed). Sizes are counts, not dates.

### 2.0 Spikes and decisions (3 PRs)
1. **`leoht-ui` skeleton:** a window that opens and closes, egui/eframe at 0.37, `rust-version = "1.95"` for this crate only; `cargo-deny`, the **no-network** check (FR-FND-08), `check-size` and the macOS CI build pass with the new dependency tree; report of the new crates and licences (Appendix A.2 updated).
   Decides: go, go with changes (feature flags, version pins), or stop.
2. **Colour and accessibility spike (report PR):** (a) does a known colour chart look the same as in Preview on a wide-gamut Mac (wgpu 30.0.2 reportedly fixes the layer colour space; verify; if not, state the exact fallback and whether it needs `unsafe`, which needs Keith); (b) what VoiceOver says about a custom virtual grid; (c) is a headless snapshot identical across two runs and two runners; (d) what first-sight hashing of 24 MP photos costs. Each ends with go, go with changes, or stop. Parts that need a real display are run on Keith's Mac only if he agrees; otherwise they are reported as not tested.
3. **`xtask check-layering` and the strings lint scaffold:** engine crates never depend on `leoht-ui*`; `leoht-ui-model` never depends on egui; the "no user-visible literals outside the string table" test (FR-FND-12).

### 2.1 Thin engine (3 PRs)
4. **`leoht-ui-model`, part 1:** the string table, action and key table, preferences, grid layout arithmetic, the `BrowseSource` trait and a fake, with unit and property tests (no window).
5. **Backend actor and on-demand thumbnail service:** writer thread owning the `Library`, query thread with a read-only connection, thumbnail worker pool with the priority queue, cancellation and the existing `MemoryBudget`; integration tests (ordering, cancel, de-duplication, bounded memory).
6. **Folder-tree model:** build from `folder_counts`, sorts, empty folders hidden, keyboard expand and collapse, diff and apply; property tests.

### 2.2 Slice A: trial Gt-BRW-1, folder tree and thumbnail grid (4 PRs)
7. **Tree view and app shell:** window layout, the folder dialog (`rfd`), welcome screen, theme following the system, `trial` feature skeleton.
8. **Virtualised grid:** layout from the model, sparse pages (single page at first), texture cache by bytes, per-frame upload limit, tiles for every state (FR-BRW-10), size slider, **work-count tests**, snapshot tests if the spike allows.
9. **Trial packaging:** `.app` bundle assembled by `cargo xtask package-ui-trial`, arm64 and minimum-version checks, ad-hoc signature, `--smoke` mode, `trial/rehearse.sh` app mode, the before/after file check and **Help > Copy trial details**, a `Trial build` workflow artifact (no release).
10. **Trial docs:** filled-in checklist for Gt-BRW-1, README, STATUS, narrative section. *Keith's first look happens here, after his say-so to publish (a pre-release for him only).*

### 2.3 Scalable engine (4 PRs)
11. **Windowed queries in `leoht-catalog`:** photos by folder, sort and window, counts, indexes; read-only connections; property test "window equals the slice of the full list".
12. **Watcher bridge:** `leoht-library` reports the folders each applied batch touched; the backend sends tree deltas; watcher-to-tree test within 5 s; first scan fills the tree and grid progressively (FR-LIB-09).
13. **Grid on windowed pages:** sparse page cache, scroll anchor by path, fast-scroll rule; the in-memory source becomes a test fake.
14. **Perf harness:** catalog-only 1k, 10k and 100k libraries, jump and frame-preparation checks, memory replay, advisory workflow additions, baselines recorded by the Phase 1 method.

### 2.4 Slice B: trial Gt-BRW-2, lightbox viewer (4 PRs)
15. **View decode and preloading:** `leoht-thumb` view decode (reduced first, then full, orientation, tiles), colour conversion to sRGB, view workers, two-each-way preload under the memory budget; tests for orientation, colour values, truncated files.
16. **Lightbox screen:** open, close, next, previous, zoom fit and 100%, pan; viewer state machine tests; FR-FND-01 matrix gains "open and view".
17. **Full-screen mode and properties panel:** FR-BRW-09 and -05; snapshot tests; hold-arrow replay.
18. **Trial docs and package update:** Gt-BRW-2 checklist and rehearsal; the colour comparison instructions.

### 2.5 Slice C: trial Gt-BRW-3, keyboard, selection, state (4 PRs)
19. **Selection:** click, Shift, Command, select all, first and last, count; property tests.
20. **Focus and keyboard flows plus shortcut sheet:** one focus owner, visible ring, Tab between areas, key-only flow tests, the sheet generated from the table.
21. **Remembered state and appearance:** preferences restored at launch, live light and dark, reduce motion.
22. **Trial docs and package update:** Gt-BRW-3 checklist and rehearsal.

### 2.6 Polish and exit (5 PRs)
23. **Accessibility pass:** names and roles everywhere, VoiceOver fixes found by the walk-through, contrast test for both palettes.
24. **Snapshots at 1x and 2x and edge cases:** hostile names, huge folders, empty library, read-only volume, damaged files in the grid.
25. **Performance pass:** the FR-FND-07 rows at 1k and 10k within budget, the 100k run reported, memory caps tuned, budgets recalibrated as a reviewed proposal.
26. **Gx-ux fixes:** changes Keith asked for in the UX review.
27. **Exit:** quality report, "How we built the viewer" narrative with a "what went wrong" section, STATUS, ADR-0010 accepted or superseded.

**Total: about 27 PRs (a realistic range is 23 to 33)**, of which about **10 to the first trial**, 4 more to the viewer trial, 4 more to the keyboard trial,
and 5 of polish. Spikes can change this: a "stop" on the toolkit would change the plan. Waiting for Keith's trial verdicts and the Gx-ux review is not counted. These are counts, not promises about calendar time.

## Gates and what Keith is asked to do
* **Now:** approve or change this plan and ADR-0010 (gate Gx-arch), and answer the decisions below.
* **Per trial (Gt):** ten minutes on his Mac; verdict recorded before polish of that slice.
* **Gx-ux:** UX review of the finished viewer and grid, at the polish step.
* **Gn (exit):** quality report, narrative, demo.
* Focused-core quality bar (Core Principle 6, open in `STATUS.md`): this plan proposes that the bar for **view** is "every Judge check in FR-BRW-01 to -09 at least OK, and the FR-FND-07 rows within budget at 10k". Keith confirms or changes it at the exit.

## Risks (all marked unverified until the spike or a trial shows otherwise)
| Risk | Why it matters | What we do |
|---|---|---|
| Colour on wide-gamut Macs | FR-BRW-06; egui draws sRGB; the macOS surface colour space was reportedly left unset in wgpu 30.0.1 | Spike 2.0; lockfile update to wgpu 30.0.2 or newer; fallback needs Keith's approval for a scoped `unsafe` |
| VoiceOver on a virtual grid | FR-FND-06 | Spike reports; Phase 5 reassesses the toolkit |
| Dependency weight and licences of wgpu/winit | `cargo-deny`, size budget, FR-FND-08 | Spike 2.0 runs all three checks before any UI code lands |
| Rust 1.95 for the UI crate vs MSRV 1.91 | MSRV promise | Separate `rust-version` for `leoht-ui` only (ADR-0010) |
| First-sight cost on full-size photos | A grid of 24 MP originals on a slow drive | Spike measures; read-once hash-while-decoding fallback is designed |
| Headless snapshots not deterministic | Flaky required check | Stay advisory until two identical runs on two runners |
| Wall-clock perf noise | Phase 1 showed runner noise beats seven samples | Work-count tests are the required checks; timings advisory |
| HEIC in Keith's own folder | Many iPhone photos would be placeholders | Decision 2 |
| Throw-away code in the thin slice | Rework | Everything behind `BrowseSource`; the simple source becomes a test fake |
| Backend thread complexity | stale replies, cancellation, ordering | Generation numbers, one message type per direction, tests in 2.1 |

## Decisions Keith needs to make
Plain language, four of them. A recommendation is given for each; nothing is blocked on a decision until the work reaches it, except decision 1, which sets the order.

1. **Early look or scalable first?** Do you want to see the folder tree and thumbnails **as early as possible** (about ten PRs), on a simple version that copes with up to roughly 20,000 photos and only notices new files when reopened, with the scalable version following before the viewer?
   Or wait about four PRs longer for the scalable version first. *Recommended: the early look.*
2. **iPhone (HEIC) photos in your own folder.** Our rule so far is that trial builds do not read HEIC (legal review pending), so those photos show as grey tiles saying "not supported in this trial". Is that acceptable for the first trials, or should we ask
   the Mac's own built-in reader to show them in your trial only (this reopens the decision of 2026-11-27 and needs a small legal check first)? *Recommended: keep them as clear placeholders for now.*
3. **Your real folder, in place, read-only.** OK for the trial to open a folder of your real photos where they are (it only reads, never writes, and tells you at the end that nothing changed), rather than a copy? *Recommended: yes, with the sample photos as a fall-back button.*
4. **Egui for the whole of Phase 2.** OK to build the viewer in egui as the plan says, knowing it will not look fully Mac-native and that VoiceOver support is unproven until the spike reports (and that the UI part needs a newer Rust than the engine)? The model/UI split keeps a later switch (Tauri or native Mac) cheap, and Phase 5 revisits it. *Recommended: yes.*

Smaller things we will simply ask while he tries it, not now: tile shape (whole photo with bars, or cropped squares), spacing, and what shows under each tile.
