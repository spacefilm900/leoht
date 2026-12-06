//! The string table: every word the user can read, in one place (FR-FND-12).
//!
//! UI code never holds a piece of visible text. It holds a [`Str`] and asks for [`Str::text`].
//! That keeps translation possible later and lets one lint ([`lint`]) check every word for the
//! plain-language rules of FR-FND-15: no internal terms, no stray code or path syntax, and a
//! length limit per [`Kind`]. English is the only language that ships.
//!
//! Text with a number in it holds a `{count}` placeholder; [`Str::with_count`] fills it in.

/// Where a piece of text appears, which decides how long it may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A button, menu item or column name: a few words.
    Label,
    /// A heading or one-line summary.
    Title,
    /// A sentence or two of explanation.
    Message,
}

impl Kind {
    /// The most characters text of this kind may have (placeholders counted as written).
    #[must_use]
    pub const fn max_chars(self) -> usize {
        match self {
            Self::Label => 28,
            Self::Title => 60,
            Self::Message => 160,
        }
    }
}

/// Words that mean something inside Leoht but nothing to a person looking at photos. Matched
/// against the start of every word, ignoring case, so `hashes` and `Cached` are caught too.
/// FR-FND-15: such a word may appear only where the user needs the idea, explained in place;
/// the table has no such case yet, so none is allowed.
pub const INTERNAL_TERMS: [&str; 15] = [
    "catalog", "hash", "sidecar", "cache", "index", "pipeline", "sqlite", "database", "mutex",
    "thread", "exif", "utf", "errno", "panic", "backend",
];

/// Placeholders a string may contain.
const PLACEHOLDERS: [&str; 1] = ["{count}"];

/// Defines [`Str`] and its lookups from one list, so a string cannot be added without its text
/// and kind, and [`Str::ALL`] cannot miss one.
macro_rules! strings {
    ($($variant:ident, $kind:ident, $text:expr;)*) => {
        /// One piece of user-visible text. The variant names say where it is used; the English
        /// words are in [`Str::text`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[allow(missing_docs, reason = "each variant is one screen text, named for its place")]
        pub enum Str { $($variant,)* }

        impl Str {
            /// Every string, for the lint and for tests.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// The English text.
            #[must_use]
            pub const fn text(self) -> &'static str {
                match self { $(Self::$variant => $text,)* }
            }

            /// Where this text appears.
            #[must_use]
            pub const fn kind(self) -> Kind {
                match self { $(Self::$variant => Kind::$kind,)* }
            }
        }
    };
}

