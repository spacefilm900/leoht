# Leoht status

_Last updated: 2026-12-05 by Leoht Master. Update this file in every PR that moves a gate._

## Now
**Phase 0 — scaffold.** The public repo `spacefilm900/leoht` exists and the scaffold PR #1 is merged to `main` (2026-11-27). CI is green on macOS (`macos-15`, Apple Silicon), Linux and
(non-blocking) Windows; CodeRabbit has reviewed. The clean-room Picasa feature inventory (`docs/research/`) and the early-feature-trial gate (Gt) are merged (PR #2). The functional specification (`docs/spec/functional-spec.md`, 109 requirements since 2026-12-01: FR-FND-15 and FR-MAC-09 were added) was reviewed by Keith on 2026-11-27 (PR #3) and his decisions are applied.

**Phase 1 — scanner and index: in progress** (started 2026-11-28 at Keith's instruction, "Do start"). Part one has
merged to `main` (2026-11-28, Keith's "do merge"): PR #4 scanner, metadata and catalog index (ADR-0006 accepted);
PR #5 thumbnails, the CLI (`docs/cli.md`), the no-network test and the HEIC trial check; PR #6 volume tests and first
FR-FND-07 baselines. File watching (FR-LIB-02) is merged (PR #8, ADR-0007 accepted 2026-11-29); the Gt-LIB trial (PR #9, ADR-0008 accepted 2026-11-29) is merged; its zip is published, for Keith only, as the GitHub pre-release `trial-gt-lib-1` (https://github.com/spacefilm900/leoht/releases/tag/trial-gt-lib-1) built from the merged `main`. Keith's feedback comes through the Leoht Master chat; signing and notarisation are required before anyone else tries it.
**Phase 2 — viewer and grid UI: plan accepted, 2.0 spikes merged (#19, #20), 2.1 thin engine merged (#21 to #25), 2.2 Slice A merged (#30 to #34)** (Keith approved the planning on 2026-12-01, t61u, after asking when he will see the UI, and accepted the plan and ADR-0010 the same day, t77u). 2.1 and Slice A landed on 2026-12-05 (t87u). Gt-BRW-1 is published to Keith only as pre-release `trial-gt-brw-1`; the usability verdict is pending the independent review (see the Slice A entry below). The plan has seven sub-phases and about 30 PRs (was 27: one usability review-and-fixes PR per slice), with a first trial on Keith's own photos (folder tree and thumbnail grid) after about eleven, then a viewer trial and a keyboard-and-selection trial. **Keith decided on 2026-12-01 (t70u to t74u):** egui is the first UI (chosen for speed, not native feel), and a native Swift UI on the same Rust engine follows as Phase 5b, as a test of the engine and UI separation (FR-MAC-09); a CI check keeps the model and engine crates free of GUI crates from 2.1; a new requirement FR-FND-15 says the UI must be easy to understand and use; and a periodic AI usability review runs at each trial and phase exit (`docs/process/usability-review.md`). **His three answers (2026-12-01, t75u to t77u):** the early thin slice first, then the scalable engine; iPhone HEIC photos show as clear placeholder tiles in the trials; the trial opens his real folder in place, read-only, with the sample photos as the fall-back. The two-row prefetch margin in FR-BRW-02 is accepted. Spike PRs (2.0) are opened one at a time and are not merged without his approval. Details: `docs/process/phase-2-plan.md`, `docs/adr/0010-ui-architecture.md`, `docs/process/phase-2-test-strategy.md`, `docs/process/trials/gt-brw.md`.
**2026-12-02:** Google Chrome's Modern Web Guidance was evaluated and not adopted (no web UI exists or is planned); see `LEOHT_PLAN.md`.

**2026-12-02:** Three Superpowers skills were evaluated; verification-before-completion and systematic-debugging were adopted, and test-driven-development was adapted, as `docs/process/agent-practices/`. The Superpowers plugin was not installed.

G0a is cleared for "Leoht" as a working name (Keith, 2026-11-28). Progress notes: `docs/process/narratives/phase-1-scanner-and-index.md`.

**Follow-ups recorded from review (2026-12-05):** typed paths in the UI model (`Preferences` path fields and the `BrowseSource` folder and photo identities: camino / `RelPath`) are deferred to sub-phase 2.3, when the scalable engine replaces the 2.1 interface (CodeRabbit on PR #22; reasons in the threads there). The same follow-up covers the app's start-up path contract (`Places`, `Clues`, `StartOptions` stay `std::path` at the OS boundary and are checked for UTF-8 once in `LeohtApp::open`, never converted lossily) and the folder paths in `TreeInput` (CodeRabbit on PR #30).

**Slice A and Gt-BRW-1 (2026-12-05, Keith's t87u: "do all merges and actions 3 and 4"):** the app shell, the photo grid and the trial package are built (Slice A PRs 7 to 9), the first usability review is done and its majors fixed (PR 10; [`docs/process/usability/`](docs/process/usability/)), and the trial checklist is written ([`docs/process/trials/gt-brw-1-checklist.md`](docs/process/trials/gt-brw-1-checklist.md)). The trial zip is built and rehearsed on a macOS 15 CI runner; it is for Keith only (unsigned, ad-hoc), and signing is needed before anyone else tries it.

Merged on 2026-12-05, each after CodeRabbit's review was addressed and CI OK was green:
* #21 to #25 (sub-phase 2.1)
* #30 app shell (afd888c)
* #31 grid (2463473)
* #32 trial package (cb30cbf)
* #33 usability fixes (3177960)
* #34 these trial docs

The usability review is a **builder pass only**, so its hand-off verdict is **pending an independent code-free review**: no independent reviewer was available. Keith asked for his build to be published anyway. It is published as the pre-release [`trial-gt-brw-1`](https://github.com/spacefilm900/leoht/releases/tag/trial-gt-brw-1), built from main by the `ui-trial-zip` job. The Gt-BRW-1 trial issue carries his steps and asks him to accept the builder pass or wait. Open:
* the independent review, including U5's recovery paths
* Keith's verdict
* the noisy advisory Volume job on CI

## Phases
| Phase | Scope (from LEOHT_PLAN.md) | State |
|-------|----------------------------|-------|
| 0 | Repo structure, data model, ADRs, CI skeleton, test harness, quality standards | **Done** (PRs #1–#3 merged; G0a cleared 2026-11-28 as a working name) |
| 1 | Scanner & index, JPEG/PNG/HEIC/RAW, EXIF, thumbnails, SQLite + watch, CLI demo, volume tests 1k–10k | **In progress** (part one merged: PRs #4–#6; folder watching #8 and the Gt-LIB trial build #9 merged; the trial is published for Keith only and passed) |
| 2 | Viewer & grid UI (egui first; native Swift UI later as 5b) | **Plan accepted 2026-12-01** (PR #18): plan, ADR-0010 (Accepted), test strategy, usability review process and trial plan are merged; the 2.0 spikes are merged (#19 `leoht-ui` skeleton, #20 colour, accessibility and snapshot findings; reports in `docs/process/spikes/`); 2.1 (thin engine) is merged (#21 to #25: `check-ui-boundary`, `leoht-ui-model`, on-demand thumbnails, `leoht-backend`, folder-tree model); 2.2 Slice A is merged (#30 app shell, #31 grid, #32 trial package, #33 usability fixes, #34 trial docs), so the window shows the folder list and the photo grid. **Gt-BRW-1:** built and published to Keith only (pre-release `trial-gt-brw-1`); the usability verdict is pending the independent review. See `docs/process/phase-2-plan.md` |
| 3 | Non-destructive edit engine | Not started |
| 4 | Stars, captions, tags, albums, search | Not started |
| 5 | Mac polish & packaging | Not started |
| 5b | Native Mac UI in Swift on the same Rust engine (test of the engine and UI separation; FR-MAC-09) | Planned 2026-12-01 (Keith, t70u to t74u); timing open, sized at entry |
| 6+ | Linux/Windows, faces, geotag, batch ops, 100k+ scale | Not started |

## Human gates (Keith)
| Gate | State |
|------|-------|
| Trademark clearance for "Leoht" as a working name (G0a) | **Cleared by Keith 2026-11-28** as a working name. His initial check found only two global matches, a very small Florida candle business and a small UK solar panel installer, which he judged low risk for software. This is not a commercial trademark clearance (that remains under G-commercial) and does not authorise publishing a trial binary. |
| Create public repo `spacefilm900/leoht`, enable CodeRabbit, set branch protection | **Done** (2026-11-26, while G0a was still open; G0a has since been cleared). CodeRabbit active; branch protection requiring `CI OK` is set |
| `CLEAN_ROOM.md` rule 6 wording (recorded public-repo exception) | **Confirmed by Keith 2026-11-27** |
| Plan principle 2 and Phase 3 aligned with ADR-0002 (sidecar canonical, DB index only) | **Done**, approved by Keith 2026-11-27 |
| ADR-0006: library layout and scanning rules (cache outside the library, `leoht-library.json`, hidden files and symlinks skipped) | **Accepted by Keith 2026-11-28** |
| Approve ADR-0001 … ADR-0005 (and `LEOHT_PLAN.md`) | **Approved by Keith 2026-11-27, "for now"** (to be revisited as the spec and trials teach us more) |
| Functional specification (`docs/spec/`) | **Reviewed by Keith 2026-11-27**; decisions below applied |
| SQ-1: HEIC in trials | **Decided 2026-11-27:** trial builds exclude HEIC decoding; JPEG and PNG samples only; revisit after the G-legal review |
| SQ-2: performance targets (FR-FND-07) | **Accepted as starting points 2026-11-27**; calibrated from Phase 1 baselines and recalibrated at each phase exit |
| SQ-4: rating model | **Decided 2026-11-27:** 0 to 5 stars plus a reject flag |
| SQ-5: minimum macOS | **Decided 2026-11-27:** macOS 15 (Sequoia), Apple Silicon only |
| SQ-6: sample photos | **Decided 2026-11-27:** Keith supplies them; published under the repo licence (MIT); GPS and personal metadata stripped before commit (FR-FND-14). **Filled 2026-11-30:** 39 of Keith's 40 photos are in `tests/fixtures/real-photos/` (downscaled to 2048 px, GPS, serials, Apple IDs and maker notes removed; MIT, (c) Keith Haviland; one photo of a house and car left out). `cargo xtask check-privacy` is a required CI check. **Confirmed 2026-11-30:** Keith has the right to publish all 39 under MIT and nobody in them would object (FR-FND-14 judge step done) |
| OQ-2 to OQ-6, SQ-3 (defaults in the spec) | **Default applied, may revisit** (Keith did not object 2026-11-27); G-import gate stands |
| OQ-1: Picasa metadata import | **Decided by Keith 2026-11-27:** read-only importer, Phase 6 or later, gated on a legal review (gate G-import) |
| Early feature trials (Gt): each feature group ships as a rough trial Keith tries on his Apple Silicon Mac before polish; every trial must be very easy to run (`docs/process/phase-gates.md`) | **Adopted 2026-11-27** at Keith's request. First trial, Gt-LIB (command-line library engine, `docs/process/trials/gt-lib.md`, ADR-0008 accepted 2026-11-29): **published 2026-11-30 as a GitHub pre-release for Keith only**. Unsigned, with the one-line `xattr` workaround, which Keith accepted for his own trial; **Apple Developer ID signing and notarisation are required before anyone else tries a trial**. Keith gives his feedback in the Leoht Master chat (T7 satisfied that way for this trial); Master logs it on the trial issue [#10](https://github.com/spacefilm900/leoht/issues/10). **Keith's verdict, 2026-11-30: PASS** (all checks passed on his Mac, macOS 26.5.2; logged on [#10](https://github.com/spacefilm900/leoht/issues/10#issuecomment-7293977923)). Small friction fixes (use `./try.sh`, drag a folder in, README wording) are in the text for the next trial build |
| ADR-0010 (UI architecture) and the Phase 2 plan, gate Gx-arch | **Cleared 2026-12-01** (t77u: "that's okay. Go ahead on that basis."): ADR-0010 Accepted; the plan, the FR-FND-15 requirement, the Phase 5b native Swift UI, the thin-slice-first order, HEIC placeholder tiles, the real-folder-in-place trial and the two-row prefetch margin are all approved |
| Focused-core quality bar (Core Principle 6): define measurable bars for organise, view, crop and adjust before widening scope | Open (define during Phase 1–3 planning) |
| Choose and set up a CLA (and CLA bot); until then outside PRs are not merged (ADR-0005) | Open |
| IP-lawyer review before any commercial release: HEVC patents, RAW licences, trademark, CLA wording, paid-edition structure (ADR-0005) | Open (not needed for development) |
| Legal review of HEVC patent exposure before distributing binaries that decode HEIC | Open (needed before any release, not before dev) |

## Open questions
* HEIC metadata is now tested on real iPhone HEIC files (Keith's samples, downscaled; capture time, camera, size and the sideways flag are read correctly). CR3 is detection-only in Phase 1, and no real RAW file has been tested yet: ask Keith for two or three CR2/CR3 originals (the Canon 5D Mark IV shoots them).
* **FR-LIB-10 truncated JPEGs, closed 2026-12-01:** a JPEG cut off anywhere (headers, picture data, even only its final end marker) is now marked damaged with the reason "truncated JPEG: the file ends before the picture data does". **Honest limit:** this is found when thumbnails are made (`leoht thumbs`, which the app runs right after a scan), not by `leoht scan` alone: checking every file's end at scan time would mean reading all of it, and the scan budget is metadata only. Cheaper scan-time heuristics (a tail check) would mislabel motion-photo files with a video after the picture, so none was added.
* HEIC decoder: `heifer` vs `heic-rs` (Phase 1 spike; ADR-0004).
* RAW approach given LGPL-2.1 Rust RAW crates and LibRaw's LGPL-2.1-or-CDDL-1.0 licence (ADR-0004, ADR-0005).
* Commercial HEIC path: Apple system frameworks behind a `heic-system` feature vs the pure-Rust decoder (ADR-0005; include in the Phase 1 spike).
* Dependency licence register: Appendix A of `LEOHT_PLAN.md` (update on every dependency change).
* Where albums are persisted (decide in Phase 4; ADR-0001).
* Windows CI becomes required in Phase 6.
* GitHub retired the `macos-14` runner on 2026-11-02; CI uses `macos-15`. Revisit when `macos-15` is deprecated.

**Post-merge note (2026-12-01).** PRs #14 (thumbnail memory, FR-FND-07), #15 (truncated JPEGs, FR-LIB-10) and #16 (Volume baselines) are merged to `main` at Keith's go-ahead; `main` is `e941c52`. Nothing was republished. **Proposal, not done:** re-record the thumbnails baseline (and re-check the rest) after the reduced JPEG decode, because `perf/baselines.json` still holds the pre-#14 thumbnail medians (macos-15 3 123 / 28 293 ms, ubuntu 2 498 / 24 696 ms). Method: collect the Volume artifacts of at least five (better 20) `main` runs on the post-merge binary, add them as `perf/samples/<platform>/*.json`, run `cargo xtask record-baselines`, and review the resulting diff; keep Volume advisory. Because the Volume library is 640x480 files, which the new code leaves to the old decoder, the change is expected to be small there.

## Risks
* CodeRabbit's 28 first-review comments on PR #1 are triaged and fixed (Keith approved 2026-11-27). CodeRabbit skipped re-review of the later pushes, so run a manual review request if needed.
* HEIC pure-Rust crates are weeks old (maintenance/correctness risk).
* Residual name risk: G0a is cleared for "Leoht" as a working name only. Two small non-software uses were found; a commercial/paid release still needs the G-commercial lawyer review (ADR-0005).

## Metrics (filled in from Phase 1)
**Baselines re-recorded 2026-12-01** (`perf/baselines.json`): the median of seven `main` Volume runs per platform (2026-11-28 to 11-30,
raw runs in `perf/samples/`, method in `perf/README.md`, derived by `cargo xtask record-baselines`). macos-15 medians, 1k / 10k, ms: cold scan 342 / 2 767,
first 500 visible 182 / 254, warm start 2 / 14, rescan 6 / 56, rebuild 27 / 272, thumbnails 3 123 / 28 293 (ubuntu: 189 / 1 884, 97 / 102, 1 / 12, 3 / 31, 14 / 157,
2 498 / 24 696). The noise is large: macos-15 cold scan at 1k ranged 262 to 1 001 ms and at 10k 2 051 to 4 223 ms across runs of unchanged code. **Finding:** with
the median alone and the old rule (25% and 100 ms), 4 of the 7 recorded macos-15 runs would have failed on unchanged code (the first baseline, one run, failed 1 of 7). The
regression rule now also requires the run to be slower than the slowest recorded run. Volume stays advisory; making it required needs
more runs and a decision from Keith. The first fresh run after recording still failed three checks on two platforms (runner noise): see the narrative. The thumbnails baseline predates the reduced JPEG decode (PR #14, now merged): see the proposal to re-record it in the post-merge note.

First baselines (superseded by the above) from `Volume` run [46125712164](https://github.com/spacefilm900/leoht/actions/runs/46125712164),
2026-11-28, on a **synthetic** library (640×480 JPEGs of about 20 KB; real camera JPEGs are 150–750× larger and RAW files more, so treat
these as a floor, not a forecast). Milliseconds, macos-15 / ubuntu; every FR-FND-07 budget is met.

| Metric | 1k (budget) | 1k measured | 10k (budget) | 10k measured |
|---|---:|---:|---:|---:|
| Cold scan | 5 000 | 413 / 236 | 50 000 | 5 151 / 2 498 |
| First 500 visible | 2 000 | 295 / 123 | 2 000 | 715 / 143 |
| Warm start | 1 000 | 2 / 2 | 1 500 | 22 / 17 |
| Rescan, no changes | 1 000 | 4 / 4 | 5 000 | 100 / 42 |
| Rebuild | 6 000 | 27 / 21 | 60 000 | 449 / 213 |
| Thumbnails (informational) | 60 000 | 4 955 / 3 019 | 600 000 | 28 029 / 30 199 |

Peak CLI memory on 10k: scan 8 MB; `list --json` 105 / 116 MB; `thumbs` 248 / 28 MB. Real full-size photos are measured below; still to do: a slow external disk. Details and caveats: the Phase 1 narrative, "Numbers".

**Real full-size photos (Keith's 40 originals, 251 MB, 6720×4480 Canon, 5472×3648 Sony, 4032×3024 and 5712×4284 iPhone;
2026-11-30, 8-core Linux x86_64, warm page cache, 5 runs, GNU time).** Scan 10 ms or less (40 files; 60–80 ms for 400 files
with the files evicted from the cache), rescan, verify and `list --json` about 0, `verify --hashes` 70 ms. **Thumbnails (256 px):
1.3 s for 33 JPEGs, 39 ms per photo on 8 cores (about 220 ms of CPU each), peak memory 836 MB** (about 100 MB per worker). On 400
files (the same photos with unique trailing bytes, 2.5 GB): thumbnails 11.8 s (36 ms per photo), peak 955 MB, `verify --hashes`
0.8 s, scan 10 ms. The 10k extrapolation is about 6 minutes on this 8-core box, and roughly 15 minutes on a 3-core runner, against
the informational 600 s: not yet measured. The `Full-size` workflow repeats this on CI with generated 24 MP files.

**Thumbnail memory fixed (2026-12-01, ADR-0009).** JPEGs are now decoded reduced (1/8 size for a 256 px thumbnail) and every
other decode reserves its memory from a 384 MiB budget. Same photos, same box, 5 runs (3 for 400 files), medians: **40 files:
peak 797 MB to 57 MB, 1.19 s to 0.75 s; 400 files: 936 MB to 79 MB, 11.9 s to 6.5 s** (cold cache the same: 0.70 s and 6.1 to
7.2 s). Honest trade-off: libraries of progressive JPEGs or big PNGs get slower (18 progressive 24 MP files 1.2 s to 2.3 s, six 30 MP
PNGs 0.38 s to 0.70 s) because the budget lets two or three decodes run at once, not eight; their memory falls from 1043 and 528 MB to about
200 and 280 MB. A picture too small to reduce (640x480 files, for instance) still uses the old decoder, because the new one measured 19% slower on those. Thumbnails differ from the old ones by 2 of 255 per pixel on average (4.6 for the worst photo; fine detail only). The
`Full-size` workflow now fails when `leoht thumbs` peaks above 500 MB (generated 24 MP files, macOS and Linux), and `tests/thumb_memory.rs` (Linux) checks that six 12 MP JPEGs add under 110 MB and six big PNGs under a 100 MB budget stay under 130 MB, which is what the old code failed.
