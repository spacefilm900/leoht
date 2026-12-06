//! Folder names as shown to the user.
//!
//! On macOS, a `/` in a folder name is stored as `:` on disk, and Finder shows it as `/`
//! again. Leoht must do the same when it puts a name on screen, so a folder Keith sees as
//! `2/9-5/9 EOS5D` in Finder is not shown as `2:9-5:9 EOS5D` (UX-012, Gt-BRW-1 trial).
//! The conversion is for display only: paths and catalog keys keep the stored form.

/// The name to show for a folder, matching Finder on macOS.
///
/// On other platforms the stored name is shown unchanged, because `:` there is an ordinary
/// character and must not be rewritten as `/`.
#[must_use]
pub fn display_folder_name(stored: &str) -> String {
    display_folder_name_for(stored, cfg!(target_os = "macos"))
}

/// The display name, with the macOS conversion applied when `macos` is true.
///
/// Tests use this so both sides of the platform gate can be checked on any machine.
#[must_use]
pub(crate) fn display_folder_name_for(stored: &str, macos: bool) -> String {
    if macos {
        stored.replace(':', "/")
    } else {
        stored.to_owned()
    }
}

#[cfg(test)]
#[path = "display_tests.rs"]
mod tests;