strings! {
    AppName, Label, "Leoht";

    // Menus and the sections of the shortcut sheet.
    MenuFile, Label, "File";
    MenuEdit, Label, "Edit";
    MenuView, Label, "View";
    MenuGo, Label, "Go";
    MenuHelp, Label, "Help";
    SheetEverywhere, Label, "Anywhere";
    SheetFolders, Label, "Folder list";
    SheetGrid, Label, "Photo grid";
    SheetViewer, Label, "Large view";

    // Sorting.
    SortName, Label, "Name";
    SortDate, Label, "Date";
    SortSize, Label, "Size";
    SortReverse, Label, "Reverse order";

    // The window around the photos.
    FolderListHeading, Label, "Folders";
    SortByLabel, Label, "Sort by";
    NoticeOkLabel, Label, "OK";
    PhotoSizeLabel, Label, "Photo size";
    ChooseFolderDialogTitle, Title, "Choose a folder of photos";
    OpeningTitle, Title, "Opening the folder…";
    ScanRunningStatus, Message, "Looking through the folder: {count} photos so far.";
    ScanRunningOneStatus, Message, "Looking through the folder: 1 photo so far.";
    ScanDoneStatus, Message, "Finished looking through the folder: {count} photos.";
    ScanDoneOneStatus, Message, "Finished looking through the folder: 1 photo.";
    ScanDamagedStatus, Message, "Some photos cannot be shown; their tiles say why.";

    // The trial build only (docs/process/trials/gt-brw.md).
    TrialDetailsLabel, Label, "Copy trial details";
    TrialDetailsHelp, Message, "Copy a short report about this trial to paste into the trial issue.";
    TrialDetailsTitle, Title, "Trial details";
    TrialDetailsWorking, Message, "Checking your folder…";
    TrialDetailsCopied, Message, "Copied. Paste them into the trial issue on GitHub.";
    TrialDetailsNotCopied, Message, "Leoht could not copy them. Take a picture of this window instead: press Shift-Command-4, then Space, then click the window.";
    TrialDetailsFailed, Message, "Leoht could not make the trial details. Close this window and choose Help > Copy trial details again.";
    TrialCheckUnchanged, Message, "unchanged (every file has the same size and date as when Leoht first opened it)";
    TrialCheckChanged, Message, "{count} files changed since Leoht first opened it";
    TrialCheckNotYet, Message, "not checked (no folder of your own has been opened yet)";
    TrialCheckOverlaps, Message, "not checked (this folder holds Leoht's own working files; choose a folder outside leoht-trial)";
    TrialCheckFailed, Message, "could not be checked (the folder or Leoht's record of it could not be read)";
    TrialLineHeading, Title, "Leoht trial details";
    TrialLineBuild, Label, "Build";
    TrialLineMac, Label, "Mac";
    TrialLineFolder, Label, "Folder";
    TrialLinePhotos, Label, "Photos";
    TrialLineFiles, Label, "Files checked";
    TrialLineCheck, Label, "Your folder";
    TrialLineScale, Label, "Screen scale";

    // Counts.
    CountNoPhotos, Label, "No photos";
    CountOnePhoto, Label, "1 photo";
    CountPhotos, Label, "{count} photos";
    FolderCountTooltip, Message, "{count} photos, including subfolders";
    FolderCountTooltipOne, Message, "1 photo, including subfolders";

    // Actions: a name, and a sentence for screen readers and tooltips.
    OpenFolderLabel, Label, "Choose a folder…";
    OpenFolderHelp, Message, "Choose a folder of photos to look at.";
    OpenSamplesLabel, Label, "Try the sample photos";
    OpenSamplesHelp, Message, "Look at the sample photos that come with this trial.";
    QuitLabel, Label, "Quit Leoht";
    QuitHelp, Message, "Close Leoht.";
    RevealInFinderLabel, Label, "Show in Finder";
    RevealInFinderHelp, Message, "Show the selected photo in Finder.";
    ShowShortcutsLabel, Label, "Keyboard shortcuts";
    ShowShortcutsHelp, Message, "See every key you can use.";
    TryAgainLabel, Label, "Try again";
    TryAgainHelp, Message, "Do the last step again.";
    LargerTilesLabel, Label, "Larger photos";
    LargerTilesHelp, Message, "Show bigger photos in the grid.";
    SmallerTilesLabel, Label, "Smaller photos";
    SmallerTilesHelp, Message, "Show more, smaller photos in the grid.";
    FocusNextLabel, Label, "Next area";
    FocusNextHelp, Message, "Move to the next part of the window.";
    FocusPreviousLabel, Label, "Previous area";
    FocusPreviousHelp, Message, "Move to the previous part of the window.";
    ExpandFolderLabel, Label, "Show inner folders";
    ExpandFolderHelp, Message, "Show the folders inside this folder.";
    CollapseFolderLabel, Label, "Hide inner folders";
    CollapseFolderHelp, Message, "Hide the folders inside this folder.";
    PreviousFolderLabel, Label, "Folder above";
    PreviousFolderHelp, Message, "Go to the folder above in the list.";
    NextFolderLabel, Label, "Folder below";
    NextFolderHelp, Message, "Go to the folder below in the list.";
    MoveLeftLabel, Label, "Photo on the left";
    MoveLeftHelp, Message, "Select the photo on the left.";
    MoveRightLabel, Label, "Photo on the right";
    MoveRightHelp, Message, "Select the photo on the right.";
    MoveUpLabel, Label, "Photo above";
    MoveUpHelp, Message, "Select the photo above.";
    MoveDownLabel, Label, "Photo below";
    MoveDownHelp, Message, "Select the photo below.";
    SelectFirstLabel, Label, "First photo";
    SelectFirstHelp, Message, "Select the first photo in the folder.";
    SelectLastLabel, Label, "Last photo";
    SelectLastHelp, Message, "Select the last photo in the folder.";
    SelectAllLabel, Label, "Select all";
    SelectAllHelp, Message, "Select every photo in this folder.";
    DeselectAllLabel, Label, "Select none";
    DeselectAllHelp, Message, "Clear the selection.";
    OpenPhotoLabel, Label, "Open photo";
    OpenPhotoHelp, Message, "View the selected photo large.";
    NextPhotoLabel, Label, "Next photo";
    NextPhotoHelp, Message, "Show the next photo.";
    PreviousPhotoLabel, Label, "Previous photo";
    PreviousPhotoHelp, Message, "Show the previous photo.";
    CloseViewerLabel, Label, "Back to photos";
    CloseViewerHelp, Message, "Close the large view and go back to the grid.";

    // Empty screens: what is missing and what to do about it.
    WelcomeTitle, Title, "Look at your photos";
    WelcomeHint, Message, "Choose a folder and Leoht shows what is in it. Leoht only looks; it never changes your photos.";
    LibraryEmptyTitle, Title, "No photos found";
    LibraryEmptyHint, Message, "There are no photos in this folder, or in the folders inside it. Choose a different folder.";
    FolderEmptyTitle, Title, "No photos here";
    FolderEmptyHint, Message, "This folder has no photos of its own. Pick another folder from the list.";
    FolderGoneNotice, Message, "The folder you were looking at is no longer in the folder list, so Leoht moved to the folder around it.";
    FolderGoneNothingLeft, Message, "The folder you were looking at is no longer in the folder list, and no other folder has photos.";

    // Errors: what happened, why, and what to do next. Next steps shared by several errors come first.
    NextAnotherCopy, Message, "Look for another copy of it.";
    NextOtherApp, Message, "Open it in another app.";
    FolderMissingTitle, Title, "That folder is not there";
    FolderMissingWhy, Message, "It may have been moved, renamed or deleted, or its drive may be unplugged.";
    FolderMissingNext, Message, "Choose the folder again.";
    FolderNotReadableTitle, Title, "Leoht cannot open that folder";
    FolderNotReadableWhy, Message, "Your Mac did not allow Leoht to look inside it.";
    FolderNotReadableNext, Message, "Choose another folder, or allow access to this one in System Settings.";
    ScanFailedTitle, Title, "Leoht could not finish looking through the folder";
    ScanFailedWhy, Message, "Some photos may be missing from the list.";
    ScanFailedNext, Message, "Try again. If it keeps happening, choose another folder.";
    WorkspaceUnavailableTitle, Title, "Leoht could not get ready";
    WorkspaceUnavailableWhy, Message, "The place where Leoht keeps its working files could not be opened.";
    WorkspaceUnavailableNext, Message, "Try again, or quit and open Leoht again.";
    PhotoMissingTitle, Title, "That photo is gone";
    PhotoMissingWhy, Message, "The file was moved or deleted after Leoht listed it.";
    PhotoMissingNext, Message, "Try again to refresh the list.";
    UnexpectedTitle, Title, "Something went wrong";
    UnexpectedWhy, Message, "Leoht ran into a problem it did not expect. Your photos have not been changed.";
    UnexpectedNext, Message, "Try again.";
    UnsupportedHeicTitle, Title, "Not supported in this trial";
    UnsupportedHeicWhy, Message, "This kind of iPhone photo (HEIC) cannot be shown yet.";
    UnsupportedHeicNext, Message, "Open it in Preview, or look at the other photos.";
    UnsupportedFormatTitle, Title, "Leoht cannot show this kind of photo yet";
    UnsupportedFormatWhy, Message, "Leoht lists it, but this version cannot draw it.";
    DamagedEmptyTitle, Title, "This file is empty";
    DamagedEmptyWhy, Message, "There is no picture inside it.";
    DamagedMismatchTitle, Title, "This is not the kind of picture its name says";
    DamagedMismatchWhy, Message, "What is inside does not match the name, so it may have been renamed or damaged.";
    DamagedStartTitle, Title, "The start of this photo is damaged";
    DamagedStartWhy, Message, "The first part of the file cannot be read, so the picture cannot be shown.";
    TooLargeTitle, Title, "This photo is too big to show safely";
    TooLargeWhy, Message, "It is larger than Leoht will open, to protect your Mac's memory.";
    UnreadableTitle, Title, "Leoht cannot read this file";
    UnreadableWhy, Message, "Your Mac would not let Leoht open it, or the drive stopped answering.";
    UnreadableNext, Message, "Check the file in Finder.";
    DamagedPictureTitle, Title, "This photo is damaged";
    DamagedPictureWhy, Message, "Part of the picture is missing or broken.";
}

