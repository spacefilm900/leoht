# Proof LM-9: can React + Tauri v2 replace egui (and the planned Swift UI)?

* Date: 2026-12-06 · Time box: about two days of agent work · Decides: ADR-0011 (Proposed)
* Status: **draft PR, never merged by an agent.** Numbers come from the `Tauri proof (macOS)`
  workflow on GitHub's macos-15 arm64 runners unless a row says otherwise; anything not measured
  says so.
* Clean-room: no Picasa material. The look follows Apple's public Human Interface Guidelines.

## What was built
* `crates/leoht-tauri`: a Tauri v2 app (`Leoht React.app`) on the unchanged engine
  (`leoht-backend`, `leoht-ui-model`; no engine crate was changed). Rust holds all state and
  routing (`View`, `Bridge`); React draws.
* `crates/leoht-tauri/web`: React 19 + TypeScript + Vite. Folder sidebar with counts (ARIA tree),
  subfolder tiles with name, count and cover (UX-006; clicking selects that folder), a
  virtualised photo grid (`@tanstack/react-virtual`) with click, Shift and Cmd selection, arrows,
  Home/End and Cmd-A, a photo-size slider, light and dark mode, Finder-style names (`:` shown as
  `/`, through `leoht_ui_model::display_folder_name`, which LM-10 landed in #36).
* Thumbnails: a custom `leoht://` protocol serves the engine's cached JPEG bytes directly;
  requests carry the selection generation so stale ones are dropped; rows off screen are asked
  for as "prefetch".
* Measurement built into the app (only when `LEOHT_BENCH_OUT` or `LEOHT_COLOUR_DIR` is set) and
  scripts in `crates/leoht-tauri/ci/`.
* CI: `ci.yml` gains a `web` job (types, Vitest, npm licence check, build) inside `CI OK`, and
  WebKitGTK headers for the Linux Rust jobs. `tauri.yml` builds the macOS app, uploads the zip and
  measures.

## Gates
Measured by the `Tauri proof (macOS)` workflow on GitHub's `macos-15` arm64 runners (3 cores, a
virtual display, no real GPU). Runs of the same code on different runner machines differ a lot, so
the table gives the **range over four runs** (runs 3, 4, 5 and a re-run of 5; every run's raw files
were kept in the workflow artifacts). egui numbers are from the same jobs.

| Gate | Result | Evidence (range over the runs) |
|---|---|---|
| 1 Scrolling 100,000 photos | **Pass at normal fast scrolling (3,000 pt/s, about 14 rows or 57 photos a second); not smooth at 12,000 pt/s.** Page elements stay at 161 whatever the folder size. | At 3,000 pt/s: median frame 17 ms in three runs, 25 ms in the fourth (the slowest runner); 95th percentile 19 to 65 ms; frames over 33 ms: 0 of 599, 7 of 584, 12 of 578, 102 of 333. At 12,000 pt/s: median 25 to 38 ms. Tiles showing their picture while scrolling at 3,000 pt/s: 98 to 100%. Jump to the middle of the folder, until drawn: 160 to 400 ms. Cold cache, 100,000 photos: a `leoht://` request waited a median 20 to 55 ms but the slowest 5% waited 5.6 to 7.7 s, because the engine makes thumbnails on three cores while the web view also draws; a warm cache would not wait. |
| 2 Time to first thumbnails against egui | **Fail against egui** (React is slower, though the two are not measured the same way). | 2,411 photos, cold cache, three runs per job. React, process start until the first thumbnail is drawn: median 2.1 to 3.3 s; until every visible tile is drawn and the scan is done: median 1.5 to 3.4 s (first run of a job 4.0 to 5.5 s). egui `--smoke` (no window, no GPU; same engine, scan and thumbnails): median 0.54 to 0.58 s. Most of the difference is starting the web view and loading the page, which `--smoke` does not have an equivalent of. |
| 3 Colour: sRGB and Display P3 | **Partial: the pictures themselves pass; the engine's thumbnails of a Display P3 photo fail** (same in egui). | A flat (191, 89, 77) picture tagged sRGB and one tagged Display P3, 96 x 96, shown at their own size: the screenshot, converted to sRGB, matches Preview's own conversion exactly (differences 0 of 255) for both; a canvas read-back agrees. The same two files as grid thumbnails: the sRGB one passes, the P3 one shows (191, 89, 77) where (206, 81, 71) is right (difference 15): the engine's thumbnail step drops the colour profile. See "Colour profile in thumbnails" below. Runner display: 'Apple Virtual' profile, no wide gamut: P3 was checked numerically, not on a P3 panel. |
| 4 Keyboard and accessibility tree | **Pass** | macOS accessibility (what VoiceOver reads) sees the window as an `AXWebArea` with an `AXOutline` of `AXRow`s for the folders, and an `AXTable` with `AXRow`/`AXCell` for the photos (counts 72 text, 51 group, 40 cell, 32 row); real key presses sent through System Events change the selected folder (window title: folder-00000, year-2001, year-2002, folder-00002, year-2002 for Down, Down, Right, Right, Left). Vitest checks the roles, names, selected and expanded states and the keys (17 tests). Not heard with VoiceOver speech. |
| 5 Licences | **Pass, with five MPL-2.0 crates flagged for Keith** | `cargo deny --all-features check` passes (desktop targets); `npm run licenses` runs in CI (`web` job in `CI OK`): shipped JavaScript all permissive, build-time-only exceptions listed (lightningcss: MPL-2.0; two licence-name data packages: CC-BY-3.0); the build-time MPL crates are not in the program (`strings` finds none). The MPL list is in ADR-0011 and `deny.toml`. |
| 6 Bundle size and idle memory (macOS arm64) | **Size pass; memory about double.** | `Leoht React.app` 12.8 MB, the zip 5.0 MB, the executable 12.5 MB, macOS 15.0 or later, arm64 only; egui's executable alone is 15.6 MB. Idle, 2,411 photos open, 30 s: resident memory React 88 MB (app) plus 89 to 98 MB (WebKit's two helper processes) against egui 85 to 88 MB; physical footprint (what Activity Monitor charges) React about 74 to 78 MB in total (app 16 to 18, WebKit 53 to 55, networking 5) against egui 30 to 33 MB. |
| 7 Code standards | **Pass** | `cargo xtask ci` passes locally and `CI OK` is green on the PR head; rustfmt and clippy (`-D warnings`) clean; no file over 300 lines in the new code (hard limit 500 holds everywhere); 29 Rust tests in `leoht-tauri` (including an integration test with the real backend that serves a thumbnail as bytes) and 17 Vitest tests; `cargo xtask check-ui-boundary` passes with `leoht-tauri` on the GUI side of the line; the size check now also covers `.ts`/`.tsx` (tested). |

