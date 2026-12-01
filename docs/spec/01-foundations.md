# Spec 01: Foundations and guarantees (FR-FND)

Cross-cutting requirements. They are not a trial of their own: every trial (Gt) re-checks the ones marked "every trial".
Format and vocabulary are explained in [`functional-spec.md`](functional-spec.md#2-how-to-read-this-specification).

**Reference machines.** *CI Mac* means the `macos-15` Apple Silicon runner. *Keith's Mac* means his Apple Silicon Mac used
in trials. Performance numbers below are **proposed targets that Keith accepted as starting points on 2026-11-27** (SQ-2). They are
calibrated against reality: Phase 1 records baselines on the CI Mac, and each phase exit recalibrates them (FR-FND-13).

### FR-FND-01 Originals are never modified
*Phase 1 · Foundation · Traces: FUT-12, LIB-10, ADR-0002*
Leoht never changes, moves, renames or deletes an original photo file unless the user explicitly asks for that action in
the UI or CLI. Scanning, thumbnailing, viewing, editing, rating, albums and search only write sidecars, the catalog,
thumbnail caches and library-level Leoht files, all outside the original files' bytes.
- **Auto** (`integration`): an end-to-end test hashes every original file (bytes and modification time) of a fixture library
  before and after each operation in a matrix. Originals must be identical; the only other changes allowed are
  sidecars (new or updated), Leoht library files, and the new files the user explicitly asked for (a saved copy or an export,
  written beside the original or in the chosen folder, never replacing one). The matrix covers the operations that exist at that phase and grows with each phase (Phase 1:
  scan, thumbnails, rebuild; Phase 2: open and view; Phase 3: edit, save sidecar, save a copy, export; Phase 4: rate, album, search).
  Runs on every PR.
- **Auto** (`integration`): with the *original files* set read-only, every operation in the matrix for that phase still leaves
  them identical. On a fully read-only library (for example a read-only volume), the read-only operations that exist at that phase
  (Phase 1: scan, thumbnails; Phase 2: view; Phase 4: search) work with the catalog and caches stored elsewhere, and actions
  that must write a sidecar fail with a clear message instead of writing anywhere hidden (from Phase 3).
- **Every trial** (T5): the trial runs the before/after hash check on the bundled samples and prints the result.

### FR-FND-02 The index is disposable
*Phase 1 · Foundation · Traces: LIB-10, LIB-11, META-04, EDIT-19, ADR-0001, ADR-0002*
Deleting the catalog database and thumbnail cache loses no user-authored data (edits, ratings, captions, tags, albums,
stack choices, hidden flags, custom order). Everything the user authored lives in sidecars or library files.
- **Auto** (`integration`, `property`): a test authors data of every kind, deletes the database, rescans, and asserts the
  authored data is identical. The test list grows with each phase; a PR adding a new user-authored field fails review
  without a case here.
- **Auto** (`perf`): rebuild time on 1k and 10k libraries is within 1.2x the cold-scan budget in FR-FND-07.

### FR-FND-03 Writes are atomic and forward compatible
*Phase 3 · Foundation · Traces: EDIT-19, META-04, ADR-0002*
Every write of user data is atomic (a crash leaves the old or the new file, never a partial one), and an older Leoht never
destroys data written by a newer one (it refuses the file with a clear message).
- **Auto** (`unit`, `property`): sidecar round-trip; fault-injection tests that kill the writer between steps; a newer
  `schema_version` is refused and the file is left byte-identical.
- **Auto** (`integration`): a kill-and-restart test during a 1,000-photo paste leaves only whole sidecars.

### FR-FND-04 No hidden data
*Phase 3 · Foundation · Traces: META-03, EDIT-18, EDIT-20*
Everything the user needs to back up is in visible, named files in the library, and the app documents each kind of file
(sidecar, album file, cache location). Nothing important lives in a hidden folder or an app-private location.
- **Auto** (`integration`): after a session using every feature, a script lists all files created in the library; each
  matches a documented pattern in `docs/` (a docs test fails on an undocumented file kind).
- **Judge** (Gt, once per trial): Keith copies the sample library to a new folder and finds that edits and ratings came along.

### FR-FND-05 Everything core works from the keyboard
*Phase 2 · Foundation · Traces: MOD-04, FUT-11*
Every core flow (browse folders, move through the grid, open and close the lightbox, rate, cull, crop and adjust, search,
albums) can be done without a pointer, with a visible focus indicator and no keyboard traps.
- **Auto** (`ui`): UI tests drive each core flow with key events only and assert the end state.
- **Judge** (Gt-BRW and each later trial): checklist item "do the task using only the keyboard"; a failure is a defect, not a nit.

### FR-FND-06 Screen reader, contrast, text size and motion
*Phase 2 · Foundation · Traces: MOD-04, FUT-11*
Controls expose accessible names and roles to the system screen reader (VoiceOver on Mac), text meets a contrast ratio of at
least 4.5:1 (our own target; the common AA level), text honours the system size setting, and animation honours "reduce motion".
- **Auto** (`ui`, `unit`): an accessibility-tree test asserts every interactive control has a name and role; a contrast test
  checks both themes' palettes; a test asserts animations are disabled when reduce-motion is set.
- **Judge** (Gt-MAC, and a first spike in Phase 2): VoiceOver walkthrough of open folder, browse, open photo, rate. **Unverified:** how far the
  chosen UI toolkit supports this today; the Phase 2 spike must report it, and Phase 5 reassesses the toolkit (inventory MOD-04).

### FR-FND-07 Performance budgets by library size
*Phase 1 · Foundation · Traces: MOD-12, FUT-05, FUT-06, ORG-10, VIEW-01*
Leoht meets these budgets (p95 unless stated) on the CI Mac, and feels right on Keith's Mac. They are proposed targets, accepted by Keith as starting points on 2026-11-27 (SQ-2) and recalibrated at each phase exit from measured baselines.

| Metric | 1k photos | 10k photos | 100k photos |
|---|---|---|---|
| Cold scan (walk, stat, EXIF), without thumbnails | 5 s | 50 s | 10 min |
| Warm start to a browsable grid | 1 s | 1.5 s | 3 s |
| Rescan with no changes | 1 s | 5 s | 60 s |
| Grid scroll, frame preparation | 8 ms | 8 ms | 8 ms |
| Jump to a position, visible thumbnails drawn (cached) | 200 ms | 300 ms | 500 ms |
| Live search, per keystroke to updated results | 50 ms | 100 ms | 250 ms |
| Memory while browsing (RSS) | 500 MB | 800 MB | 1.5 GB |
| Thumbnails for the whole library (background, informational) | 1 min | 10 min | 100 min |

Size-independent: app launch to window 2 s; lightbox next image (preloaded) 50 ms, cold open of a 12-megapixel JPEG 300 ms;
edit preview update while dragging a slider 50 ms; export of one 12-megapixel JPEG 2 s; paste of an edit onto 1,000 photos 10 s.
- **Auto** (`perf`, `volume`): `criterion` benchmarks and deterministic synthetic libraries (`cargo xtask gen-library`)
  enforce the 1k and 10k columns in CI from Phase 1 (rows for features that do not exist yet, such as live search from Phase 4, join the check when their phase delivers them). The 100k column runs in a scheduled volume job from Phase 6 (plan and
  ADR-0003). A regression of more than 25% against the recorded baseline fails the check. Changing a budget is a reviewed PR that cites the measured baselines, never a silent edit.
- **Judge** (each trial): "does it feel fast?" answered fast, OK or slow; "slow" opens a performance issue even if the budget passes.

### FR-FND-08 Private and offline by default
*Phase 1 · Foundation · Traces: Core Principle 3, MOD-07*
Leoht makes no network connection and collects no telemetry in any build unless the user turns on a named feature that needs it.
- **Auto** (`integration`): the core runs a full scenario with all network traffic routed to a recording sink, and the test
  fails on any connection attempt (not merely on success when blocked); `cargo-deny` bans networking and telemetry crates
  from the default feature set.
- **Every trial:** the trial notes say that no data leaves the Mac.

### FR-FND-09 A scriptable core
*Phase 1 · Foundation · Traces: MOD-13*
Everything the UI does is available from a stable CLI (`scan`, `list`, `thumbs`, `verify`, later `edit` and `export`) with
machine-readable output and documented exit codes, so agents and tests can drive it.
- **Auto** (`integration`): CLI contract tests with snapshot output (`insta`); a changed output needs a reviewed snapshot update.
- **Judge** (Gt-LIB): Keith runs the one-line demo command on the samples.

### FR-FND-10 Unicode and long paths
*Phase 1 · Foundation · Traces: MOD-15*
Folder and file names with any Unicode, spaces, very long paths and case differences work everywhere (UTF-8 path types).
- **Auto** (`unit`, `integration`): fixture libraries with emoji, combining characters, right-to-left names and 400-character paths.

### FR-FND-11 Platform
*Phase 1 · Foundation · Traces: META-07*
Leoht supports **macOS 15 (Sequoia) or later on Apple Silicon only** (decided by Keith, 2026-11-27, SQ-5); there is no Intel build.
This matches CI, which runs on `macos-15`. Linux stays in CI for the portable crates and Windows builds are non-blocking
until Phase 6 (see `docs/process/phase-gates.md`).
- **Auto:** CI matrix as defined in `.github/workflows/ci.yml`; the required checks include `macos-15`; the app bundle sets a
  minimum system version of 15.0 and contains an arm64 slice only (checked on the built bundle from Phase 5).
- **Auto** (`unit`): on an unsupported macOS version or architecture the app shows a clear message instead of crashing (where the platform allows launching at all).

### FR-FND-12 Strings ready for translation
*Phase 2 · Foundation · Traces: META-06*
All user-visible text lives in one string module (no literals in UI code), so translation can come later. English only ships.
- **Auto** (`unit`): a lint-style test fails on user-visible string literals outside the string module.

### FR-FND-13 Quality is measured and the story is honest
*Phase 1 · Foundation · Traces: Positioning (inventory)*
Each phase exit publishes a short quality report (test counts by level, benchmarks against the FR-FND-07 budgets
with a proposed recalibration of those budgets from the measured baselines, golden-image changes, open defects, trial verdicts) and a "How we built X" narrative with a section on what went wrong.
- **Auto** (`integration`): a `cargo xtask` check fails the phase-exit PR if the report or the "what went wrong" heading is missing.
- **Judge** (Gn): Keith reviews the report and the narrative at the phase gate.

### FR-FND-14 Sample photos are safe to publish
*Phase 1 · Foundation · Traces: SQ-6 (Keith decision, 2026-11-27)*
Keith supplies the bundled sample photos himself. They are published in the public repository under the repository licence
(MIT), so before any sample photo is committed its GPS and other personal metadata are stripped, and its source and licence are
recorded in `tests/fixtures/PROVENANCE.md`. Metadata that is kept is limited to what the trials need (capture date and time,
camera make and model, exposure settings, orientation, colour profile). **Filled 2026-11-30:** Keith supplied 40 photos; 39
are committed, downscaled and stripped, in `tests/fixtures/real-photos/` (one was left out: a house with a parked car and exact
GPS). Trials still ship only generated images (`cargo xtask gen-library`, `leoht_testkit::trial`); the real photos are test material.
- **Auto** (`integration`, implemented as `cargo xtask check-privacy`, a required CI job): a CI check over the sample folder fails if any file carries GPS tags, owner or serial-number fields,
  free-text comment or maker-note fields, or an embedded preview that carries metadata, or if a sample has no provenance entry.
- **Judge** (before the first commit of Keith's photos): Keith confirms he has the right to publish each photo and that no
  identifiable person who has not agreed appears in it (recommended; the repository is public and MIT-licensed).

### FR-FND-15 Easy to understand and use
*Phase 2 · Foundation · Traces: Keith's decision of 2026-12-01 (t74u), Core Principle 4 (simplicity), MOD-04*
Leoht's screens are easy to understand and use, by someone opening it for the first time and **without reading documentation**. In practice:
* **Plain wording:** every visible word is everyday language; no internal terms (catalog, hash, sidecar, cache, index, thumbnail pipeline) appear in the UI unless the user needs the idea, and then it is explained in place.
* **Discoverable actions:** every action can be found on screen (menu, toolbar, context menu or a visible control), not only by a hidden key; each shortcut is shown next to the thing it does.
* **Sensible defaults:** the app is usable with no settings changed, and the first screen offers one obvious thing to do.
* **No dead ends:** every screen, empty state and error has a way forward and a way back (Escape, Back or a named button); an empty folder says what to do.
* **Clear errors:** every error says what happened, in plain words, and what to do next; none shows a code, a path-only message or a blank tile (FR-BRW-10).
* **Works the first time:** a first-time user completes the basic tasks (open a folder, find a photo, open it, move to the next, get back) without help.
- **Auto** (`unit`, `ui`): the string table is the only source of user-visible text (FR-FND-12) and a lint over it fails on a listed internal term or a label longer than a stated length; the error table in the model has, for every error kind, a title, a plain explanation and a next step (non-empty, tested); every empty and error state offers at least one action; every action in the action table has a visible route and appears in the shortcut sheet; a default-state test shows the first screen has exactly one primary action.
- **Review** (`usability`): the periodic usability review in [`docs/process/usability-review.md`](../process/usability-review.md), done by Leoht Master or another AI agent before each trial hand-off and at each phase exit, walks the task flows with a heuristics checklist and logs findings with a severity. **Pass rule:** no open *blocker* or *major* finding at trial hand-off or phase exit unless Keith has accepted it on the trial issue. An AI review is a stand-in for real first-time users, not a replacement (see the process file for its limits).
- **Judge** (each trial, Gt-BRW first): Keith, trying the build, answers "could you tell what to do at each step without help?" (yes, mostly, no) and notes any hesitation; "mostly" or "no" opens a finding. **Pass:** "yes" or "mostly" on every task of the checklist.