impl Str {
    /// The text with `{count}` replaced by `count`.
    #[must_use]
    pub fn with_count(self, count: u64) -> String {
        self.text().replace("{count}", &count.to_string())
    }
}

/// The status line while the scan runs, with `found` photos so far (one photo is singular).
#[must_use]
pub fn scan_running_status(found: u64) -> String {
    match found {
        1 => Str::ScanRunningOneStatus.text().to_owned(),
        n => Str::ScanRunningStatus.with_count(n),
    }
}

/// The status line when the scan has finished with `photos` photos.
#[must_use]
pub fn scan_done_status(photos: u64) -> String {
    match photos {
        1 => Str::ScanDoneOneStatus.text().to_owned(),
        n => Str::ScanDoneStatus.with_count(n),
    }
}

/// How many photos, in words: "No photos", "1 photo", "1,204 photos" is left to a later
/// number-formatting step; for now the plain digits.
#[must_use]
pub fn photo_count(count: u64) -> String {
    match count {
        0 => Str::CountNoPhotos.text().to_owned(),
        1 => Str::CountOnePhoto.text().to_owned(),
        n => Str::CountPhotos.with_count(n),
    }
}

/// The folder-list count tooltip: the number includes photos in subfolders (UX-013).
#[must_use]
pub fn folder_count_tooltip(count: u64) -> String {
    match count {
        1 => Str::FolderCountTooltipOne.text().to_owned(),
        n => Str::FolderCountTooltip.with_count(n),
    }
}

