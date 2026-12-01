//! Tests for the empty-state table.

#![allow(
    clippy::assert_is_empty,
    reason = "an assertion on `is_empty()` reads best in a test"
)]

use super::*;
use crate::strings::{Kind, lint};

#[test]
fn every_empty_state_has_plain_words_and_at_least_one_way_forward() {
    for state in EmptyState::ALL {
        let info = state.info();
        assert_eq!(info.title.kind(), Kind::Title, "{state:?}");
        assert_eq!(info.hint.kind(), Kind::Message, "{state:?}");
        assert!(lint(info.title.text(), Kind::Title).is_empty(), "{state:?}");
        assert!(
            lint(info.hint.text(), Kind::Message).is_empty(),
            "{state:?}"
        );
        assert!(!info.offers.is_empty(), "{state:?} is a dead end");
        for offer in info.offers {
            assert!(!offer.action.info().routes.is_empty(), "{state:?}");
        }
    }
}

#[test]
fn each_empty_state_has_at_most_one_main_button_and_it_comes_first() {
    for state in EmptyState::ALL {
        let offers = state.info().offers;
        let main = offers.iter().filter(|o| o.primary).count();
        assert_eq!(main, 1, "{state:?} needs exactly one main button");
        assert!(offers[0].primary, "{state:?}");
    }
}

#[test]
fn the_first_screen_has_exactly_one_primary_action_and_it_opens_a_folder() {
    let offers = EmptyState::FIRST_SCREEN.info().offers;
    let primary: Vec<_> = offers.iter().filter(|o| o.primary).collect();
    assert_eq!(primary.len(), 1);
    assert_eq!(primary[0].action, Action::OpenFolder);
}

#[test]
fn the_first_screen_offers_the_sample_photos_as_the_fallback() {
    let offers = EmptyState::FIRST_SCREEN.info().offers;
    assert!(
        offers
            .iter()
            .any(|o| o.action == Action::OpenSamples && !o.primary)
    );
}
