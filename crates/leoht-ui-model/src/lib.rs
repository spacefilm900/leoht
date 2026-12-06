//! The model behind every Leoht front end: what is shown and what each action does, as plain data
//! and pure functions.
//!
//! This crate must never depend, even indirectly, on a GUI toolkit: `cargo xtask check-ui-boundary`
//! enforces it (ADR-0010). The egui front end (`leoht-ui`) draws what is described here, and a
//! later native front end would draw the same thing. Everything exposed here is plain data
//! (strings, numbers, enums, vectors) so it can cross a language boundary.
//!
//! * [`strings`]: every word the user can read, with the plain-wording lint (FR-FND-12, FR-FND-15).
//! * [`actions`] and [`keys`]: the one table of what can be done, where, and by which key.
//! * [`errors`] and [`empty_states`]: what the user sees when something is wrong or missing, each
//!   with a plain explanation and a way forward (FR-FND-15, FR-BRW-10).
//! * [`prefs`]: remembered view state (FR-BRW-11).
//! * [`grid`]: grid layout arithmetic, with no drawing (FR-BRW-02).
//! * [`source`]: the [`BrowseSource`] trait the UI reads photos through, and a fake for tests.
//!
//! * [`tree`]: the folder tree, its counts and order, what is open and selected, and the keys
//!   that move through it, with changes applied in place (ADR-0010 section 5, FR-BRW-01).
//! * [`display_folder_name`]: the name shown for a folder, matching Finder on macOS (UX-012).

pub mod actions;
pub mod display;
pub mod empty_states;
pub mod errors;
pub mod grid;
pub mod keys;
pub mod prefs;
pub mod sort;
pub mod source;
pub mod strings;
pub mod tree;

pub use actions::{Action, ActionInfo, Menu, Route, Scope};
pub use display::display_folder_name;
pub use errors::{ErrorInfo, ErrorKind};
pub use keys::{Key, KeyName};
pub use sort::{Sort, SortKey};
pub use source::{BrowseSource, FolderEntry, PhotoEntry, SourceError};
pub use strings::Str;
pub use tree::{FolderStat, FolderTree, TreeDelta, TreeEffect, TreeView};
