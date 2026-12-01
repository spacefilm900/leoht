# Usability review (periodic, by an AI agent, published as part of the case study)

Status: **accepted 2026-12-01** with the Phase 2 plan (Keith, t77u); process agreed in outline by Keith (t74u: "we will perform a periodic usability
review, by you or another AI"). Requirement: **FR-FND-15** (easy to understand and use). Check kind: `usability`
([`functional-spec.md`](../spec/functional-spec.md#2-how-to-read-this-specification)).

## What it is for, and what it is not
Leoht should be easy to understand and use by someone opening it for the first time, without documentation. Tests can check some of that mechanically (plain wording
lint, complete error and empty-state tables, a visible route for every action; FR-FND-15 `Auto`), but not whether a screen *makes sense*. This review fills that gap with a structured, repeatable look at
the real screens, and it records what it finds so the project's usability work is visible in the case study.

**Honest limits.** An AI review is a **heuristic evaluation and a simulated walkthrough, not user research**. It cannot feel slowness, see a real Retina screen, hear VoiceOver or be surprised the way a person is, and it can state things that are not in the screenshots. So:
it never replaces Keith's trial feedback (his chat feedback and `Judge` answers stay the evidence of record), and until trials open to other people (signing is required first), no real first-time user has been
observed; this is said in every review report. Findings are **verified before they are logged** (section "Checks on the reviewer").

## Who reviews
* **Leoht Master**, or **another AI agent** acting as an independent reviewer. For each slice, the agent that **built** the UI does not review it alone: the reviewer is given the task list, the screenshots and the heuristics, **not the source code**, so it sees what a newcomer sees. The report names the reviewer ("Master", or the agent and brief used) so the case study can compare reviewers.
* **Keith** gives feedback by chat while he tries a trial; Master logs it as findings with source "Keith". It is not a review step and is never overruled by one.

## When
| Moment | Review | Gate effect |
|---|---|---|
| **Before each trial hand-off** (Gt-BRW-1, -2, -3, and every later trial) | Full review of the slice's task flows | No open *blocker* or *major* finding unless Keith accepted it on the trial issue; the report is linked from the trial issue |
| **After Keith's trial verdict** | Short re-review: his feedback logged, earlier findings re-checked | Fixed findings are marked fixed with the build that fixed them |
| **At each phase exit (Gn)** | Full review of all task flows on the whole phase, including a fresh pass by a reviewer who has not seen the earlier reports | Same pass rule; the summary goes into the quality report and narrative (FR-FND-13) |
| **After a large UI change** (a new screen, a reworked flow) | A focused review of the changed flows | As above |

## Inputs the reviewer gets
1. The **task list** for the slice (below) and the sample library (generated; no real photos in committed screenshots).
2. A **walkthrough capture**: a numbered screenshot for every step of every task flow, at 1x and 2x, light and dark, plus a log of the key and pointer events that moved between steps. The capture is produced by the app itself (`--walkthrough <script>`, an extension of the `--smoke` mode planned in ADR-0010 section 10) so that it is repeatable and comparable between builds.
3. The **error and empty-state catalogue** from the model (every state the user can reach), rendered once each.
4. The previous reports and the findings log, so the reviewer can check what was fixed. This item is given to the **re-review** of earlier findings and is **withheld from the fresh reviewer** at the phase-exit review, who sees items 1 to 3 only.

## Phase 2 task flows (the starting list)
| # | Task (first-time user, no help) | Slice |
|---|---|---|
| U1 | Start the app and open a folder of photos | A |
| U2 | Find a particular photo by browsing folders and the grid | A |
| U3 | Change how big the thumbnails are | A |
| U4 | Understand a photo that cannot be shown (damaged, not supported) | A |
| U5 | Recover from a problem (folder moved, permission denied, empty folder) | A |
| U6 | Open a photo large, go to the next, zoom in, get back | B |
| U7 | Find out where a photo is on disk and when it was taken | B |
| U8 | Do U1 to U7 using the keyboard only | C |
| U9 | Select several photos; know how many are selected | C |
| U10 | Quit, reopen and carry on where you left off | C |

## What the reviewer checks
Heuristics are the widely published usability heuristics of Jakob Nielsen (referred to by name; the wording below is ours) and, where relevant, Apple's Human Interface Guidelines (public). Each finding names the heuristic it breaks.

**A. General usability heuristics**
1. *Visibility of status:* does the app say what it is doing (scanning, loading, nothing to show) and where I am?
2. *Match with the real world:* are words and pictures ones a non-technical person uses?
3. *User control and freedom:* can I back out of anything, and undo what I did by mistake?
4. *Consistency and standards:* does the same thing look and behave the same everywhere, and like other Mac apps?
5. *Error prevention:* does the design stop likely mistakes before they happen?
6. *Recognition rather than recall:* is what I need visible, instead of something to remember?
7. *Flexibility and efficiency:* are there shortcuts for experts that do not get in a newcomer's way?
8. *Minimal design:* is every element earning its place?
9. *Help with errors:* does each error say what happened and what to do, in plain words?
10. *Help and documentation:* could I do the tasks without any? Is help easy to find if not?

**B. Leoht's own bar (FR-FND-15)**
* Plain wording: no internal terms; labels short and specific.
* Discoverable: every action has a visible route; shortcuts are shown beside the action.
* Sensible defaults: first screen has one obvious next step; nothing needs setting up.
* No dead ends: every state has a way forward and a way back; empty states say what to do.
* Clear errors: every error follows "what happened, what to do next".
* First-time success: the task completes without a hint; each hesitation is recorded.

**C. Mac conventions and accessibility** (Apple HIG where relevant; cross-checked with FR-FND-05 and FR-FND-06)
* Menu bar with the standard items, standard shortcuts (Command-comma, Command-W, Command-Q, Command-Z), window behaviour (full screen, resize, restore), appearance following the system.
* Keyboard reachability, a visible focus ring, text size and contrast, reduced motion.
* **Known gap, by design:** the egui UI (ADR-0010) does not look or behave like a native Mac app. Findings of this kind are logged with the tag `mac-native` and **not** counted against the egui UI's pass rule; they become the checklist for the native Swift UI (FR-MAC-09, Phase 5b).

## How a review is done
1. **Cognitive walkthrough of each task flow.** At every step the reviewer answers four questions: Will a newcomer know what to try? Will they see the control? Will they connect it with their goal? Will they understand the feedback? A "no" is a finding.
2. **Heuristic sweep** of every distinct screen and state in the catalogue against sections A to C.
3. **Task timing by step count:** number of steps and any step that needs a hint; compared with the previous build.
4. **Report** in `docs/process/usability/reviews/<date>-<slice>.md` from the template below.

## Findings: how they are logged and tracked
One table, [`usability/findings.md`](usability/findings.md), with a stable ID per finding (`UX-001` and up, never reused). Fields:
`ID`, `Found in` (build or slice), `Task flow`, `Where` (screenshot name), `Heuristic`, `Source` (Master, other AI agent, Keith, test), `Severity`, `What a newcomer experiences`, `Suggested fix`, `Status`, `Fixed in` (PR) or `Reason`.

| Severity | Meaning |
|---|---|
| **Blocker** | A first-time user cannot finish a task, or loses data or trust |
| **Major** | The task can be finished, but only after real confusion or a wrong turn |
| **Minor** | Slows or irritates; no wrong turn |
| **Polish** | Cosmetic or wording that could be nicer |

Status: *open*, *fixed* (with the PR), *accepted* (Keith decided to leave it, reason recorded), *deferred* (to a named later phase) or *not a problem* (with the reason, so it is not re-raised). Blockers and majors are fixed or explicitly accepted by Keith before a trial hand-off or a phase exit; minors and polish are tracked and fixed in batches. Fixes go through normal PRs (CI OK, CodeRabbit) and cite the finding ID.

## Checks on the reviewer
* **Evidence required:** every finding cites a screenshot or step. A finding without evidence is dropped.
* **Master verifies** each finding against the build before logging it (reproduce it, or read the screenshot); a finding that does not reproduce is recorded as *not a problem* with the reason.
* **Source is recorded**, so the case study can later compare what the AI review caught, what Keith caught and what tests caught, and say honestly which kind of problem each was good at.
* **No invented users:** the report states plainly that it is a heuristic review; it does not claim "users said".

## Publishing (part of the case study)
* Each review report and the findings log are committed under `docs/process/usability/` and linked from the trial issue.
* At each phase exit the quality report (FR-FND-13) and the narrative carry: number of reviews, findings by severity and source, how many are fixed, accepted and open, what the AI review found that tests missed and the reverse, what Keith found that the review missed, and what changed in the UI because of it.
* Screenshots committed here come only from the generated sample library, are small PNGs with no embedded metadata, and pass `cargo xtask check-privacy`. Keith's own photos never appear in a committed screenshot.

## Wiring into the process
* **Trial plans** ([`trials/gt-brw.md`](trials/gt-brw.md)): readiness for each trial includes a usability review with no open blocker or major.
* **Sub-phase exits** ([`phase-2-plan.md`](phase-2-plan.md)): each slice has a review-and-fixes PR before the trial hand-off; sub-phase 2.6 has the exit review.
* **Phase exit checklist** ([`phase-gates.md`](phase-gates.md)): an item for the usability review.
* **Sizing:** counted in the PR plan (one review-and-fixes PR per slice), not hidden.

## Report template
```
# Usability review: <slice or phase>, <date>
Reviewer: <Master | agent and brief>    Build: <version or commit>    Inputs: <walkthrough capture id>
Limits: heuristic review by an AI agent, not user research; no real first-time user observed yet.
## Task flows: result per flow (completed without a hint / with hesitation / not completed) and step counts
## Findings: IDs added or changed (link to findings.md)
## What got better since the last review
## What the review could not judge
## Verdict: blockers open: n, majors open: n; ready for hand-off / exit: yes or no (and why)
```
