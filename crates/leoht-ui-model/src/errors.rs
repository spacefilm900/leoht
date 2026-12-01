//! The error table: every way things can go wrong, in words a person can use (FR-FND-15).
//!
//! Each [`ErrorKind`] has a title (what happened), a plain explanation (why, as far as we know)
//! and a next step (what to do), plus one [`Action`] to offer as the way forward. Nothing here
//! shows a code or a bare path, and a photo that cannot be drawn gets a placeholder that says
//! why, never a blank tile (FR-BRW-10).

use leoht_core::{DamageKind, FormatSupport, PhotoFormat};

use crate::actions::Action;
use crate::strings::Str;

/// A way things can go wrong that the user may see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// The chosen folder does not exist (any more).
    FolderMissing,
    /// The chosen folder exists but may not be read.
    FolderNotReadable,
    /// Looking through the folder stopped before the end.
    ScanFailed,
    /// Leoht's own working files could not be opened.
    WorkspaceUnavailable,
    /// A photo that was listed is no longer there.
    PhotoMissing,
    /// Anything not covered by a kind of its own.
    Unexpected,
    /// An iPhone (HEIC) photo, which the trial does not draw (SQ-1).
    UnsupportedHeic,
    /// A recognised kind of photo this version cannot draw.
    UnsupportedFormat,
    /// A zero-byte file.
    DamagedEmpty,
    /// The contents do not match the file name.
    DamagedMismatch,
    /// The start of the file cannot be read.
    DamagedStart,
    /// The photo is larger than the safety limits.
    TooLarge,
    /// The file could not be opened or read.
    Unreadable,
    /// The picture data is broken part-way.
    DamagedPicture,
}

/// What the user is told about one kind of error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErrorInfo {
    /// What happened, in a few words.
    pub title: Str,
    /// Why, in plain words.
    pub explanation: Str,
    /// What to do next, in plain words.
    pub next_step: Str,
    /// The way forward offered as a button (always an action in the action table).
    pub action: Action,
}

impl ErrorKind {
    /// Every kind, for tests and for the usability review's catalogue of states.
    pub const ALL: [Self; 14] = [
        Self::FolderMissing,
        Self::FolderNotReadable,
        Self::ScanFailed,
        Self::WorkspaceUnavailable,
        Self::PhotoMissing,
        Self::Unexpected,
        Self::UnsupportedHeic,
        Self::UnsupportedFormat,
        Self::DamagedEmpty,
        Self::DamagedMismatch,
        Self::DamagedStart,
        Self::TooLarge,
        Self::Unreadable,
        Self::DamagedPicture,
    ];

    /// This kind's row in the table.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "a table: one short row per kind")]
    pub const fn info(self) -> ErrorInfo {
        let (title, explanation, next_step, action) = match self {
            Self::FolderMissing => (
                Str::FolderMissingTitle,
                Str::FolderMissingWhy,
                Str::FolderMissingNext,
                Action::OpenFolder,
            ),
            Self::FolderNotReadable => (
                Str::FolderNotReadableTitle,
                Str::FolderNotReadableWhy,
                Str::FolderNotReadableNext,
                Action::OpenFolder,
            ),
            Self::ScanFailed => (
                Str::ScanFailedTitle,
                Str::ScanFailedWhy,
                Str::ScanFailedNext,
                Action::TryAgain,
            ),
            Self::WorkspaceUnavailable => (
                Str::WorkspaceUnavailableTitle,
                Str::WorkspaceUnavailableWhy,
                Str::WorkspaceUnavailableNext,
                Action::TryAgain,
            ),
            Self::PhotoMissing => (
                Str::PhotoMissingTitle,
                Str::PhotoMissingWhy,
                Str::PhotoMissingNext,
                Action::TryAgain,
            ),
            Self::Unexpected => (
                Str::UnexpectedTitle,
                Str::UnexpectedWhy,
                Str::UnexpectedNext,
                Action::TryAgain,
            ),
            Self::UnsupportedHeic => (
                Str::UnsupportedHeicTitle,
                Str::UnsupportedHeicWhy,
                Str::UnsupportedHeicNext,
                Action::RevealInFinder,
            ),
            Self::UnsupportedFormat => (
                Str::UnsupportedFormatTitle,
                Str::UnsupportedFormatWhy,
                Str::NextOtherApp,
                Action::RevealInFinder,
            ),
            Self::DamagedEmpty => (
                Str::DamagedEmptyTitle,
                Str::DamagedEmptyWhy,
                Str::NextAnotherCopy,
                Action::RevealInFinder,
            ),
            Self::DamagedMismatch => (
                Str::DamagedMismatchTitle,
                Str::DamagedMismatchWhy,
                Str::NextAnotherCopy,
                Action::RevealInFinder,
            ),
            Self::DamagedStart => (
                Str::DamagedStartTitle,
                Str::DamagedStartWhy,
                Str::NextAnotherCopy,
                Action::RevealInFinder,
            ),
            Self::TooLarge => (
                Str::TooLargeTitle,
                Str::TooLargeWhy,
                Str::NextOtherApp,
                Action::RevealInFinder,
            ),
            Self::Unreadable => (
                Str::UnreadableTitle,
                Str::UnreadableWhy,
                Str::UnreadableNext,
                Action::RevealInFinder,
            ),
            Self::DamagedPicture => (
                Str::DamagedPictureTitle,
                Str::DamagedPictureWhy,
                Str::NextAnotherCopy,
                Action::RevealInFinder,
            ),
        };
        ErrorInfo {
            title,
            explanation,
            next_step,
            action,
        }
    }

    /// The placeholder kind for a damaged file, from the reason the scan recorded (FR-LIB-10).
    /// Every [`DamageKind`] has one: a new reason will not compile until it is given words.
    #[must_use]
    pub const fn from_damage(kind: DamageKind) -> Self {
        match kind {
            DamageKind::Empty => Self::DamagedEmpty,
            DamageKind::ContentMismatch => Self::DamagedMismatch,
            DamageKind::UnreadableHeader => Self::DamagedStart,
            DamageKind::TooLarge => Self::TooLarge,
            DamageKind::Unreadable => Self::Unreadable,
            DamageKind::DecodeFailed => Self::DamagedPicture,
        }
    }

    /// The placeholder for a photo this build cannot draw, or `None` if it can. HEIC has its own
    /// wording (SQ-1); other formats that are only detected share one.
    #[must_use]
    pub fn for_format(format: PhotoFormat) -> Option<Self> {
        match (format, format.support()) {
            (PhotoFormat::Heic, _) => Some(Self::UnsupportedHeic),
            (_, FormatSupport::DetectOnly) => Some(Self::UnsupportedFormat),
            _ => None,
        }
    }

    /// True for kinds shown on a single tile rather than as a message for the whole screen.
    #[must_use]
    pub const fn is_tile(self) -> bool {
        !matches!(
            self,
            Self::FolderMissing
                | Self::FolderNotReadable
                | Self::ScanFailed
                | Self::WorkspaceUnavailable
                | Self::PhotoMissing
                | Self::Unexpected
        )
    }
}

#[cfg(test)]
#[path = "errors_tests.rs"]
mod tests;
