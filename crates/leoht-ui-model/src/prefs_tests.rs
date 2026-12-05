//! Tests for preferences: round trip, defaults, and tolerance of damaged files (FR-BRW-11).

#![allow(
    clippy::assert_is_empty,
    reason = "an assertion on `is_empty()` reads best in a test"
)]

use proptest::prelude::*;

use super::*;
use crate::sort::SortKey;

fn sample() -> Preferences {
    Preferences {
        last_folder: Some("/Users/keith/Pictures".to_owned()),
        selected_folder: Some("2024/Italy".to_owned()),
        scroll_anchor: Some("2024/Italy/IMG_0042.jpg".to_owned()),
        tile_size: 220,
        sort: Sort {
            key: SortKey::Date,
            descending: true,
        },
        sidebar_visible: false,
    }
}

#[test]
fn what_is_saved_is_what_is_read_back() {
    assert_eq!(Preferences::from_json(&sample().to_json()), sample());
    let defaults = Preferences::default();
    assert_eq!(Preferences::from_json(&defaults.to_json()), defaults);
}

#[test]
fn a_missing_or_empty_file_gives_the_defaults() {
    for text in [
        "",
        "   ",
        "{}",
        "[]",
        "null",
        "42",
        "not json at all",
        "{\"tile_size\":",
    ] {
        assert_eq!(
            Preferences::from_json(text),
            Preferences::default(),
            "{text:?}"
        );
    }
}

#[test]
fn defaults_are_usable_with_nothing_set() {
    let d = Preferences::default();
    assert!(d.last_folder.is_none() && d.scroll_anchor.is_none());
    assert!(d.sidebar_visible);
    assert!((TILE_SIZE_MIN..=TILE_SIZE_MAX).contains(&d.tile_size));
    assert_eq!(d.sort, Sort::default());
}

#[test]
fn one_bad_field_does_not_lose_the_others() {
    let text = r#"{"tile_size":"huge","last_folder":"/p","sort":{"key":"size","descending":true},"sidebar_visible":3}"#;
    let got = Preferences::from_json(text);
    assert_eq!(got.tile_size, TILE_SIZE_DEFAULT);
    assert_eq!(got.last_folder.as_deref(), Some("/p"));
    assert_eq!(got.sort.key, SortKey::Size);
    assert!(got.sort.descending);
    assert!(got.sidebar_visible);
}

#[test]
fn photo_size_is_kept_inside_its_limits() {
    for (written, expected) in [
        (0, TILE_SIZE_MIN),
        (10, TILE_SIZE_MIN),
        (99_999, TILE_SIZE_MAX),
    ] {
        let got = Preferences::from_json(&format!("{{\"tile_size\":{written}}}"));
        assert_eq!(got.tile_size, expected);
    }
    assert_eq!(
        Preferences::from_json("{\"tile_size\":-5}").tile_size,
        TILE_SIZE_DEFAULT
    );
}

#[test]
fn unknown_fields_and_newer_versions_are_ignored() {
    let text = r#"{"version":9,"future_thing":{"a":1},"tile_size":300}"#;
    assert_eq!(Preferences::from_json(text).tile_size, 300);
}

#[test]
fn the_file_says_which_version_wrote_it() {
    let value: Value = serde_json::from_str(&sample().to_json()).unwrap();
    assert_eq!(value["version"], 1);
}

fn arb_text() -> impl Strategy<Value = Option<String>> {
    proptest::option::of("[ -~]{0,40}")
}

proptest! {
    #[test]
    fn any_valid_preferences_round_trip(
        last in arb_text(), selected in arb_text(), anchor in arb_text(),
        tile in TILE_SIZE_MIN..=TILE_SIZE_MAX,
        key in 0usize..3, descending: bool, sidebar: bool,
    ) {
        let prefs = Preferences {
            last_folder: last, selected_folder: selected, scroll_anchor: anchor,
            tile_size: tile,
            sort: Sort { key: SortKey::ALL[key], descending },
            sidebar_visible: sidebar,
        };
        prop_assert_eq!(Preferences::from_json(&prefs.to_json()), prefs);
    }

    #[test]
    fn any_text_at_all_gives_usable_preferences(text in "\\PC{0,200}") {
        let got = Preferences::from_json(&text);
        prop_assert!((TILE_SIZE_MIN..=TILE_SIZE_MAX).contains(&got.tile_size));
    }

    #[test]
    fn any_json_number_for_photo_size_is_clamped(n in any::<i64>()) {
        let got = Preferences::from_json(&format!("{{\"tile_size\":{n}}}"));
        prop_assert!((TILE_SIZE_MIN..=TILE_SIZE_MAX).contains(&got.tile_size));
    }
}
