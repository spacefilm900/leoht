# Process documentation

How Leoht is built, in public. Per `LEOHT_PLAN.md`, each phase produces working code, tests, documentation **and a narrative of the process**.

| File | What it is |
|------|------------|
| [agentic-workflow.md](agentic-workflow.md) | How agents are used: spec-first, isolated agents, contracts, CI as the referee. |
| [agent-practices/](agent-practices/) | How agents verify, debug and write tests (adapted from three Superpowers skills; the plugin is not installed). |
| [phase-gates.md](phase-gates.md) | Phase entry/exit criteria, human-in-the-loop gates, GitHub Issues/PRs as the coordination surface. |
| [phase-2-plan.md](phase-2-plan.md) | Phase 2 (viewer and grid UI): sub-phases, PR-by-PR plan and sizing, risks, and the decisions Keith made (2026-12-01). |
| [phase-2-test-strategy.md](phase-2-test-strategy.md) | How the UI is tested: model tests, headless interaction tests, snapshots, work counts, performance targets. |
| [usability-review.md](usability-review.md) | The periodic usability review (FR-FND-15): heuristics, task flows, walkthrough screenshots, severities, who reviews and when. Findings are logged in [usability/findings.md](usability/findings.md). |
| [spikes/](spikes/) | Written reports of the Phase 2.0 spikes: each question, the evidence, and a verdict (go, go with changes, stop). |
| [time-boxed-proofs.md](time-boxed-proofs.md) | How a time-boxed proof is run (gates first, measured on CI, draft PR only); first used for LM-9, React + Tauri. |
| [trials/](trials/) | Checklists of the early trials: `gt-lib.md` (published) and `gt-brw.md` (planned, three trials). |
| [trial-checklist-template.md](trial-checklist-template.md) | The checklist every early feature trial (gate Gt) follows, so trials stay very easy to run. |
| [task-dispatch-template.md](task-dispatch-template.md) | The brief every agent task starts from. |
| [review-checklist.md](review-checklist.md) | What reviewers (CodeRabbit and humans) check on every PR. |
| [narratives/](narratives/) | Per-phase "How we built X" write-ups (template + one per finished phase). |
