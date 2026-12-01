# How we built the viewer and grid (Phase 2, in progress)

* Dates: 2026-12-01 → (open)
* Agents/roles involved: Leoht Master (coordinator), executor agents working on a clone of the public repo
* PRs / issues: planning PR #18 (merged 2026-12-01 after Keith's go-ahead). Spike PRs of sub-phase 2.0 follow.

_Progress note, updated with each Phase 2 PR. It becomes the Phase 2 narrative at the phase exit (Gn)._

## Goal
Phase 2 delivers a basic viewer: folder tree mirroring the disk, thumbnail grid, lightbox, simple navigation, with UI and
performance tests (`LEOHT_PLAN.md`). Keith asked, on seeing Phase 1 finished, "When do we see the UI?", so the plan is built
around an early trial on his own photos.

## What we did
### Planning (2026-12-01)
* Read what the Phase 1 engine offers a UI and what it lacks (windowed queries, on-demand thumbnails, a "which folders changed"
  report, a view decode): [`phase-2-plan.md`](../phase-2-plan.md).
* Checked UI toolkit candidates against licences, Rust version and accessibility, and wrote ADR-0010 (Proposed): a pure
  `leoht-ui-model` crate plus a thin egui app, with background threads, generation numbers and a virtualised grid.
* Wrote the test strategy and the trial plan (Gt-BRW-1 to -3); all claims that depend on the real toolkit are marked unverified until
  the first spike.

### Keith's decisions on the plan (2026-12-01, t70u to t74u)
* **egui first, native Mac UI later.** Keith's design goal is that the Mac version ultimately feels Mac-native, and egui does not.
  He agreed egui is the quickest way to see his photos (and it runs on Windows), and chose to add a named later phase (5b) with a
  native Swift UI on the same Rust engine: "creating a new UI layer would be a good test" of his software-engineering goal
  (engine and UI separation). The success measure is that the second UI needs no engine changes, or that the leaks are found and
  documented. ADR-0010 now says that egui was chosen for speed, not for native feel, and sketches the Rust-to-Swift boundary
  (a C ABI or a UniFFI-style layer), left as an open choice for Phase 5b.
* **The separation is enforced, not just intended:** a CI check (`cargo xtask check-ui-boundary`, from Phase 2.1) fails if the
  model or an engine crate depends on egui or any GUI crate.
* **A new requirement, FR-FND-15 "Easy to understand and use"**, with automatic checks (string and error tables, no dead ends)
  and a judged check. Keith asked for it directly.
* **A periodic usability review** by an AI agent at each trial and at phase exit, in addition to Keith's own feedback:
  [`usability-review.md`](../usability-review.md), with findings logged in [`usability/findings.md`](../usability/findings.md).
  We say plainly that an AI review stands in for first-time users and is not research with real people.
* **Sizing:** from about 27 to about 30 PRs, the increase being one usability review-and-fixes PR per slice; the first trial is now
  about eleven PRs away (was ten).

## Prompts and agent patterns
_To be filled in as the phase proceeds._ The planning brief asked for: a plan tied to FR ids, a Proposed ADR, a test strategy and
a trial plan, planning only, no merge; the revision brief listed Keith's four decisions as numbered points.

## Decisions and human gates
Decided (t70u to t74u): items above. Decided on 2026-12-01 (t75u to t77u): the early thin slice first (Keith asked why the simple version first and what it avoids, was told it avoids waiting for the scalable engine at the price of some throw-away code and a limit of roughly 20,000 photos in the first trial, and accepted); HEIC photos as placeholder tiles ("accepted on hEIC"); his real folder opened in place and read-only with the samples as the fall-back; the two-row prefetch margin. He then said "that's okay. Go ahead on that basis.", which cleared gate Gx-arch (ADR-0010 Accepted) and let #18 and the status note #17 be merged.
Gates ahead: Gt-BRW-1 to -3, Gx-ux, Gn.

## What worked
_Open._
## Surprises
_Open._ (One so far: the amount of UI behaviour that is already decidable without a window, which is what makes the second UI plausible.)
## What went wrong
_Open._ One correction during planning: ADR-0009's row in the ADR index was first marked Accepted by mistake; Keith's go-ahead to merge a
PR is not an ADR acceptance, so it was put back to Proposed.
## Numbers
_Open._
## Lessons for the next phase
_Open._
