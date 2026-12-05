//! The action table: everything a person can ask Leoht to do, in one list (ADR-0010 section 8).
//!
//! Key handling, menus, the shortcut sheet and the accessible descriptions are all generated
//! from this table, so they cannot drift apart. Each action says where it works ([`Scope`]),
//! its default [`Key`], and at least one place on screen where it can be found ([`Route`]):
//! nothing is reachable only by a hidden key (FR-FND-15).

use crate::keys::{Key, KeyName};
use crate::strings::Str;

/// Where an action applies: the part of the window that has the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    /// Anywhere in the window.
    Everywhere,
    /// The list of folders.
    Folders,
    /// The grid of photos.
    Grid,
    /// The large view of one photo.
    Viewer,
}

impl Scope {
    /// Every scope, in the order the shortcut sheet lists them.
    pub const ALL: [Self; 4] = [Self::Everywhere, Self::Folders, Self::Grid, Self::Viewer];

    /// The heading for this scope in the shortcut sheet.
    #[must_use]
    pub const fn title(self) -> Str {
        match self {
            Self::Everywhere => Str::SheetEverywhere,
            Self::Folders => Str::SheetFolders,
            Self::Grid => Str::SheetGrid,
            Self::Viewer => Str::SheetViewer,
        }
    }

    /// True if a key bound in `self` would collide with the same key bound in `other`.
    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        self == other || self == Self::Everywhere || other == Self::Everywhere
    }
}

/// A menu in the menu bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Menu {
    /// File.
    File,
    /// Edit.
    Edit,
    /// View.
    View,
    /// Go.
    Go,
    /// Help.
    Help,
}

impl Menu {
    /// The menu's title.
    #[must_use]
    pub const fn title(self) -> Str {
        match self {
            Self::File => Str::MenuFile,
            Self::Edit => Str::MenuEdit,
            Self::View => Str::MenuView,
            Self::Go => Str::MenuGo,
            Self::Help => Str::MenuHelp,
        }
    }
}

/// A place on screen where an action can be found without knowing its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    /// An item in a menu.
    Menu(Menu),
    /// A button or control in the window's toolbar.
    Toolbar,
    /// An item in the right-click menu.
    ContextMenu,
    /// Something visible in the window itself: a button, a disclosure arrow, a tile you can click.
    OnScreen,
}

/// What the action table says about one action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionInfo {
    /// The action itself.
    pub action: Action,
    /// Its short name, for menus and buttons.
    pub label: Str,
    /// A sentence describing it, for screen readers and tooltips.
    pub description: Str,
    /// Where it works.
    pub scope: Scope,
    /// Its default key, if it has one.
    pub key: Option<Key>,
    /// Where it can be found on screen (never empty).
    pub routes: &'static [Route],
}

/// Defines [`Action`] and its table entry together, so no action can lack a row.
macro_rules! actions {
    ($($variant:ident { $label:ident, $help:ident, $scope:ident, $key:expr, $routes:expr })*) => {
        /// Something a person can ask Leoht to do.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[allow(missing_docs, reason = "each variant is described by its table entry")]
        pub enum Action { $($variant,)* }

        impl Action {
            /// Every action, in the order of the table.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// This action's row in the table.
            #[must_use]
            pub fn info(self) -> ActionInfo {
                match self {
                    $(Self::$variant => ActionInfo {
                        action: self,
                        label: Str::$label,
                        description: Str::$help,
                        scope: Scope::$scope,
                        key: $key,
                        routes: $routes,
                    },)*
                }
            }
        }
    };
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "table entries are `Option<Key>`; `None` means no key"
)]
const fn plain(name: KeyName) -> Option<Key> {
    Some(Key::plain(name))
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "table entries are `Option<Key>`; `None` means no key"
)]
const fn command(name: KeyName) -> Option<Key> {
    Some(Key::command(name))
}

const fn ch(c: char) -> KeyName {
    KeyName::Char(c)
}