/// True if `text` has a word that starts like a Mac folder path: `/Users/…` or `~/…`. A slash
/// between words ("and/or") or after a key symbol ("⌘/") is not one.
fn looks_like_a_path(text: &str) -> bool {
    text.split_whitespace().any(|word| {
        let rest = word.strip_prefix("~/").or_else(|| word.strip_prefix('/'));
        rest.is_some_and(|r| r.chars().next().is_some_and(char::is_alphanumeric))
    })
}

/// Problems with one piece of text; empty if it is fine. This is the FR-FND-15 wording lint.
#[must_use]
pub fn lint(text: &str, kind: Kind) -> Vec<String> {
    let mut problems = Vec::new();
    let mut plain = text.to_owned();
    for placeholder in PLACEHOLDERS {
        plain = plain.replace(placeholder, "");
    }
    if text.trim().is_empty() {
        problems.push("is empty".to_owned());
    }
    if text != text.trim() {
        problems.push("has spaces at the start or end".to_owned());
    }
    if text.chars().count() > kind.max_chars() {
        problems.push(format!(
            "has {} characters; a {kind:?} may have {}",
            text.chars().count(),
            kind.max_chars()
        ));
    }
    for word in plain.split(|c: char| !c.is_alphanumeric()) {
        let lower = word.to_lowercase();
        if let Some(term) = INTERNAL_TERMS.iter().find(|t| lower.starts_with(*t)) {
            problems.push(format!("uses the internal term `{term}` (in `{word}`)"));
        }
    }
    if looks_like_a_path(&plain) {
        problems.push("contains a folder path".to_owned());
    }
    for odd in ["{", "}", "::", "\\", "0x", "://"] {
        if plain.contains(odd) {
            problems.push(format!("contains `{odd}`, which looks like code"));
        }
    }
    problems
}

#[cfg(test)]
#[path = "strings_tests.rs"]
mod tests;
