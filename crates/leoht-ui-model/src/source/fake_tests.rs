//! Tests for the fake source, which doubles as the executable statement of what any
//! [`BrowseSource`] must do: a window is the matching slice of the full ordered list.

#![allow(
    clippy::assert_is_empty,
    reason = "an assertion on `is_empty()` reads best in a test"
)]

use proptest::prelude::*;

use super::*;
use crate::sort::SortKey;

fn source() -> FakeSource {
    FakeSource::new(&[("", 5), ("2024", 40), ("2024/Italy", 12)], 7)
}

fn all(source: &FakeSource, folder: &str, sort: Sort) -> Vec<PhotoEntry> {
    let n = source.photo_count(folder).unwrap();
    source.window(folder, sort, 0, n).unwrap()
}

#[test]
fn folders_list_their_own_photos_only() {
    let folders = source().folders().unwrap();
    let got: Vec<(&str, u64)> = folders
        .iter()
        .map(|f| (f.path.as_str(), f.photo_count))
        .collect();
    assert_eq!(got, [("", 5), ("2024", 40), ("2024/Italy", 12)]);
    assert_eq!(source().photo_count("2024").unwrap(), 40);
    assert_eq!(source().photo_count("nowhere").unwrap(), 0);
}

#[test]
fn names_sort_ignoring_case_and_ties_break_by_path() {
    let s = source();
    let names: Vec<String> = all(&s, "2024", Sort::default())
        .into_iter()
        .map(|p| p.name)
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    let reversed = all(
        &s,
        "2024",
        Sort {
            key: SortKey::Name,
            descending: true,
        },
    );
    assert_eq!(
        reversed.first().map(|p| p.name.as_str()),
        Some("IMG_0040.jpg")
    );
}

#[test]
fn size_and_date_orders_are_ordered_in_both_directions() {
    let s = source();
    for descending in [false, true] {
        let by_size = all(
            &s,
            "2024",
            Sort {
                key: SortKey::Size,
                descending,
            },
        );
        assert!(
            by_size
                .windows(2)
                .all(|w| (w[0].size_bytes <= w[1].size_bytes) != descending
                    || w[0].size_bytes == w[1].size_bytes)
        );
        let by_date = all(
            &s,
            "2024",
            Sort {
                key: SortKey::Date,
                descending,
            },
        );
        assert!(
            by_date
                .windows(2)
                .all(
                    |w| (w[0].modified_unix_secs <= w[1].modified_unix_secs) != descending
                        || w[0].modified_unix_secs == w[1].modified_unix_secs
                )
        );
    }
    // The orders really differ, so a test of one cannot pass by accident for another.
    let name: Vec<_> = all(&s, "2024", Sort::default())
        .into_iter()
        .map(|p| p.path)
        .collect();
    let size: Vec<_> = all(
        &s,
        "2024",
        Sort {
            key: SortKey::Size,
            descending: false,
        },
    )
    .into_iter()
    .map(|p| p.path)
    .collect();
    assert_ne!(name, size);
}

#[test]
fn damaged_photos_carry_a_placeholder_and_the_rest_do_not() {
    let list = all(&source(), "2024", Sort::default());
    let damaged = list.iter().filter(|p| p.placeholder.is_some()).count();
    assert_eq!(damaged, 40 / 7);
}

#[test]
fn asking_past_the_end_gives_what_is_left_or_nothing() {
    let s = source();
    assert_eq!(
        s.window("2024/Italy", Sort::default(), 10, 50)
            .unwrap()
            .len(),
        2
    );
    assert!(
        s.window("2024/Italy", Sort::default(), 12, 5)
            .unwrap()
            .is_empty()
    );
    assert!(
        s.window("2024/Italy", Sort::default(), usize::MAX, usize::MAX)
            .unwrap()
            .is_empty()
    );
    assert!(
        s.window("2024/Italy", Sort::default(), 0, 0)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_counters_say_how_much_work_was_asked_for() {
    let s = source();
    s.window("2024", Sort::default(), 0, 10).unwrap();
    s.window("2024", Sort::default(), 10, 10).unwrap();
    assert_eq!((s.window_calls(), s.photos_served()), (2, 20));
}

#[test]
fn a_failing_source_fails_every_question_with_its_kind() {
    let s = FakeSource::failing(ErrorKind::FolderMissing);
    assert_eq!(s.folders().unwrap_err().kind, ErrorKind::FolderMissing);
    assert!(s.photo_count("").is_err());
    assert!(s.window("", Sort::default(), 0, 1).is_err());
    // A failed call is still a call; it serves no photos.
    assert_eq!((s.window_calls(), s.photos_served()), (1, 0));
}

#[test]
fn a_source_can_be_used_through_a_box() {
    let boxed: Box<dyn BrowseSource> = Box::new(source());
    assert_eq!(boxed.photo_count("").unwrap(), 5);
}

proptest! {
    /// The property the scalable engine must keep (phase 2.3): a window equals the slice of the
    /// full list in the same order.
    #[test]
    fn a_window_is_the_slice_of_the_full_list(start in 0usize..60, len in 0usize..60, key in 0usize..3, descending: bool) {
        let s = source();
        let sort = Sort { key: SortKey::ALL[key], descending };
        let full = all(&s, "2024", sort);
        let got = s.window("2024", sort, start, len).unwrap();
        let expected: Vec<_> = full.into_iter().skip(start).take(len).collect();
        prop_assert_eq!(got, expected);
    }
}