actions! {
    OpenFolder { OpenFolderLabel, OpenFolderHelp, Everywhere, command(ch('o')), &[Route::Menu(Menu::File), Route::OnScreen] }
    OpenSamples { OpenSamplesLabel, OpenSamplesHelp, Everywhere, None, &[Route::Menu(Menu::File), Route::OnScreen] }
    Quit { QuitLabel, QuitHelp, Everywhere, command(ch('q')), &[Route::Menu(Menu::File)] }
    RevealInFinder { RevealInFinderLabel, RevealInFinderHelp, Everywhere, command(ch('r')), &[Route::Menu(Menu::File), Route::ContextMenu] }
    ShowShortcuts { ShowShortcutsLabel, ShowShortcutsHelp, Everywhere, command(ch('/')), &[Route::Menu(Menu::Help), Route::Toolbar] }
    TryAgain { TryAgainLabel, TryAgainHelp, Everywhere, None, &[Route::OnScreen] }
    LargerTiles { LargerTilesLabel, LargerTilesHelp, Everywhere, command(ch('+')), &[Route::Menu(Menu::View), Route::Toolbar] }
    SmallerTiles { SmallerTilesLabel, SmallerTilesHelp, Everywhere, command(ch('-')), &[Route::Menu(Menu::View), Route::Toolbar] }
    FocusNext { FocusNextLabel, FocusNextHelp, Everywhere, plain(KeyName::Tab), &[Route::Menu(Menu::Go)] }
    FocusPrevious { FocusPreviousLabel, FocusPreviousHelp, Everywhere, Some(Key::plain(KeyName::Tab).with_shift()), &[Route::Menu(Menu::Go)] }
    ExpandFolder { ExpandFolderLabel, ExpandFolderHelp, Folders, plain(KeyName::Right), &[Route::OnScreen] }
    CollapseFolder { CollapseFolderLabel, CollapseFolderHelp, Folders, plain(KeyName::Left), &[Route::OnScreen] }
    PreviousFolder { PreviousFolderLabel, PreviousFolderHelp, Folders, plain(KeyName::Up), &[Route::OnScreen] }
    NextFolder { NextFolderLabel, NextFolderHelp, Folders, plain(KeyName::Down), &[Route::OnScreen] }
    MoveLeft { MoveLeftLabel, MoveLeftHelp, Grid, plain(KeyName::Left), &[Route::OnScreen] }
    MoveRight { MoveRightLabel, MoveRightHelp, Grid, plain(KeyName::Right), &[Route::OnScreen] }
    MoveUp { MoveUpLabel, MoveUpHelp, Grid, plain(KeyName::Up), &[Route::OnScreen] }
    MoveDown { MoveDownLabel, MoveDownHelp, Grid, plain(KeyName::Down), &[Route::OnScreen] }
    SelectFirst { SelectFirstLabel, SelectFirstHelp, Grid, plain(KeyName::Home), &[Route::Menu(Menu::Go)] }
    SelectLast { SelectLastLabel, SelectLastHelp, Grid, plain(KeyName::End), &[Route::Menu(Menu::Go)] }
    SelectAll { SelectAllLabel, SelectAllHelp, Grid, command(ch('a')), &[Route::Menu(Menu::Edit)] }
    DeselectAll { DeselectAllLabel, DeselectAllHelp, Grid, Some(Key::command(ch('a')).with_shift()), &[Route::Menu(Menu::Edit)] }
    OpenPhoto { OpenPhotoLabel, OpenPhotoHelp, Grid, plain(KeyName::Return), &[Route::OnScreen, Route::ContextMenu] }
    NextPhoto { NextPhotoLabel, NextPhotoHelp, Viewer, plain(KeyName::Right), &[Route::OnScreen, Route::Menu(Menu::Go)] }
    PreviousPhoto { PreviousPhotoLabel, PreviousPhotoHelp, Viewer, plain(KeyName::Left), &[Route::OnScreen, Route::Menu(Menu::Go)] }
    CloseViewer { CloseViewerLabel, CloseViewerHelp, Viewer, plain(KeyName::Escape), &[Route::OnScreen] }
}

/// One line of the shortcut sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetRow {
    /// What the key does.
    pub label: Str,
    /// The key as a Mac writes it.
    pub keys: String,
}

/// One heading of the shortcut sheet and its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetSection {
    /// The part of the window these keys work in.
    pub title: Str,
    /// The lines.
    pub rows: Vec<SheetRow>,
}

/// The shortcut sheet (FR-BRW-03), generated from the table: every action with a key, grouped
/// by where it works. Sections with no keys are left out.
#[must_use]
pub fn shortcut_sheet() -> Vec<SheetSection> {
    shortcut_sheet_for(|_| true)
}

/// The shortcut sheet for a build that can do only the actions `built` accepts, so the sheet
/// never offers a key that does nothing (usability finding UX-003).
#[must_use]
pub fn shortcut_sheet_for(built: impl Fn(Action) -> bool) -> Vec<SheetSection> {
    Scope::ALL
        .into_iter()
        .filter_map(|scope| {
            let rows: Vec<SheetRow> = Action::ALL
                .iter()
                .map(|a| a.info())
                .filter(|info| info.scope == scope && built(info.action))
                .filter_map(|info| {
                    Some(SheetRow {
                        label: info.label,
                        keys: info.key?.display(),
                    })
                })
                .collect();
            (!rows.is_empty()).then(|| SheetSection {
                title: scope.title(),
                rows,
            })
        })
        .collect()
}

/// The action bound to `key` when `focus` has the focus, if any. An action in
/// [`Scope::Everywhere`] works from any focus; a scope-specific action wins over it.
#[must_use]
pub fn action_for_key(key: Key, focus: Scope) -> Option<Action> {
    let matching = |scope_ok: fn(Scope, Scope) -> bool| {
        Action::ALL.iter().copied().find(|a| {
            let info = a.info();
            info.key == Some(key) && scope_ok(info.scope, focus)
        })
    };
    matching(|scope, focus| scope == focus && scope != Scope::Everywhere)
        .or_else(|| matching(|scope, _| scope == Scope::Everywhere))
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