## Colour profile in thumbnails: the engine drops it, and a plan to fix it
**What happens.** `leoht-scan` reads a photo's ICC profile name into the catalogue
(`ColorInfo::Icc`), but `leoht-thumb` never reads, applies or writes a profile: it decodes with
`jpeg-decoder` (reduced-size path) or the `image` crate, resizes, and writes a plain JPEG. A
Display P3 photo's numbers are therefore shown as if they were sRGB: too dull. egui has the same
problem (it draws the pixels as sRGB), so this is an engine fault, not a React one; the web view
itself colour-manages correctly (gate 3, originals).

**Fix plan (one small engine PR, not part of this proof).**
1. Read the profile: `jpeg-decoder` gives `icc_profile()`; the `image` decoders give
   `ImageDecoder::icc_profile()`; for embedded RAW previews use the preview JPEG's own profile.
2. Convert the *resized* pixels (at most 512 px, so cheap) from that profile to sRGB with `moxcms`,
   which is already in the build as a dependency of `image` (0.8.1, BSD-3-Clause OR Apache-2.0, so
   `cargo deny` already passes and nothing new ships). No profile or a profile that fails to parse:
   leave as is (FR-BRW-06: untagged means sRGB).
3. Write thumbnails as sRGB, which both front ends draw correctly. Wide-gamut colours outside sRGB
   are clipped (a slightly duller red than the display could show); a later option is to write
   Display P3 thumbnails with the profile embedded for the web view only.
4. Bump the thumbnail cache's format version so existing cached thumbnails are made again, and add
   tests with the testkit's ICC fixtures (`leoht-testkit` already writes JPEGs with a profile): a
   flat colour tagged Display P3 must come out as the sRGB equivalent (206, 81, 71) within 2, an
   untagged and an sRGB one must be unchanged, a broken profile must not fail the thumbnail.
5. Measure the cost with the existing thumbnail volume test (expected well under 1 ms per
   thumbnail) and re-run this proof's colour gate, which already checks the thumbnail route.

## Known risks and limits found
* Folder pages in the web view are cached by position; if a photo is renamed while the folder's
  count, size and newest date stay the same, a cached page can show the old name until the folder is
  reopened. egui's `Session` has the same rule; a proper fix needs a content revision from the
  backend (CodeRabbit raised it; deliberately not changed here, because engine crates stay as they are).
* The proof is a screen, not an app: no viewer, no settings, no drag and drop. Porting them costs
  more than building this screen did.
* WebKitGTK (Linux) draws with software rendering on a machine with no GPU; macOS and Windows use
  better web views. Linux was only checked on a virtual display.
* Runner timings vary by machine, so a single number should not be quoted; real Macs are faster.

## Not measured
* Real VoiceOver speech (only the accessibility tree macOS exposes was read).
* A wide-gamut display: runners have a virtual display; Display P3 is checked numerically.
* Keith's own library, and trackpad momentum scrolling (scripted scrolling only).
* Windows (WebView2): nothing built or run.
* egui's scrolling frame times at 100,000 photos (egui has no scripted-scroll mode; the egui
  numbers here are start-up and memory only).
