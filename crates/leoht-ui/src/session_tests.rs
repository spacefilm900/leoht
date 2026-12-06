#![allow(clippy::unwrap_used, reason = "tests")]

use leoht_backend::{Command, Event};
use leoht_ui_model::{Action, ErrorKind, FolderStat, Sort, SortKey, Str};

use super::{Scan, Session, View};

pub(super) fn stat(path: &str, photos: u64) -> FolderStat {
    FolderStat {
        path: path.to_owned(),
        photo_count: photos,
        total_bytes: photos * 1000,
        newest_unix_secs: 0,
    }
}

pub(super) fn folders(list: &[(&str, u64)]) -> Event {
    Event::Folders {
        opening: 0,
        folders: list.iter().map(|(p, n)| stat(p, *n)).collect(),
    }
}

pub(super) fn opened() -> Session {
    let (session, command) =
        Session::open("/Users/k/Pictures/Trip", None, Sort::default(), None, 0);
    assert_eq!(
        command,
        Command::Open {
            root: "/Users/k/Pictures/Trip".to_owned(),
            cache_dir: None,
            opening: 0,
        }
    );
    session
}

pub(super) fn counts(commands: &[Command]) -> Vec<(String, u64)> {
    commands
        .iter()
        .filter_map(|c| match c {
            Command::Count { folder, generation } => Some((folder.clone(), *generation)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_top_folder_is_named_after_the_folder_on_disk() {
    assert_eq!(opened().root_name(), "Trip");
}

#[test]
fn before_the_folder_list_arrives_the_view_is_loading() {
    let session = opened();
    assert_eq!(session.view(), View::Loading);
}

#[test]
fn the_first_folder_list_selects_the_top_folder_and_asks_for_its_count() {
    let mut session = opened();
    let commands = session.on_event(folders(&[("", 3), ("a", 2)]));
    assert_eq!(session.tree().unwrap().selected(), Some(""));
    assert_eq!(counts(&commands), vec![(String::new(), 1)]);
}

#[test]
fn a_remembered_folder_is_selected_when_it_is_still_there() {
    let (mut session, _) = Session::open("/p", None, Sort::default(), Some("a/b".to_owned()), 0);
    let commands = session.on_event(folders(&[("", 1), ("a/b", 2)]));
    assert_eq!(session.tree().unwrap().selected(), Some("a/b"));
    assert_eq!(counts(&commands), vec![("a/b".to_owned(), 1)]);
}

#[test]
fn moving_down_the_list_starts_a_new_generation_and_cancels_the_old_one() {
    let mut session = opened();
    session.on_event(folders(&[("", 3), ("a", 2)]));
    let commands = session.handle(Action::NextFolder);
    assert_eq!(session.tree().unwrap().selected(), Some("a"));
    assert!(commands.contains(&Command::CancelOlderThan { generation: 2 }));
    assert_eq!(counts(&commands), vec![("a".to_owned(), 2)]);
}

#[test]
fn an_answer_for_an_old_generation_is_dropped() {
    let mut session = opened();
    session.on_event(folders(&[("", 3), ("a", 2)]));
    session.handle(Action::NextFolder);
    session.on_event(Event::Count {
        folder: String::new(),
        generation: 1,
        count: 3,
    });
    assert_eq!(session.count(), None);
    session.on_event(Event::Count {
        folder: "a".to_owned(),
        generation: 2,
        count: 2,
    });
    assert_eq!(session.count(), Some(2));
    assert_eq!(
        session.view(),
        View::Folder {
            name: "a".to_owned(),
            photos: 2
        }
    );
}

#[test]
fn a_folder_with_no_photos_of_its_own_says_so() {
    let mut session = opened();
    session.on_event(folders(&[("a", 2)]));
    session.select("");
    assert_eq!(session.view(), View::FolderEmpty);
}

#[test]
fn a_finished_scan_with_no_photos_is_the_library_empty_screen() {
    let mut session = opened();
    session.on_event(Event::ScanFinished {
        opening: 0,
        photos: 0,
        damaged: 0,
    });
    assert_eq!(session.view(), View::LibraryEmpty);
    assert_eq!(
        session.scan(),
        Scan::Done {
            photos: 0,
            damaged: 0
        }
    );
}

#[test]
fn a_selected_folder_that_disappears_moves_the_selection_and_leaves_a_notice() {
    let mut session = opened();
    session.on_event(folders(&[("", 1), ("a", 2), ("a/b", 2)]));
    session.select("a/b");
    let commands = session.on_event(folders(&[("", 1), ("a", 2)]));
    assert_eq!(session.tree().unwrap().selected(), Some("a"));
    assert_eq!(session.notice(), Some(Str::FolderGoneNotice));
    assert_eq!(counts(&commands).len(), 1);
}

#[test]
fn changing_the_sort_reorders_the_list_and_keeps_the_selection() {
    let mut session = opened();
    session.on_event(folders(&[("", 1), ("a", 1), ("b", 5)]));
    session.select("a");
    session.set_sort(Sort {
        key: SortKey::Size,
        descending: true,
    });
    let names: Vec<String> = session
        .tree()
        .unwrap()
        .rows()
        .into_iter()
        .map(|r| r.path)
        .collect();
    assert_eq!(names, vec!["", "b", "a"]);
    assert_eq!(session.tree().unwrap().selected(), Some("a"));
}

#[test]
fn an_opening_error_is_the_view() {
    let mut session = opened();
    session.on_event(Event::Failed {
        opening: 0,
        generation: None,
        kind: ErrorKind::FolderMissing,
        detail: "x".to_owned(),
    });
    assert_eq!(session.view(), View::Error(ErrorKind::FolderMissing));
}

#[test]
fn a_failed_question_from_an_older_view_is_dropped_like_any_late_answer() {
    let mut session = opened();
    session.on_event(folders(&[("", 1), ("a", 2)]));
    let stale = session.generation().saturating_sub(1);
    session.on_event(Event::Failed {
        opening: 0,
        generation: Some(stale),
        kind: ErrorKind::FolderMissing,
        detail: "x".to_owned(),
    });
    assert_eq!(session.error(), None);
    session.on_event(Event::Failed {
        opening: 0,
        generation: Some(session.generation()),
        kind: ErrorKind::FolderMissing,
        detail: "x".to_owned(),
    });
    assert_eq!(session.error(), Some(ErrorKind::FolderMissing));
}

#[test]
fn a_tile_error_is_not_shown_as_a_window_error() {
    let mut session = opened();
    session.on_event(Event::Failed {
        opening: 0,
        generation: None,
        kind: ErrorKind::DamagedPicture,
        detail: "x".to_owned(),
    });
    assert_eq!(session.error(), None);
}

#[test]
fn the_selected_folder_on_disk_joins_the_root_and_the_path() {
    let mut session = opened();
    session.on_event(folders(&[("", 1), ("a/b", 1)]));
    session.select("a/b");
    assert_eq!(
        session.selected_on_disk().unwrap(),
        camino::Utf8Path::new("/Users/k/Pictures/Trip/a/b")
    );
}

#[test]
fn a_photo_on_disk_joins_the_root_and_its_path() {
    let session = opened();
    assert_eq!(
        session.on_disk("a/b/IMG_1.jpg"),
        std::path::Path::new("/Users/k/Pictures/Trip/a/b/IMG_1.jpg")
    );
}

#[test]
fn an_empty_first_list_still_selects_the_top_folder_once_photos_arrive() {
    let (mut session, _) = Session::open("/p", None, Sort::default(), Some("a".to_owned()), 0);
    session.on_event(folders(&[]));
    assert_eq!(session.tree().unwrap().selected(), None);
    let commands = session.on_event(folders(&[("", 1), ("a", 2)]));
    assert_eq!(session.tree().unwrap().selected(), Some("a"));
    assert_eq!(counts(&commands), vec![("a".to_owned(), 1)]);
}

fn rows(commands: &[Command]) -> Vec<(String, usize, u64)> {
    commands
        .iter()
        .filter_map(|c| match c {
            Command::Rows {
                folder,
                len,
                generation,
                ..
            } => Some((folder.clone(), *len, *generation)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_count_answer_asks_for_all_the_folders_photos() {
    let mut session = opened();
    session.on_event(folders(&[("", 3)]));
    let commands = session.on_event(Event::Count {
        folder: String::new(),
        generation: 1,
        count: 3,
    });
    assert_eq!(rows(&commands), vec![(String::new(), 3, 1)]);
    assert_eq!(session.photos().unwrap().len(), 3);
}

#[test]
fn the_same_count_again_keeps_the_tiles_and_asks_nothing() {
    let mut session = opened();
    session.on_event(folders(&[("", 3)]));
    let count = Event::Count {
        folder: String::new(),
        generation: 1,
        count: 3,
    };
    session.on_event(count.clone());
    session.on_event(Event::ThumbnailReady {
        path: "a.jpg".to_owned(),
        edge: 256,
        generation: 1,
        file: "/c/a.jpg".to_owned(),
    });
    assert_eq!(session.on_event(count), Vec::new());
}

#[test]
fn changing_the_sort_starts_a_new_generation_and_asks_again() {
    let mut session = opened();
    session.on_event(folders(&[("", 3)]));
    let commands = session.set_sort(Sort {
        key: SortKey::Date,
        descending: true,
    });
    assert_eq!(counts(&commands), vec![(String::new(), 2)]);
    assert!(session.photos().is_none());
}

#[test]
fn with_no_photos_in_the_top_folder_the_first_folder_with_photos_is_selected() {
    let mut session = opened();
    session.on_event(folders(&[("b", 2), ("a/inner", 1), ("c", 3)]));
    // "a" itself has none of its own; "b" is the first shown folder that has some.
    assert_eq!(session.tree().unwrap().selected(), Some("b"));
}

#[path = "session_events_tests.rs"]
mod events;

#[test]
fn a_folder_name_with_a_colon_is_shown_as_finder_would_show_it() {
    let mut session = opened();
    session.on_event(folders(&[("Edited B:W", 4)]));
    session.select("Edited B:W");
    assert_eq!(
        session.view(),
        View::Folder {
            name: leoht_ui_model::display_folder_name("Edited B:W"),
            photos: 4
        }
    );
}
