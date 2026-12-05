//! Tests for the error table (FR-FND-15: every error has a title, a plain explanation and a
//! next step; FR-BRW-10: every failure kind has a placeholder).

#![allow(
    clippy::assert_is_empty,
    reason = "an assertion on `is_empty()` reads best in a test"
)]

use super::*;
use crate::strings::{Kind, lint};

#[test]
fn every_error_has_a_title_a_reason_and_a_next_step_in_plain_words() {
    for kind in ErrorKind::ALL {
        let info = kind.info();
        for (part, expected) in [
            (info.title, Kind::Title),
            (info.explanation, Kind::Message),
            (info.next_step, Kind::Message),
        ] {
            assert_eq!(part.kind(), expected, "{kind:?}");
            assert!(!part.text().is_empty(), "{kind:?}");
            assert!(lint(part.text(), part.kind()).is_empty(), "{kind:?}");
        }
        // Three different texts: a title that repeats the reason helps nobody.
        assert_ne!(info.title.text(), info.explanation.text(), "{kind:?}");
        assert_ne!(info.explanation.text(), info.next_step.text(), "{kind:?}");
    }
}

#[test]
fn every_error_offers_a_way_forward_that_is_a_real_visible_action() {
    for kind in ErrorKind::ALL {
        let info = kind.info().action.info();
        assert!(!info.routes.is_empty(), "{kind:?}");
    }
}

#[test]
fn the_list_of_kinds_has_no_gaps_or_repeats() {
    let mut seen = std::collections::HashSet::new();
    for kind in ErrorKind::ALL {
        assert!(seen.insert(kind), "{kind:?} twice");
    }
    // The titles are all different: two kinds the user cannot tell apart are one kind.
    let titles: std::collections::HashSet<_> = ErrorKind::ALL
        .iter()
        .map(|k| k.info().title.text())
        .collect();
    assert_eq!(titles.len(), ErrorKind::ALL.len());
}

#[test]
fn every_recorded_damage_reason_has_its_own_placeholder() {
    let mut seen = std::collections::HashSet::new();
    for damage in DamageKind::ALL {
        let kind = ErrorKind::from_damage(damage);
        assert!(kind.is_tile(), "{damage:?}");
        assert!(seen.insert(kind), "{damage:?} shares a placeholder");
    }
}

#[test]
fn heic_gets_the_trial_wording_and_detect_only_formats_a_general_one() {
    assert_eq!(
        ErrorKind::for_format(PhotoFormat::Heic),
        Some(ErrorKind::UnsupportedHeic)
    );
    assert_eq!(
        ErrorKind::for_format(PhotoFormat::Tiff),
        Some(ErrorKind::UnsupportedFormat)
    );
    assert_eq!(
        ErrorKind::for_format(PhotoFormat::Webp),
        Some(ErrorKind::UnsupportedFormat)
    );
    for drawn in [PhotoFormat::Jpeg, PhotoFormat::Png, PhotoFormat::Raw] {
        assert_eq!(ErrorKind::for_format(drawn), None, "{drawn:?}");
    }
}

#[test]
fn the_heic_placeholder_says_it_is_the_trial() {
    let title = ErrorKind::UnsupportedHeic.info().title.text();
    assert!(title.contains("trial"), "{title}");
}
