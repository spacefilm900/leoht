//! How a folder's photos are ordered. Plain data, shared by preferences, queries and the UI.

use serde::{Deserialize, Serialize};

/// What photos (or folders) are ordered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    /// File name, ignoring upper and lower case.
    Name,
    /// Last-modified time.
    Date,
    /// File size.
    Size,
}

impl SortKey {
    /// Every key, in the order a menu lists them.
    pub const ALL: [Self; 3] = [Self::Name, Self::Date, Self::Size];
}

/// An ordering: a key and a direction. Ties are always broken by path, ascending, so the order
/// is the same on every run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Sort {
    /// What to order by.
    pub key: SortKey,
    /// Largest, newest or last first.
    pub descending: bool,
}

impl Default for Sort {
    /// By name, A to Z: the order Finder opens in.
    fn default() -> Self {
        Self {
            key: SortKey::Name,
            descending: false,
        }
    }
}
