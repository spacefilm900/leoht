//! From the engine's errors to the error table: what the user is told.

use leoht_library::LibraryError;
use leoht_scan::ScanError;
use leoht_ui_model::ErrorKind;

/// The error-table kind for an engine failure while opening or looking through a folder.
#[must_use]
#[allow(
    unreachable_patterns,
    clippy::match_wildcard_for_single_variants,
    reason = "which variants remain depends on the library's `watch` feature"
)]
pub fn error_kind(error: &LibraryError) -> ErrorKind {
    match error {
        LibraryError::Scan(ScanError::NotADirectory(_)) => ErrorKind::FolderMissing,
        LibraryError::Scan(ScanError::Io { source, .. }) => match source.kind() {
            std::io::ErrorKind::NotFound => ErrorKind::FolderMissing,
            std::io::ErrorKind::PermissionDenied => ErrorKind::FolderNotReadable,
            _ => ErrorKind::ScanFailed,
        },
        LibraryError::Catalog(_)
        | LibraryError::Cache { .. }
        | LibraryError::NoCacheDir
        | LibraryError::CacheInsideLibrary { .. } => ErrorKind::WorkspaceUnavailable,
        LibraryError::Workers(_) => ErrorKind::Unexpected,
        // The file watcher's failure exists only when `leoht-library` is built with its `watch`
        // feature, which another crate in the workspace may switch on.
        _ => ErrorKind::ScanFailed,
    }
}

#[cfg(test)]
mod tests {
    use camino::Utf8PathBuf;

    use super::*;

    fn io(kind: std::io::ErrorKind) -> LibraryError {
        LibraryError::Scan(ScanError::Io {
            path: Utf8PathBuf::from("x"),
            source: std::io::Error::from(kind),
        })
    }

    #[test]
    fn each_engine_failure_maps_to_a_plain_error_kind() {
        let gone = LibraryError::Scan(ScanError::NotADirectory(Utf8PathBuf::from("x")));
        assert_eq!(error_kind(&gone), ErrorKind::FolderMissing);
        assert_eq!(
            error_kind(&io(std::io::ErrorKind::NotFound)),
            ErrorKind::FolderMissing
        );
        assert_eq!(
            error_kind(&io(std::io::ErrorKind::PermissionDenied)),
            ErrorKind::FolderNotReadable
        );
        assert_eq!(
            error_kind(&io(std::io::ErrorKind::TimedOut)),
            ErrorKind::ScanFailed
        );
        assert_eq!(
            error_kind(&LibraryError::NoCacheDir),
            ErrorKind::WorkspaceUnavailable
        );
        let inside = LibraryError::CacheInsideLibrary {
            cache: Utf8PathBuf::from("a"),
            library: Utf8PathBuf::from("b"),
        };
        assert_eq!(error_kind(&inside), ErrorKind::WorkspaceUnavailable);
    }
}
