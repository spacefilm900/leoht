//! Remembered view state (FR-BRW-11): last folder, scroll anchor, photo size, sort order, panel.
//!
//! Only app preferences live here, never anything about a photo, and never inside a library
//! folder. This module turns them into text and back; where the file lives and the atomic
//! write belong to the front end (ADR-0010 section 9).
//!
//! Reading never fails: a missing, damaged or hand-edited file gives the defaults for whatever
//! could not be understood, field by field, so deleting the file (or one line of it) is always a
//! safe fix.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::sort::Sort;

/// Smallest photo size in the grid, in points.
pub const TILE_SIZE_MIN: u32 = 64;
/// Largest photo size in the grid, in points.
pub const TILE_SIZE_MAX: u32 = 512;
/// The size the grid starts with. A first guess, to be tuned while it is tried (the plan asks
/// for Keith's view on tile shape and spacing).
pub const TILE_SIZE_DEFAULT: u32 = 160;
/// The format version written to the file.
const VERSION: u64 = 1;

/// What the app remembers between runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    /// The folder last opened, as the operating system writes it.
    pub last_folder: Option<String>,
    /// The folder selected inside it, library-relative (empty text is the top folder).
    pub selected_folder: Option<String>,
    /// The photo at the top of the grid, library-relative. A path, not a position, so the view
    /// does not jump when photos are added above it.
    pub scroll_anchor: Option<String>,
    /// Photo size in the grid, in points; always within the minimum and maximum.
    pub tile_size: u32,
    /// How photos are ordered.
    pub sort: Sort,
    /// Whether the folder list is shown.
    pub sidebar_visible: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            last_folder: None,
            selected_folder: None,
            scroll_anchor: None,
            tile_size: TILE_SIZE_DEFAULT,
            sort: Sort::default(),
            sidebar_visible: true,
        }
    }
}

/// `object[key]` as a `T`, or `None` if it is missing or the wrong shape.
fn field<T: DeserializeOwned>(object: &Map<String, Value>, key: &str) -> Option<T> {
    serde_json::from_value(object.get(key)?.clone()).ok()
}

impl Preferences {
    /// Reads preferences from text. Never fails; anything not understood is the default.
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        let defaults = Self::default();
        let Ok(Value::Object(object)) = serde_json::from_str::<Value>(text) else {
            return defaults;
        };
        Self {
            last_folder: field(&object, "last_folder"),
            selected_folder: field(&object, "selected_folder"),
            scroll_anchor: field(&object, "scroll_anchor"),
            tile_size: field::<u32>(&object, "tile_size").map_or(defaults.tile_size, |s| {
                s.clamp(TILE_SIZE_MIN, TILE_SIZE_MAX)
            }),
            sort: field(&object, "sort").unwrap_or(defaults.sort),
            sidebar_visible: field(&object, "sidebar_visible").unwrap_or(defaults.sidebar_visible),
        }
    }

    /// The text to save.
    #[must_use]
    pub fn to_json(&self) -> String {
        let value = json!({
            "version": VERSION,
            "last_folder": self.last_folder,
            "selected_folder": self.selected_folder,
            "scroll_anchor": self.scroll_anchor,
            "tile_size": self.tile_size,
            "sort": self.sort,
            "sidebar_visible": self.sidebar_visible,
        });
        // A `Value` always serialises; the fallback keeps the function total without a panic.
        serde_json::to_string_pretty(&value).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "prefs_tests.rs"]
mod tests;
