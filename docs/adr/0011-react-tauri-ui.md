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

## Decision (proposed)
Choose option 2 if the proof's gates pass (see the spike report), because it gives the look Keith
wants on all three platforms from one code base while the engine stays Rust and tested.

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
  `scripts/check-licenses.mjs`). Five Rust crates are MPL-2.0 (weak, file-level copyleft):
  cssparser, cssparser-macros, selectors and dtoa-short run only at build time (Tauri's code
  generator), and option-ext is compiled in (via `dirs`). They are listed as exceptions in
  `deny.toml`, marked "pending Keith's decision". MPL-2.0 allows use in closed or commercial
  products if the MPL files themselves stay open, so this is a flag, not a blocker.

## Consequences
* Good: a far nicer UI for the same effort; one UI for every platform; web skills and tools
  (Testing Library, Vitest) for the drawing code; the Swift UI (Phase 5b) is no longer needed.
* Bad / costs: a second language and toolchain (Node.js and npm) in the build; a web view's memory
  (several WebKit processes) on top of the engine; WebKitGTK on Linux is the weakest of the three
  web views; frame pacing depends on the system web view, not on us.
* Follow-ups if accepted: port the remaining egui screens (viewer, settings) one PR at a time;
  then remove `crates/leoht-ui`; real VoiceOver and wide-gamut display checks on Keith's Mac;
  Keith's decision on the MPL exceptions; Developer ID signing when trials go public.
