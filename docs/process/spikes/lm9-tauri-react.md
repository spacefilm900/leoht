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
  `/`, mirrored minimally in `names.rs` until LM-10 lands the shared version).
* Thumbnails: a custom `leoht://` protocol serves the engine's cached JPEG bytes directly;
  requests carry the selection generation so stale ones are dropped; rows off screen are asked
  for as "prefetch".
* Measurement built into the app (only when `LEOHT_BENCH_OUT` or `LEOHT_COLOUR_DIR` is set) and
  scripts in `crates/leoht-tauri/ci/`.
* CI: `ci.yml` gains a `web` job (types, Vitest, npm licence check, build) inside `CI OK`, and
  WebKitGTK headers for the Linux Rust jobs. `tauri.yml` builds the macOS app, uploads the zip and
  measures.

## Gates
Filled in from the macOS run linked on the PR; see the job summary of `Tauri proof (macOS)`.

| Gate | Result | Evidence |
|---|---|---|
| 1 Scrolling 100,000 photos | see PR | `scroll-100k.json` |
| 2 First thumbnails vs egui | see PR | `first-*.json`, `first-egui-*.txt` |
| 3 Colour sRGB and P3 | see PR | `colour.json`, `screen-colour.png` |
| 4 Keyboard and accessibility tree | see PR | `ax-round2.tsv`, `keys.txt`; Vitest role tests |
| 5 Licences | **pass, with flags** | `cargo deny` passes; npm check in CI; five MPL-2.0 crates flagged |
| 6 Bundle size, idle memory | see PR | `size.txt`, `memory-*.txt` |
| 7 Code standards | **pass** | `cargo xtask ci` locally and `CI OK` |

## Not measured
* Real VoiceOver speech (only the accessibility tree macOS exposes was read).
* A wide-gamut display: runners have a virtual display; P3 is checked numerically.
* Keith's own library, and trackpad momentum scrolling (scripted scrolling only).
