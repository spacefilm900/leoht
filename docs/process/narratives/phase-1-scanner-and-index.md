# How we built the scanner and index (Phase 1, in progress; part one merged)

* Dates: 2026-11-28 → (open)
* Agents/roles involved: Leoht Master (coordinator), one executor agent working locally on a clone of the public repo
  (see "What went wrong" for the clone collision)
* PRs / issues: part one merged to `main` on 2026-11-28 (Keith's "do merge"): #4 scanner + index;
  #5 thumbnails, CLI, no-network and trial checks; #6 volume tests and performance baselines.
  File watching (FR-LIB-02, #8) and the Gt-LIB command-line trial (#9) merged on 2026-11-29/30; the trial passed (2026-11-30).

_Progress note, updated with each Phase 1 PR. It becomes the Phase 1 narrative at the phase exit (Gn)._

## Goal
Phase 1 delivers the folder scanner, metadata extraction, the disposable SQLite index, thumbnails for JPEG and PNG, a
scriptable CLI, and 1k/10k volume baselines (`docs/spec/01-foundations.md`, `docs/spec/02-library-and-viewing.md`).

## What we did
### PR: scanner, metadata and catalog index
* `leoht-core` gained the metadata model (`PhotoMeta`, `CaptureTime` with its source, exact EXIF `Ratio`s,
  `Orientation`, `ColorInfo`) and damage records (`Damage`, `DamageKind`), all I/O-free.
* `leoht-scan` was split into walk (directory listing and stat only, name-sorted), probe (signature check, EXIF,
  JPEG/PNG headers, ICC description) and config (`leoht-library.json`: ignore patterns, format switches).
* `leoht-catalog` schema v2 stores every metadata field and damage record; incremental-scan helpers.
* New crate `leoht-library`: cache location outside the library, incremental scan with batched commits, rebuild.
* Tests: a generated fixture corpus (every format, EXIF variants, ICC, RAF and HEIF containers, six kinds of damaged
  file) with a golden JSON snapshot; the originals-never-modified matrix (scan, rescan, rebuild, also on a fully read-only
  library); Unicode and 400-character paths; property tests feeding random and truncated bytes to the probe.
* ADR-0006 records the layout and scanning rules; Keith accepted it on 2026-11-28.

### PR: thumbnails, CLI, no-network and trial checks
* `leoht-thumb` chooses a source per photo: the embedded JPEG preview when it is at least the thumbnail size (and
  always for RAW, which is never decoded), otherwise a full decode under memory limits. Orientation is applied in both
  paths; a golden table of all eight EXIF orientations, worked out from the EXIF definitions rather than from the
  `image` crate, is checked for JPEG and PNG. Big sources are pre-shrunk with a cheap filter before Lanczos3.
  Thumbnails are written atomically (temp file and rename).
* `leoht-library` gained `make_thumbnails` (content-hash keyed cache, parallel workers with `std::thread::scope`,
  hashes and decode failures recorded in the catalog) and a read-only `verify`.
* The `leoht` CLI now has `scan`, `list`, `thumbs`, `verify`, `rebuild` and `info`, each with `--json`, a
  `schema_version`, and documented exit codes (`docs/cli.md`). Contract tests run the real binary and pin the
  output with insta snapshots.
* FR-FND-08: the binary runs a full scenario under `strace` (Linux) or a kill-on-network `sandbox-exec` profile
  (macOS), and a deliberate canary connection proves each recorder catches attempts. `deny.toml` bans HTTP, TLS and
  telemetry crates.
* FR-LIB-04: `cargo xtask check-trial` (CI job on macos-15, part of `CI OK`) fails if the trial build's dependency
  tree contains a HEIC decoder crate or enables a HEIC feature, from the list in `xtask/heic-decoding.txt`, or if a
  trial sample is a HEIC/HEIF file by extension or content.

### PR: volume tests and performance baselines
* `leoht-testkit` writes a camera-like synthetic library (`LibrarySpec::volume`): 640×480 JPEGs with camera EXIF and a
  160×120 embedded preview (80%), PNGs (10%) and HEIC/RAW stand-ins (10%).
* `tests/volume.rs` measures the FR-FND-07 metrics at 1k and 10k photos (cold scan after dropping the OS page cache,
  first 500 photos visible to a second reader, warm start, rescans, rebuild, thumbnails) and fails on a budget miss or
  on a regression of more than 25% and more than 100 ms against `perf/baselines.json`. It also checks that EXIF was
  actually read, so a fast number cannot come from skipped work.
* Criterion benchmarks (scan, listing, thumbnail) and a `Volume` workflow on macos-15 and ubuntu (pull requests that
  touch the hot paths, `main`, nightly, manual) that also records the CLI's peak memory. It is not part of `CI OK`.

### PR: folder watching (FR-LIB-02)
* `Library::watch` (feature `watch`; the CLI has it on) starts the platform watcher, scans once, then applies changes as
  they come. The watcher's events are used only as "look at this path again": any create, modify, remove or rename marks
  its paths, a debouncer (300 ms quiet, 2 s at most, pure code driven by a fake clock in tests) turns a burst into one
  batch, and `Library::apply_changes` inspects each path as it is now (folders are re-walked, files probed if new or
  changed, vanished paths drop their rows and everything below them). A rename is just both of its paths, so it needs no
  platform-specific handling. A full incremental scan runs every minute, at once when the platform reports lost events,
  and when `leoht-library.json` changes. `--poll` skips the platform watcher for volumes that send no events.
* New small pieces: `PathFilter` (the walk's hidden/ignore/symlink/format rules for one path), `walk_subtree`,
  `Catalog::file_states_under` (a primary-key range scan, so one folder does not read the whole catalog), and
  `leoht watch` (JSON Lines with `--json`). Design recorded in ADR-0007 (Proposed: needs Keith).
* Tests: unit (debouncer, event mapping, path filter, `apply_changes` for add, change, remove, rename, folder rename and
  removal, folder copied in, hidden/ignored/foreign paths); integration against the real watcher (add, rename, change,
  folder copy/rename/remove and remove each reach the catalog inside the 5 s bound, a 60-file burst becomes a few batches,
  the reconcile scan repairs a catalog that received no events, the library tree is byte- and mtime-identical afterwards,
  also read-only); CLI tests of the JSON Lines events; `watch` joins the no-network scenario.
* CodeRabbit reviewed this PR with nine comments; all nine pointed at real gaps and were fixed, with tests where a test
  can show them: lost-event rescans waited for the debounce (the ADR said "at once"); an event for the library folder
  itself hid the new files inside it in the same batch; a folder that vanished during a re-walk would have stopped the
  watch (no test: it is a race); paths below a symlinked folder were indexed (the walk would not); and five test weaknesses
  (an early reconcile fooling the polling test, a late success accepted, a leaked watcher thread and temp folders, two edits
  assumed to land in one reconcile).
  The `Volume` run on this PR failed once on macOS: 1k cold scan 547 ms against the 413 ms baseline (+32%, 134 ms over the
  100 ms noise floor). Re-running the same commit passed (146 ms), and the trial PR, which carries the same code, measured
  211 ms, so Keith and I treated it as shared-runner noise and went ahead (2026-11-30). **Follow-up:** the macOS baselines come
  from a single run, so re-record them from several runs; until then a lone cold-scan failure should be re-run before it is
  believed. Windows (non-blocking) also failed one new test because of `\\` against `/` in the
  test's own expected list: a test bug.

### PR: Gt-LIB command-line trial build (not published)
* A `trial` cargo feature on `leoht-cli` adds `leoht trial feedback` (version, build id, platform, cache folder and a
  pre-filled new-issue link; nothing is sent). Normal builds have no such command; a test pins both directions. `check-trial`
  now inspects the tree with `--features trial`.
* `leoht_testkit::trial` draws 18 deterministic sample pictures (sky, hills, sun and an asymmetric red-and-blue corner marker so
  a wrong rotation shows in a thumbnail; EXIF orientations 1, 3, 6 and 8; PNG screenshots; two damaged files; a note; a hidden
  folder). Provenance recorded.
* `cargo xtask package-trial` builds `leoht-trial-macos-arm64.zip` (binary, `try.sh`, README, samples) after the HEIC check on
  the dependency tree and on the binary (`leoht info`). I wrote a small stored-zip writer rather than add a dependency or rely
  on a `zip` tool this box lacks (see ADR-0008); `unzip -t` is in its tests.
* `trial/try.sh` is the whole user interface: guided demo with a before/after fingerprint of the samples, `look` (opens the
  samples and thumbnails in Finder), `watch-demo`, `feedback`, and a passthrough to `leoht`. Everything Leoht writes goes into
  `leoht-trial/cache`.
* `trial/rehearse.sh` plays the first-time user and writes the readiness record (T1 to T10). `.github/workflows/trial.yml` runs
  it on macOS arm64 and uploads the zip **as a workflow artifact only**. Nothing is published, no issue was created.
* The checklist (`docs/process/trials/gt-lib.md`) was written from the template: 7 items, about 10 minutes.
* Decisions on 2026-11-29/30 (Keith): ADR-0007 and ADR-0008 accepted; the unsigned build plus the `xattr` line is fine for his own trial
  only, and Developer ID signing plus notarisation are required before anyone else; his feedback comes through the Leoht Master
  chat rather than GitHub issues (so T7 is met by the chat for this trial, and no test feedback issue was filed); the trial is
  published as a GitHub pre-release built by the `Trial build` workflow from the merged `main`.
* Published 2026-11-30: release `trial-gt-lib-1` (pre-release, zip built from merged `main` at `d8c1275`), trial issue #10. The
  download URL was fetched back and matched the CI-built zip byte for byte. Follow-ups noted: re-record the macOS volume
  baselines from several runs; the trial samples cover rotation-only EXIF orientations (1, 3, 6, 8), and the mirrored values
  have no visible test in the thumbnail crate; the zip's README still says the first-launch line works "from wherever you
  unzipped", which the `~/Downloads` caveat below it contradicts (fix at the next trial build).
* Keith's verdict, 2026-11-30: **PASS**, all checks passed on his own Mac (macOS 26.5.2), and it "seemed quite fast"
  (subjective; no timings). Friction: he typed a bare `leoht scan ./samples` (not on the PATH) before `./try.sh scan samples`
  worked, and was unsure whether to change the path in item 6. The README wording above was the third item. Fixed in the
  text and `try.sh` (the checklist says to drag a folder into Terminal; a failed command prints a tip; `./try.sh leoht ...`
  is accepted), shipping with the next trial build, not by re-publishing `trial-gt-lib-1`. Lesson: the first thing a new
  user types is the program's name; a trial folder cannot put it on the PATH, so say so on the first screen.
* Result: the scripted rehearsal passes T2 to T10 on the Linux box and on a macOS 15 arm64 runner, with T1 recorded as partial
  (no download link exists) and T4 limited to what a script can show (see the record). First macOS run failed T9 because of
  Finder's `.DS_Store` inside the trial folder; the check was wrong (what matters is what remains after deleting the folder),
  so it now reports such files instead of failing.

### PR: real sample photos, privacy check and gap-filler corpus
* Keith sent 40 photos (33 JPEG, 7 HEIC, 251 MB: Canon EOS 5D Mark IV, Sony RX100 V, iPhone 12 and 16 Pro Max; Svalbard,
  Italy, the Caribbean, Croatia, a mixed HEIC folder). Before anything was committed they were inspected with exiftool and by eye.
  Findings: 7 files with exact GPS (6 in Istria, 1 in Colorado), serial numbers (body, lens, internal) in all 21 Canon
  files, Apple identifiers in the iPhone files, Sony face-detection maker notes (0 faces), one XMP packet. One photo
  (a house, a street and a parked car, with exact GPS) was left out entirely.
* **Judge step done:** on 2026-11-30 Keith confirmed he has the right to publish the 39 photos under MIT and that nobody in
  them would object (FR-FND-14); he then approved the merge.
* The other 39 were downscaled to a 2048 px long edge (18 MB in the repo; the originals stay outside it) by
  `tests/fixtures/real-photos/prepare.py`, with an allow-list of EXIF tags kept. Pixels are scaled in their stored (sideways)
  orientation and the Orientation tag is kept, so the files still test rotation; the HEIC copies keep their `irot` box.
* `cargo xtask check-privacy` (a required CI job) is the independent guard: an allow-list of EXIF tags, plus XMP, IPTC, the Apple maker-note
  header, PNG text chunks and a provenance-row check. FR-FND-14 had asked for such a check, but none existed until now. It was run
  against the original files as the negative case: every one fails. `cargo xtask package-trial` now also refuses HEIC in the zip.
* The generated gap-filler library (`leoht_testkit::gaps`) covers what the real photos lack: all eight orientations as JPEG and PNG
  (including the mirrored 2, 4, 5, 7), PNG with alpha, a RAW preview, zero-byte files, nested, non-ASCII and hidden paths, and
  date edge cases. The orientation test builds each stored picture from an independent definition of the EXIF rules and requires
  every thumbnail to equal the upright picture; it also writes a contact sheet (`orientation-check`, a CI artifact) to look at.
* New advisory `Full-size` workflow: 24-megapixel generated files (`xtask gen-library --camera`) on CI, since the real originals
  cannot be committed.
* Found along the way: a **JPEG cut off inside its picture data is not detected as damaged** (the decoder fills the rest with grey), see
  "Surprises" (fixed afterwards, see "PR: truncated JPEGs").

### PR: thumbnail memory (FR-FND-07, ADR-0009)
* Keith's full-size photos showed that making thumbnails peaked at 836 to 955 MB, against a 500 MB budget. The cause was one full
  24-megapixel decode (about 100 MB) per worker thread, for a 256 px result.
* Two changes: a JPEG is decoded **reduced** with `jpeg-decoder` (the DCT can rebuild blocks at 1/8 size, so a 24 MP photo is
  decoded as 840x560), and a `MemoryBudget` (384 MiB) that every other decode reserves from, so big PNGs or progressive JPEGs queue
  instead of piling up. Orientation is read from the EXIF data the decoder returns and applied to the finished thumbnail.
* Result on the same photos: peak 797 MB to 57 MB, and faster (1.19 s to 0.75 s), see "Numbers". Libraries of progressive JPEGs or big
  PNGs are slower (the budget runs two or three decodes at once, not eight): reported, not hidden.
* **Found by the Volume workflow, fixed:** the first version reduced every JPEG, including the 640x480 files of the Volume library, which
  it could not shrink. `jpeg-decoder` is slower than the `image` crate's decoder at a full-size decode (3000 such files: 2.28 s to 2.73 s,
  +19%; macOS CI 10k thumbnails 28 s to 41 s, which failed the advisory check). A picture that cannot be reduced now goes to the old
  decoder (back to 2.30 s). Last re-measure on Keith's originals, 5 runs each: peak 808 to 58 MB (medians), wall 1.11 s to 0.63 s.
* `tests/thumb_memory.rs` reads the process's peak RSS (Linux) around six 12 MP JPEGs and six big PNGs; with the reduced decode and the
  budget switched off it fails (JPEG phase +220 MB against a 110 MB limit), so it does guard the change. The `Full-size` workflow now fails
  above 500 MB on macOS as well.

### PR: truncated JPEGs are damaged (FR-LIB-10)
* The thumbnail-memory PR's decoder (`jpeg-decoder`) is strict, unlike the `image` crate's lenient one, so a cut-off baseline JPEG
  already failed to decode. This PR makes that deliberate and complete: the error says "truncated JPEG: the file ends before the picture
  data does" instead of "failed to fill whole buffer"; and JPEGs that go to the lenient full decoder (CMYK, arithmetic coding) are first
  checked by a small marker walker (`is_complete`: headers, every scan, the end-of-image marker; bytes after it, such as a motion-photo
  video, are ignored), which costs one sequential read of the file and no memory.
* Policy decided here: a JPEG missing even its last two bytes (the end marker) counts as truncated, because the decoder cannot tell
  "all the picture, no end marker" from "cut inside the picture". Cut at every point of a 66 KB JPEG (0, 1, 2, 3, 20, 150, 400 bytes,
  10%, 25%, 50%, 90%, and the last 100, 10, 3, 2 and 1 bytes) the unit tests expect an error; the whole file is fine.
* The pinned `#[ignore]` test is un-ignored (`tests/truncated_jpegs.rs`), and a library-level sweep cuts one JPEG nine ways.
* **Limit:** detection happens when thumbnails are made, not in `leoht scan` alone; see STATUS.

## Prompts and agent patterns
The executor brief asked for the Phase 1 requirements from the spec, strict adherence to ADR-0003 and the clean-room
rules, PRs of a reviewable size, no merging, and honest performance numbers ("report actual numbers rather than tuning to
fake a pass").

## Decisions and human gates
* Cache outside the library (rejected: a hidden `.leoht/` folder inside it), see ADR-0006 (accepted by Keith 2026-11-28).
* `.leohtignore` from Phase 0 retired in favour of a visible `leoht-library.json` (FR-LIB-03 asks for a visible file).
* HEIC is detected and its EXIF read; nothing decodes HEIC (SQ-1, G-legal).
* G0a: Keith cleared "Leoht" as a working name on 2026-11-28. His initial check found only two global matches, a very small Florida candle business and a small UK solar panel installer, which he judged low risk for software. This is not a commercial trademark clearance (that remains under G-commercial) and does not authorise publishing a trial binary; a trial still needs the trial build and Keith's sign-off.

## What worked
* Generating every fixture from code: deterministic, nothing to license, and the golden JSON makes extraction drift visible.
* `kamadak-exif`'s own TIFF writer produced EXIF for fixtures, so tests and reader share no hand-rolled byte layouts.

## Surprises
* The `image` crate's JPEG decoder reads the whole file even to report dimensions, which would make a cold scan read
  every byte of every photo. A small marker walker reads only the header segments instead.
* Real photos found what synthetic ones could not: truncated JPEGs of any length (5% to 90% of the file) pass the scan, get a
  thumbnail with a grey lower part and are never marked damaged. The "cut-off" trial sample is only caught because it is
  cut at 300 bytes, before any picture data. `thumbs` on full-size photos peaks near 1 GB (about 100 MB per worker). EXIF orientation of an iPhone HEIC
  lives in two places (`irot` box and the EXIF tag); the decoding library silently rewrites one of them, which nearly lost the sideways
  HEIC cases when downscaling.
* The scaffold's synthetic HEIC and RAW placeholders were pure noise; once the scanner checks signatures they would all
  have been "damaged", so the generator now writes a valid signature before the noise.

## What went wrong
* The polling-mode watch test failed on its first run: it expected the safety-net rescan to repair the catalog, but a
  platform event had arrived. The cause was that my edit adding the `use_events` switch had silently not been applied (a
  scripted text replacement that matched nothing). The test caught it, not review; I now check that scripted edits took
  effect.
* The first fixture run showed the Fujifilm RAF test file with no metadata: the probe read only 64 header bytes, but the
  RAF preview pointer sits at bytes 84 to 92. The golden JSON caught it before review; the header read is now 128 bytes.
* Clippy (pedantic, `-D warnings`) rejected the first draft in several places (a collapsible `if`, `chunks_exact`, a
  test helper using `unwrap` outside a `#[test]`). Fixed before the first push; noted because it shows the lints doing their job.
* A first draft of a test helper used a home-made checksum "to avoid a dependency" with a misleading name; replaced with
  BLAKE3 before commit. Small, but exactly the kind of shortcut review should catch.
* Trial PR: the first draft of the "normal build has no trial command" test failed because `--help` still mentions "trial notes"
  in the `info` description; the test now looks for a command line, not the word. The first rehearsal run then failed T2
  ("no toolchain") because this box has `cargo` in `/usr/bin`, so the "stripped PATH" was not stripped: a rehearsal that
  cannot fail would be worthless, so it now builds a private PATH of symlinks to ordinary tools and says so in its record. I also
  checked that it can fail (pointing `--normal-binary` at the trial binary turns T10 red).
* Trial PR: the demo shows a rename as one new photo and one removed photo, and a changed file only as a count (no names).
  That is how `leoht watch` reports today; it is an honest limitation, not a trial bug, and it is listed for Keith.
* Trial PR, T7: the requirement says the rehearsal files a test feedback issue. I did not, because creating an issue is an
  external action I may not take without being asked; the rehearsal checks the link and the template instead and says so.

* CodeRabbit's review of the scanner PR found 17 issues, most of them real: impossible dates (31 April, 29 February
  2023) and out-of-range zone offsets were accepted; a rescan would have deleted the catalog rows of a folder that was
  only temporarily unreadable; a failed rebuild left the library writing to a throwaway in-memory database; the
  "cache inside the library" refusal created folders before refusing; ORF and RW2 files lost their metadata because the
  EXIF reader rejects their private TIFF magic numbers; the JPEG frame header and ICC chunk loop were not fully bounded;
  a PNG `sRGB` chunk was ignored; a later pass found that a scan could record a new probe version while rows under an unreadable folder still held old metadata, and that the Windows read-only test helper cleared attributes before lifting a deny ACE. All fixed with tests. Lesson: the hostile-input property tests found none of these,
  because they are about *plausible* inputs handled wrongly, not malformed ones.
* PR #4's Windows job (non-blocking) failed: a Unicode fixture name contained a tab, which Windows forbids. Linux and
  macOS accept it, so the required checks were green. Fixed by leaving that one name out on Windows.
* PR #4's Windows job failed again after the read-only library test started denying writes with `icacls`: the
  simple `W` and `D` rights include SYNCHRONIZE, and denying that also blocks opening and listing the folder. Then
  removing the protection failed because the deny entry also blocked clearing the read-only attribute. Fixed by denying
  only the specific rights (`WD,AD,WEA,WA,DE,DC`) and lifting the entry before clearing the attribute.
* **Clone collision.** While the executor worked in its local clone (`p1`), two commits it had not made appeared
  there: `25843eb` ("wip: volume/perf", which swept up its uncommitted volume work plus additions) and `93fb24e`
  (fixes for most of CodeRabbit's PR #4 comments). The coordinator could not identify their source and confirmed no
  other agent was assigned. Nothing had been pushed by them. The executor moved to a fresh clone (`p1b`), treated both
  commits as untrusted input, reviewed them line by line, kept what was correct (all of `93fb24e`, after a fix to its
  Windows test helper; the volume work in `25843eb`, finished and split into PR #6), and checked for further unknown
  commits before every push. Lesson: one working copy per agent, and an agent should commit early, so stray changes
  show up as unexplained commits rather than silently mixing with its own work.
* **Memory numbers that were too good, then explained.** The first reduced-decode run showed 140 to 220 MB, still more than the
  arithmetic said (about 15 MB). The cause was not the decoder: the `image` crate's JPEG decoder reads the whole file into memory just
  to answer "what orientation?", and glibc keeps freed memory per thread. Reading the orientation from the reduced decoder's own EXIF
  data removed the first (peak 57 MB); `MALLOC_ARENA_MAX=1` showed the second was allocator retention, not live data (13 MB).
* The sandbox for the strace-based no-network test could not use the package manager (no root), so strace was
  unpacked from the Debian archive into the home folder to run the test locally before CI.

## Numbers
**Tests** (at PR #6, all Phase 0 and Phase 1 tests; `cargo test --workspace --all-features`):

| Level | Count | Where |
|---|---:|---|
| Unit | 112 | in-crate `#[cfg(test)]` modules (core 24, scan 27, library 16, thumb 15, catalog 13, edit 8, testkit 5, xtask 4) |
| Integration | 16 | `tests/`: golden fixture JSON, originals-never-modified matrix, library rules, corpus scan, Unicode paths, RAW variants, end to end, perf rule |
| CLI contract | 7 | the real `leoht` binary, output pinned with 7 insta snapshots |
| No-network | 2 | full CLI scenario under strace / `sandbox-exec`, plus the canary that must be caught |
| Property | 5 | hostile bytes into the probe (3), sidecar round trips (2, Phase 0) |
| Volume | 1 | 1k and 10k, run only by the `Volume` workflow (ignored in the normal run) |

**CI duration:** the required checks finish in about 1 min 10 s per push (slowest: Windows tests at about 1 min 20 s,
non-blocking; macOS tests about 50 s). The `Volume` workflow takes 21 min on macos-15 and 23 min on ubuntu, most of it
generating the 10k library and thumbnailing it for the memory measurement.

**FR-FND-07 at 1k and 10k photos**, `Volume` run
[46125712164](https://github.com/spacefilm900/leoht/actions/runs/46125712164) (2026-11-28, GitHub-hosted runners:
macos-15 Apple Silicon with 3 CPUs, ubuntu x86_64 with 4 CPUs). Slowest of 5 runs for warm start and rescans;
milliseconds; these were the first baselines in `perf/baselines.json` (one run each; re-recorded on 2026-12-01 as medians of seven runs, see below).

| Metric | Budget 1k | macOS 1k | Ubuntu 1k | Budget 10k | macOS 10k | Ubuntu 10k |
|---|---:|---:|---:|---:|---:|---:|
| Cold scan (walk, stat, EXIF) | 5 000 | 413 | 236 | 50 000 | 5 151 | 2 498 |
| First 500 visible | 2 000 | 295 | 123 | 2 000 | 715 | 143 |
| Warm start (open + full listing) | 1 000 | 2 | 2 | 1 500 | 22 | 17 |
| Rescan, no changes | 1 000 | 4 | 4 | 5 000 | 100 | 42 |
| Rescan, 10 changed (informational) | - | 5 | 5 | - | 41 | 42 |
| Rebuild | 6 000 | 27 | 21 | 60 000 | 449 | 213 |
| Thumbnails, 256 px (informational) | 60 000 | 4 955 | 3 019 | 600 000 | 28 029 | 30 199 |

Peak memory of the CLI on the 10k library: `scan` 8 MB (macOS and Ubuntu), `list --json` 105 MB / 116 MB, `thumbs`
248 MB / 28 MB. Criterion (macOS / Ubuntu): scan of 1k photos 33 / 24 ms, listing 10k rows 11.5 / 15 ms, one
thumbnail from a 640×480 JPEG 4.6 / 5.8 ms, from a 12-megapixel JPEG 47 / 73 ms.

**How far to trust these numbers.** Every budget is met with a wide margin, but the library is synthetic and small:
640×480 JPEGs of 12–26 KB (median 20 KB), against 3–15 MB camera JPEGs and 20–60 MB RAW files. The cold scan reads only header
segments, so it should grow mostly with file count, not size, but that is not yet shown. Thumbnailing real photos will
be far slower: the 12-megapixel benchmark is 10–13× the 640×480 one, so a real 10k library would take a few minutes
(still inside the informational 600 s at that rate, but untested). No thumbnail came from an embedded preview, because
the synthetic 160 px preview is smaller than the 256 px thumbnail. "Rebuild" runs with a warm page cache, so it is much
faster than the cold scan; FR-FND-02's "rebuild within 1.2× cold scan" holds trivially here. The baselines come from one
run per platform on shared runners. Before the Phase 1 exit the run should be repeated on a real photo folder (Keith's
samples) and on a slow external disk, and the baselines re-recorded from several runs. Open: why `thumbs` peaks at
248 MB on macOS against 28 MB on Ubuntu, and whether `list --json` should stream rather than hold 10k rows (105–116 MB).

**Full-size photos** (Keith's 40 originals, 251 MB, on an 8-core Linux box with a warm page cache; 5 runs, 3 for the 400-file
variant; GNU time). Scan is 10 ms or less for 40 files and 10 ms for 400 (60–80 ms with the files evicted from the cache); rescan, verify and
`list --json` are about 0; `verify --hashes` 70 ms and 0.8 s. **Thumbnails: 1.3 s for 33 JPEGs (39 ms each, 8 cores), 11.8 s for 330 (36 ms each),
peak memory 836 and 955 MB.** Single-core cost is about 220 ms of CPU per 24-megapixel JPEG. Extrapolated to 10k real photos: about 6 minutes on 8 cores,
about 15 minutes on a 3-core runner (informational budget 600 s; not measured at that size). What this does not cover: a slow
external disk, macOS, RAW, and anything beyond 400 files; the 400-file library repeats the same photos with unique trailing bytes.

**Thumbnail memory, before and after** (ADR-0009; same 40 originals and 400-file variant, same box, 5 and 3 runs, medians, GNU time).
Before: 797 MB peak, 1.19 s (40 files); 936 MB, 11.9 s (400). After: **57 MB, 0.75 s; 79 MB, 6.5 s**. Cold cache: 0.70 s and 6.1 to 7.2 s.
Slower cases: 18 progressive 24 MP JPEGs 1.2 s to 2.3 s (1043 to about 200 MB); six 30 MP PNGs 0.38 s to 0.70 s (528 to 279 MB). The thumbnails
are not byte-identical to the old ones (mean 2 of 255 per pixel, worst photo 4.6, in fine foliage); checked by eye on the worst one.

**Baselines re-recorded as medians (2026-12-01).** One run is one noisy sample: across seven `main` runs of unchanged code macos-15 cold scan
at 1k took 262 to 1 001 ms (median 342) and at 10k 2 051 to 4 223 ms (median 2 767); first 500 visible at 1k 135 to 815 ms. The new baselines
(`perf/baselines.json`) are the medians, with the raw runs in `perf/samples/` and `cargo xtask record-baselines` to derive them. **What this
showed:** a median baseline with the old rule (fail at 25% and 100 ms slower) would have failed 4 of the 7 runs on macOS (8 of 70 checks; the old
single-run baseline failed 1 run), so the rule now also requires the run to be slower than the slowest recorded one. Volume is still advisory.
**First fresh run after recording (this PR's own Volume run, same binary as main, 2026-12-01):** it failed on both platforms. Ubuntu
thumbnails were 4 115 ms at 1k and 39 634 ms at 10k against medians of 2 498 and 24 696 (slowest recorded runs 3 222 and 31 941); macOS 10k
rebuild was 392 ms against a median of 272 (slowest recorded 329). Nothing in the code changed, so this is runner noise outside what seven
samples recorded: **the baselines still raise false alarms**, which is one more reason Volume must stay advisory, and the next step is more
samples (20 or so) and a percentile, not a looser threshold picked by hand.
Still open: 7 runs are few for a 10k number that varies by a factor of two, the library is synthetic, and the thumbnails baseline will be
re-recorded after the reduced JPEG decode merges.

## Lessons for the next phase
_To be written at the Phase 1 exit._
