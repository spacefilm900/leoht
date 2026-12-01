//! The model behind every Leoht front end: what is shown and what each action does, as plain data
//! and pure functions.
//!
//! This crate must never depend, even indirectly, on a GUI toolkit: `cargo xtask check-ui-boundary`
//! enforces it (ADR-0010). The egui front end (`leoht-ui`) draws what is described here, and a
//! later native front end would draw the same thing. Everything exposed here is plain data
//! (strings, numbers, enums, vectors) so it can cross a language boundary.
//!
//! The crate is empty on purpose at this point: the boundary check lands first, so that nothing
//! added later can break the rule unnoticed. The string table, the error and empty-state tables,
//! the action and key table, preferences, grid layout, the `BrowseSource` trait and the folder-tree
//! model follow in small steps (`docs/process/phase-2-plan.md`, PRs 4 and 6).
