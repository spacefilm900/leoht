//! Tests for the string table and its lint.

#![allow(
    clippy::assert_is_empty,
    reason = "an assertion on `is_empty()` reads best in a test"
)]

use super::*;

#[test]
fn every_string_in_the_table_passes_the_lint() {
    let mut failures = Vec::new();
    for s in Str::ALL {
        for problem in lint(s.text(), s.kind()) {
            failures.push(format!("{s:?}: {problem}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn no_two_variants_share_a_name_or_a_sentence_by_accident() {
    // Identical text under two names is allowed only for single words ("Name" as a sort key
    // and as a column), never for sentences, which would mean a copy that can drift.
    let mut seen = std::collections::HashMap::new();
    for s in Str::ALL {
        if let Some(other) = seen.insert(s.text(), *s) {
            assert!(
                !s.text().contains(' '),
                "{s:?} repeats the sentence of {other:?}"
            );
        }
    }
}

#[test]
fn the_lint_rejects_internal_terms_in_any_case_and_form() {
    for bad in [
        "Building the catalog",
        "Hashing files",
        "Clearing the CACHE",
        "Writing a sidecar",
        "Indexing photos",
        "SQLite is busy",
    ] {
        assert!(!lint(bad, Kind::Message).is_empty(), "{bad}");
    }
}

#[test]
fn the_lint_rejects_code_and_paths_and_blank_text() {
    for bad in [
        "",
        "  ",
        " padded",
        "Error 0x80",
        "io::Error",
        "C:\\photos",
        "see http://x",
        "{name} not found",
        "/Users/alice/Pictures",
        "Saved in ~/Pictures",
        "Open /Volumes/Photos again",
    ] {
        assert!(!lint(bad, Kind::Message).is_empty(), "{bad:?}");
    }
    // A slash between words, or a key name, is not a path.
    for fine in [
        "Either one and/or the other.",
        "Press ⌘/ for the keys.",
        "{count} photos so far.",
    ] {
        assert!(lint(fine, Kind::Message).is_empty(), "{fine:?}");
    }
}

#[test]
fn the_lint_enforces_the_length_of_each_kind() {
    let long = "a ".repeat(40);
    assert!(!lint(&long, Kind::Label).is_empty());
    assert!(!lint(&long, Kind::Title).is_empty());
    assert!(lint(long.trim(), Kind::Message).is_empty());
    assert!(lint("Open folder…", Kind::Label).is_empty());
}

#[test]
fn counts_read_as_plain_words() {
    assert_eq!(photo_count(0), "No photos");
    assert_eq!(photo_count(1), "1 photo");
    assert_eq!(photo_count(2), "2 photos");
    assert_eq!(photo_count(10_000), "10000 photos");
}

#[test]
fn a_folder_count_tooltip_says_the_number_includes_subfolders() {
    assert_eq!(folder_count_tooltip(1), "1 photo, including subfolders");
    assert_eq!(
        folder_count_tooltip(2411),
        "2411 photos, including subfolders"
    );
}

#[test]
fn the_scan_status_says_photo_for_one_and_photos_otherwise() {
    assert_eq!(
        scan_running_status(1),
        "Looking through the folder: 1 photo so far."
    );
    assert_eq!(
        scan_running_status(0),
        "Looking through the folder: 0 photos so far."
    );
    assert_eq!(
        scan_done_status(1),
        "Finished looking through the folder: 1 photo."
    );
    assert_eq!(
        scan_done_status(3),
        "Finished looking through the folder: 3 photos."
    );
}

#[test]
fn only_known_placeholders_appear_and_only_in_counts() {
    for s in Str::ALL {
        let has = s.text().contains("{count}");
        let counting = matches!(
            s,
            Str::CountPhotos
                | Str::ScanRunningStatus
                | Str::ScanDoneStatus
                | Str::TrialCheckChanged
                | Str::FolderCountTooltip
        );
        assert_eq!(has, counting, "{s:?}");
    }
}
