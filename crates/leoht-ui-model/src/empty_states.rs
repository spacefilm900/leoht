//! The empty-state table: what each screen says when there is nothing to show, and what it
//! offers to do about it (FR-FND-15: no dead ends; the first screen has one obvious thing to do).

use crate::actions::Action;
use crate::strings::Str;

/// A screen with nothing to show yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmptyState {
    /// The first screen: no folder chosen.
    Welcome,
    /// A chosen folder has no photos anywhere inside it.
    LibraryEmpty,
    /// The selected folder has no photos of its own.
    FolderEmpty,
}

/// One button an empty state offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
    /// What the button does.
    pub action: Action,
    /// True for the one obvious thing to do (drawn as the main button).
    pub primary: bool,
}

/// What an empty state says and offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyInfo {
    /// The heading.
    pub title: Str,
    /// One or two sentences saying what to do.
    pub hint: Str,
    /// The buttons, main one first (never empty).
    pub offers: &'static [Offer],
}

impl EmptyState {
    /// Every empty state, for tests and for the usability review's catalogue of states.
    pub const ALL: [Self; 3] = [Self::Welcome, Self::LibraryEmpty, Self::FolderEmpty];

    /// This state's row in the table.
    #[must_use]
    pub const fn info(self) -> EmptyInfo {
        const OPEN: Offer = Offer {
            action: Action::OpenFolder,
            primary: true,
        };
        const SAMPLES: Offer = Offer {
            action: Action::OpenSamples,
            primary: false,
        };
        match self {
            Self::Welcome => EmptyInfo {
                title: Str::WelcomeTitle,
                hint: Str::WelcomeHint,
                offers: &[OPEN, SAMPLES],
            },
            Self::LibraryEmpty => EmptyInfo {
                title: Str::LibraryEmptyTitle,
                hint: Str::LibraryEmptyHint,
                offers: &[OPEN],
            },
            Self::FolderEmpty => EmptyInfo {
                title: Str::FolderEmptyTitle,
                hint: Str::FolderEmptyHint,
                offers: &[OPEN],
            },
        }
    }

    /// The state of the first screen: what a person sees before doing anything.
    pub const FIRST_SCREEN: Self = Self::Welcome;
}

#[cfg(test)]
#[path = "empty_states_tests.rs"]
mod tests;
