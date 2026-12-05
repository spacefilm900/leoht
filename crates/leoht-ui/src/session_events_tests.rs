//! Which news a session takes in and what stays on screen: openings, failures, and the folder
//! chosen while the list is still arriving.

use leoht_backend::Event;
use leoht_ui_model::{ErrorKind, Sort};

use super::super::{Session, View};
use super::{counts, folders, opened};

fn failed(opening: u64, kind: ErrorKind) -> Event {
    Event::Failed {
        opening,
        generation: None,
        kind,
        detail: "x".to_owned(),
    }
}

fn finished(opening: u64, photos: u64) -> Event {
    Event::ScanFinished {
        opening,
        photos,
        damaged: 0,
    }
}

#[test]
fn news_from_a_folder_opened_earlier_is_dropped() {
    let (mut session, _) = Session::open("/b", None, Sort::default(), None, 5);
    session.on_event(Event::Folders {
        opening: 4,
        folders: vec![super::stat("from-a", 1)],
    });
    session.on_event(failed(4, ErrorKind::WorkspaceUnavailable));
    session.on_event(finished(4, 1));
    assert!(session.tree().is_none());
    assert_eq!(session.error(), None);
    assert_eq!(session.view(), View::Loading);
    session.on_event(Event::Folders {
        opening: 5,
        folders: vec![super::stat("from-b", 1)],
    });
    assert!(session.tree().unwrap().tree().contains("from-b"));
}

#[test]
fn generations_go_on_from_the_opening_so_old_answers_never_match() {
    let (mut session, _) = Session::open("/b", None, Sort::default(), None, 7);
    let commands = session.on_event(Event::Folders {
        opening: 7,
        folders: vec![super::stat("", 1)],
    });
    assert_eq!(counts(&commands), vec![(String::new(), 8)]);
}

#[test]
fn a_scan_failure_stays_on_screen_when_a_folder_list_arrives_after_it() {
    let mut session = opened();
    session.on_event(folders(&[("", 2)]));
    session.on_event(failed(0, ErrorKind::ScanFailed));
    session.on_event(folders(&[("", 2)]));
    assert_eq!(session.error(), Some(ErrorKind::ScanFailed));
    // The folder list stays; the main area says what went wrong and offers to try again.
    assert!(session.tree().is_some());
    assert_eq!(session.view(), View::Error(ErrorKind::ScanFailed));
    session.on_event(finished(0, 2));
    assert_eq!(session.error(), None);
}

#[test]
fn an_opening_error_clears_when_the_folder_opens() {
    let mut session = opened();
    session.on_event(failed(0, ErrorKind::FolderMissing));
    session.on_event(Event::Opened {
        opening: 0,
        root: "/Users/k/Pictures/Trip".to_owned(),
    });
    assert_eq!(session.error(), None);
}

#[test]
fn a_failed_question_clears_when_another_folder_is_chosen() {
    let mut session = opened();
    session.on_event(folders(&[("", 1), ("a", 1)]));
    session.on_event(Event::Failed {
        opening: 0,
        generation: Some(session.generation()),
        kind: ErrorKind::WorkspaceUnavailable,
        detail: "x".to_owned(),
    });
    assert_eq!(session.error(), Some(ErrorKind::WorkspaceUnavailable));
    session.select("a");
    assert_eq!(session.error(), None);
}

#[test]
fn an_empty_list_during_the_first_scan_is_still_loading() {
    let mut session = opened();
    session.on_event(folders(&[]));
    assert_eq!(session.view(), View::Loading);
    session.on_event(finished(0, 0));
    assert_eq!(session.view(), View::LibraryEmpty);
}

#[test]
fn with_photos_only_deeper_down_the_first_folder_with_photos_is_selected() {
    let mut session = opened();
    // Photos only deeper down: the first folder that has some, not an empty top folder.
    session.on_event(folders(&[("a/b", 2)]));
    assert_eq!(session.tree().unwrap().selected(), Some("a/b"));
}

#[test]
fn the_remembered_folder_is_still_chosen_when_it_arrives_in_a_later_list() {
    let (mut session, _) = Session::open("/p", None, Sort::default(), Some("a".to_owned()), 0);
    session.on_event(folders(&[("b", 1)]));
    assert_eq!(session.tree().unwrap().selected(), Some("b"));
    assert_eq!(session.pending_selection(), Some("a"));
    session.on_event(folders(&[("a", 1), ("b", 1)]));
    assert_eq!(session.tree().unwrap().selected(), Some("a"));
    assert_eq!(session.pending_selection(), None);
}

#[test]
fn choosing_a_folder_cancels_the_remembered_one() {
    let (mut session, _) = Session::open("/p", None, Sort::default(), Some("a".to_owned()), 0);
    session.on_event(folders(&[("b", 1), ("c", 1)]));
    session.select("c");
    session.on_event(folders(&[("a", 1), ("b", 1), ("c", 1)]));
    assert_eq!(session.tree().unwrap().selected(), Some("c"));
}

#[test]
fn the_remembered_folder_is_given_up_when_the_scan_ends_without_it() {
    let (mut session, _) = Session::open("/p", None, Sort::default(), Some("a".to_owned()), 0);
    session.on_event(folders(&[("b", 1)]));
    session.on_event(finished(0, 1));
    assert_eq!(session.pending_selection(), None);
    assert_eq!(session.tree().unwrap().selected(), Some("b"));
}

fn rows_asked(commands: &[leoht_backend::Command]) -> usize {
    commands
        .iter()
        .filter(|c| matches!(c, leoht_backend::Command::Rows { .. }))
        .count()
}

fn count(session: &Session, n: usize) -> Event {
    Event::Count {
        folder: session.tree().unwrap().selected().unwrap().to_owned(),
        generation: session.generation(),
        count: n,
    }
}

#[test]
fn a_folder_whose_photos_changed_but_not_their_number_is_read_again() {
    let mut session = opened();
    session.on_event(folders(&[("", 2)]));
    assert_eq!(rows_asked(&session.on_event(count(&session, 2))), 1);
    // The same list again: nothing to read.
    session.on_event(folders(&[("", 2)]));
    assert_eq!(rows_asked(&session.on_event(count(&session, 2))), 0);
    // One file replaced by another of a different size: same count, new rows.
    let mut changed = super::stat("", 2);
    changed.total_bytes += 1;
    session.on_event(Event::Folders {
        opening: 0,
        folders: vec![changed],
    });
    assert_eq!(rows_asked(&session.on_event(count(&session, 2))), 1);
}

#[test]
fn a_thumbnail_file_that_cannot_be_read_becomes_a_placeholder() {
    let mut session = opened();
    session.on_event(folders(&[("", 1)]));
    session.on_event(count(&session, 1));
    session.on_event(Event::Rows {
        folder: String::new(),
        generation: session.generation(),
        start: 0,
        photos: vec![leoht_ui_model::PhotoEntry {
            path: "a.jpg".to_owned(),
            name: "a.jpg".to_owned(),
            size_bytes: 1,
            modified_unix_secs: 0,
            placeholder: None,
        }],
    });
    session.thumbnail_unreadable("a.jpg", session.generation());
    assert_eq!(
        session.photos().unwrap().tile(0),
        crate::photos::Tile::Placeholder(ErrorKind::Unreadable)
    );
}
