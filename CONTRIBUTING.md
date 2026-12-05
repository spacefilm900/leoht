# Contributing

Leoht is built by humans and AI agents working from specs. Everything goes through GitHub Issues and Pull Requests.

1. **Pick or open an Issue** (use the "Agent task" template; see `docs/process/task-dispatch-template.md`).
2. **Branch**: `phase-N/short-description`. Keep PRs small and focused (one concern, ideally < 400 changed lines).
3. **Run `cargo xtask ci`** before pushing. It runs the required CI checks (fmt, clippy, tests, docs, cargo-deny, file sizes); install cargo-deny once with `cargo install cargo-deny --locked`. It works from any folder in the repo.
4. **Open a PR** with a conventional-commit title (`feat(scan): detect HEIC files`) and complete the checklist in the template.
5. **CodeRabbit reviews every PR**, including stacked ones whose base is not `main`. Automatic reviews skip drafts and PRs whose title contains `WIP` or `DO NOT REVIEW`. Address or reply to each comment. A human (Keith) approves merges at phase gates.
6. **Standards** are in `docs/adr/0003-code-quality-standards.md`. Clean-room rules are in `CLEAN_ROOM.md`.
7. **Agent practices** for implementation and debugging are in `docs/process/agent-practices/`: evidence before a completion claim, root-cause debugging, and test-first development as adapted for Leoht.

By contributing you agree your contribution is licensed under the MIT licence of this repository.
