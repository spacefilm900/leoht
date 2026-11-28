//! The file facts a rescan compares with the disk.

use std::collections::HashMap;

use leoht_core::RelPath;
use rusqlite::params;

use crate::{Catalog, CatalogError};

/// The file-system facts a rescan compares to decide whether a file changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileState {
    /// Size in bytes.
    pub size_bytes: u64,
    /// Whole seconds of the modification time.
    pub modified_unix_secs: i64,
    /// Nanoseconds of the modification time.
    pub modified_nanos: u32,
}

impl Catalog {
    /// Size and modification time of every indexed file, keyed by path: what an
    /// incremental rescan compares against the disk.
    ///
    /// # Errors
    /// SQLite failure, or a corrupt row.
    pub fn file_states(&self) -> Result<HashMap<RelPath, FileState>, CatalogError> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, size_bytes, modified_unix_secs, modified_nanos FROM photos")?;
        let mut rows = stmt.query([])?;
        let mut out = HashMap::new();
        while let Some(row) = rows.next()? {
            let path: String = row.get(0)?;
            let size: i64 = row.get(1)?;
            let state = FileState {
                size_bytes: u64::try_from(size).unwrap_or(0),
                modified_unix_secs: row.get(2)?,
                modified_nanos: row.get(3)?,
            };
            out.insert(RelPath::new(path)?, state);
        }
        Ok(out)
    }

    /// Like [`Catalog::file_states`], but only for the file `prefix` itself and
    /// everything below the folder `prefix` (an empty prefix means everything).
    /// The change watcher uses it to look at one folder without reading the
    /// whole catalog.
    ///
    /// # Errors
    /// SQLite failure, or a corrupt row.
    pub fn file_states_under(
        &self,
        prefix: &str,
    ) -> Result<HashMap<RelPath, FileState>, CatalogError> {
        if prefix.is_empty() {
            return self.file_states();
        }
        // Paths below `prefix/` sort between "prefix/" and "prefix0" ('0' follows
        // '/'), so this is a range scan on the primary key, no LIKE escaping.
        let mut stmt = self.conn.prepare(
            "SELECT path, size_bytes, modified_unix_secs, modified_nanos FROM photos \
             WHERE path = ?1 OR (path >= ?2 AND path < ?3)",
        )?;
        let low = format!("{prefix}/");
        let high = format!("{prefix}0");
        let mut rows = stmt.query(params![prefix, low, high])?;
        let mut out = HashMap::new();
        while let Some(row) = rows.next()? {
            let path: String = row.get(0)?;
            let size: i64 = row.get(1)?;
            out.insert(
                RelPath::new(path)?,
                FileState {
                    size_bytes: u64::try_from(size).unwrap_or(0),
                    modified_unix_secs: row.get(2)?,
                    modified_nanos: row.get(3)?,
                },
            );
        }
        Ok(out)
    }
}
