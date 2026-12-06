//! Tests for folder display names, including both sides of the macOS platform gate.

use super::{display_folder_name, display_folder_name_for};

#[test]
fn on_macos_a_colon_in_a_folder_name_is_shown_as_a_slash() {
    assert_eq!(
        display_folder_name_for("2:9-5:9 EOS5D", true),
        "2/9-5/9 EOS5D"
    );
    assert_eq!(display_folder_name_for("Edited B:W", true), "Edited B/W");
}

#[test]
fn off_macos_a_colon_in_a_folder_name_is_left_as_it_is() {
    assert_eq!(
        display_folder_name_for("2:9-5:9 EOS5D", false),
        "2:9-5:9 EOS5D"
    );
    assert_eq!(display_folder_name_for("Edited B:W", false), "Edited B:W");
}

#[test]
fn a_name_with_no_colon_is_unchanged_on_every_platform() {
    assert_eq!(display_folder_name_for("Originals", true), "Originals");
    assert_eq!(display_folder_name_for("Originals", false), "Originals");
    assert_eq!(display_folder_name_for("", true), "");
    assert_eq!(display_folder_name("Originals"), "Originals");
}

#[test]
fn the_public_function_follows_this_platform() {
    let stored = "2:9-5:9 EOS5D";
    let expected = if cfg!(target_os = "macos") {
        "2/9-5/9 EOS5D"
    } else {
        stored
    };
    assert_eq!(display_folder_name(stored), expected);
}

#[cfg(target_os = "macos")]
#[test]
fn on_this_mac_the_public_function_shows_a_slash() {
    assert_eq!(display_folder_name("Edited B:W"), "Edited B/W");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn on_this_platform_the_public_function_keeps_the_colon() {
    assert_eq!(display_folder_name("Edited B:W"), "Edited B:W");
}
