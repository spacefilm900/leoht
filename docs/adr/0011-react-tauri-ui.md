# ADR-0011: UI built with React and Tauri v2 instead of egui now and Swift later (proposal)

* Status: Proposed (draft; the proof's measurements are in
  [spikes/lm9-tauri-react.md](../process/spikes/lm9-tauri-react.md); Keith decides)
* Date: 2026-12-06
* Deciders: Keith Haviland (owner), Leoht Master (coordinator)
* Would supersede: the "egui first, native Swift UI later (Phase 5b)" parts of ADR-0010. The pure
  model crate (`leoht-ui-model`) and the CI boundary check of ADR-0010 stay.

## Context and problem statement
ADR-0010 chose egui for speed and planned a native Swift UI for Phase 5b. After using the first
app trial, Keith found it spartan next to a React app he uses, and asked whether one web-based UI
on all platforms would do better than two UIs (egui now, Swift later). A time-boxed proof (LM-9,
about two days) built the browser screen (folder list with counts, subfolder tiles, a virtualised
grid with selection) as React + TypeScript inside Tauri v2, on the unchanged engine, and measured
it on a real Mac (GitHub's macOS arm64 runners).

## Decision drivers
* A polished, Mac-like look with less effort than hand-drawing every widget in egui.
* One UI for macOS, Windows and Linux rather than egui now and Swift later.
* No engine logic in TypeScript: the Rust crates stay the single source of truth and keep their
  tests; the web side only draws.
* Performance on big libraries (100,000 photos) must stay smooth, and first thumbnails fast.
* Correct colour (sRGB and Display P3), keyboard use and screen-reader support.
* Licences fit ADR-0005 (permissive shipped code; copyleft flagged).

## Considered options
1. Keep ADR-0010: egui now, Swift UI in Phase 5b.
2. React + TypeScript in Tauri v2 (system web view: WKWebView on macOS, WebView2 on Windows,
   WebKitGTK on Linux), engine in Rust behind Tauri commands, events and a custom `leoht://`
   protocol for thumbnails.
3. Electron (rejected without a proof: it ships its own Chromium, about 10x the download and
   memory, and a Node.js process next to the Rust engine).

## Evidence (from the proof; details and run links in the spike report)
* Scrolling 100,000 photos: smooth at normal fast scrolling (median frame 17 ms on most runs),
  not at 12,000 pt/s; 161 page elements whatever the size.
* First thumbnails: slower than egui (about 2 to 3 s against 0.55 s for egui's windowless smoke run);
  mostly web-view start-up.
* Colour: the web view colour-manages correctly; the engine's thumbnails drop the ICC profile (an
  engine fault, same in egui; fix plan in the report).
* Keyboard and accessibility tree: pass. Licences: pass with the five flags below.
* Size: app 12.8 MB, zip 5.0 MB; memory about 2.4 times egui's (74 to 78 MB against 30 to 33 MB).

## Decision (proposed)
Recommendation: **go, conditionally**. Choose option 2 if Keith accepts three costs: slower
start-up (seconds, not tens of seconds), about twice the memory, and the five MPL-2.0 flags below;
and if the engine fixes the thumbnail colour profile first (small engine PR, plan in the report),
because otherwise the nicer UI would show wide-gamut photos wrongly. It gives the look Keith wants
on all three platforms from one code base while the engine stays Rust and tested. If those costs
are not acceptable, ADR-0010 stands unchanged.

### Key decisions
* **Where state lives.** All routing and state stay in Rust (`crates/leoht-tauri`: `Bridge`,
  `View`), built on `leoht-ui-model` (`TreeView`, `GridLayout`, texts, error kinds). TypeScript
  holds only what it draws: pages of rows, the selection, and scroll position.
* **Thumbnails** travel as bytes over a custom `leoht://` URI scheme served from the engine's
  cache (no base64, no JSON), with HTTP caching headers; stale requests are cancelled by
  generation, exactly as egui does.
* **No component library.** Plain React components and hand-written CSS using Apple's system
  font, colours that follow light and dark mode, and native-sized controls. A component library
  (MUI, Chakra, Radix themes) would bring its own look, which is the opposite of a Mac look, and
  hundreds of kilobytes; the screen needs about ten components. Virtualisation uses
  `@tanstack/react-virtual` (MIT, headless, about 15 KB), so the page has a few hundred elements
  even for 100,000 photos.
* **Accessibility** uses ARIA roles the web view maps to macOS accessibility: `tree`/`treeitem`
  for folders, `grid`/`gridcell` with `aria-activedescendant` for photos, `status` for the footer.
* **Vibrancy (translucent sidebar) is not used.** In Tauri it needs a transparent window plus
  `macOSPrivateApi`, a private Apple API that the Mac App Store rejects. The window uses an overlay
  title bar instead. Revisit if Tauri gains a public API for it.
* **Licences.** The shipped JavaScript is all permissive (checked in CI by
  `scripts/check-licenses.mjs`). Five Rust crates are MPL-2.0 (weak, file-level copyleft: changes
  to those files must be published; use inside closed or commercial products is allowed). They are
  listed as exceptions in `deny.toml`, marked "pending Keith's decision":

  | Crate | Why it is in the build | Where it runs |
  |---|---|---|
  | `cssparser` 0.38 | Tauri's build step parses the app's HTML to inject its script and security rules (via `dom_query` in `tauri-utils`, used by `tauri-build` and the `tauri-codegen` macro) | build time only (not found in the finished program) |
  | `cssparser-macros` 0.7 | a procedural macro of `cssparser` | build time only |
  | `selectors` 0.41 | CSS selector matching for the same `dom_query` | build time only |
  | `dtoa-short` 0.3 | number printing inside `cssparser` | build time only |
  | `option-ext` 0.2 | a tiny `Option` helper used by `dirs-sys`, which Tauri uses to find the standard folders (app data, cache) | compiled into the app |

  Only `option-ext` ships. Replacing it would mean patching `dirs-sys`, so the ask is: accept it
  (MPL permits it) or stop the proof there. The four build-time crates do not ship.

## Consequences
* Good: a far nicer UI for the same effort; one UI for every platform; web skills and tools
  (Testing Library, Vitest) for the drawing code; the Swift UI (Phase 5b) is no longer needed.
* Bad / costs: a second language and toolchain (Node.js and npm) in the build; a web view's memory
  (several WebKit processes) on top of the engine; WebKitGTK on Linux is the weakest of the three
  web views; frame pacing depends on the system web view, not on us.
* Follow-ups if accepted: port the remaining egui screens (viewer, settings) one PR at a time;
  then remove `crates/leoht-ui`; real VoiceOver and wide-gamut display checks on Keith's Mac;
  Keith's decision on the MPL exceptions; Developer ID signing when trials go public.
