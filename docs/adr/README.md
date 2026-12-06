# Architecture Decision Records

One short Markdown file per significant decision, in [MADR](https://adr.github.io/madr/) style.
Spec first, code second: a decision that shapes more than one crate gets an ADR **before** the code lands.

| ADR | Title | Status |
|-----|-------|--------|
| [0001](0001-data-model.md) | Data model: photos, folders, albums, edit recipes | Accepted (2026-11-27) |
| [0002](0002-sidecar-format.md) | Sidecar format: `.leoht.json` | Accepted (2026-11-27) |
| [0003](0003-code-quality-standards.md) | Code-quality standards | Accepted (2026-11-27) |
| [0004](0004-image-format-support-strategy.md) | Image format support strategy (Phase 1) | Accepted (2026-11-27) |
| [0005](0005-licensing-and-commercial-readiness.md) | Licensing and commercial readiness | Accepted (2026-11-27) |
| [0006](0006-library-layout-and-scanning.md) | Library layout and scanning rules (Phase 1) | Accepted (2026-11-28) |
| [0007](0007-watching-the-library.md) | Watching the library for changes (Phase 1) | Accepted (2026-11-29) |
| [0008](0008-trial-build-packaging.md) | How early trials are built and packaged (Gt-LIB, Phase 1) | Accepted (2026-11-29) |
| [0009](0009-thumbnail-decoding-memory.md) | Thumbnail decoding stays within a memory budget (Phase 1) | Proposed (code merged with PR #14; the ADR still awaits Keith's acceptance) |
| [0010](0010-ui-architecture.md) | UI architecture: egui first (chosen for speed), a pure model crate, a CI boundary check, and a native Swift UI later (Phase 5b) | Accepted (Keith, 2026-12-01) |
| [0011](0011-react-tauri-ui.md) | UI built with React and Tauri v2 instead of egui now and Swift later | Proposed (draft from the LM-9 proof; Keith decides) |

Statuses: **Proposed** → **Accepted** (Keith approves via PR; see `docs/process/phase-gates.md`)
→ optionally **Superseded by ADR-NNNN**. Never edit an Accepted ADR's decision; write a new one that supersedes it.
Start from [0000-template.md](0000-template.md).
