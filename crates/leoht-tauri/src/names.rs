//! Folder and file names as Finder shows them (UX-005 from the Gt-BRW-1 trial).
//!
//! macOS stores a `/` typed in a Finder name as `:` in the path, and Finder swaps it back when it
//! shows the name. So a folder Keith named `2/9-5/9` arrives here as `2:9-5:9`. This is the
//! display side only: the path itself, which identifies the folder, is never changed.
//!
//! LM-10 is adding the same rule to `leoht-ui-model`; until that lands this minimal mirror is
//! used, and it should then be replaced by the model's function.

/// The name to show for `stored`, the name as the file system stores it.
#[must_use]
pub fn display_name(stored: &str) -> String {
    finder_name(stored, cfg!(target_os = "macos"))
}

/// The rule itself, with the platform passed in so both cases are tested on every machine.
#[must_use]
pub fn finder_name(stored: &str, macos: bool) -> String {
    if macos {
        stored.replace(':', "/")
    } else {
        stored.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::finder_name;

    #[test]
    fn a_colon_is_shown_as_the_slash_finder_shows() {
        assert_eq!(finder_name("2:9-5:9", true), "2/9-5/9");
        assert_eq!(finder_name("Croatia 26 Images", true), "Croatia 26 Images");
    }

    #[test]
    fn other_systems_show_the_name_as_stored() {
        assert_eq!(finder_name("2:9-5:9", false), "2:9-5:9");
    }
}
