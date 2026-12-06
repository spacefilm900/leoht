//! The view's routing, with plain values: no backend, no window.

use leoht_backend::{Command, Event};
use leoht_ui_model::{Action, FolderStat, PhotoEntry};

use super::{Out, View};
use crate::dto::UiEvent;

fn stat(path: &str, photos: u64) -> FolderStat {
    FolderStat {
        path: path.to_owned(),
        photo_count: photos,
        total_bytes: photos * 1000,
        newest_unix_secs: 0,
    }
}

fn photo(path: &str) -> PhotoEntry {
    PhotoEntry {
        path: path.to_owned(),
        name: path.rsplit('/').next().unwrap_or(path).to_owned(),
        size_bytes: 1,
        modified_unix_secs: 0,
        placeholder: None,
    }
}

/// A view opened as opening 10 with `Trip` (no photos of its own) holding two folders.
fn opened() -> (View, Out) {
    let (mut view, command) = View::open("/photos/Trip", None, None, 10);
    assert!(matches!(command, Command::Open { opening: 10, .. }));
    let out = view.on_event(Event::Folders {
        opening: 10,
        folders: vec![stat("2:9-5:9", 3), stat("Split/Day 1", 2)],
    });
    (view, out)
}

fn folder_events(out: &Out) -> Vec<&crate::dto::FolderView> {
    out.ui
        .iter()
        .filter_map(|e| match e {
            UiEvent::Folder(f) => Some(f),
            _ => None,
        })
        .collect()
}

#[test]
fn the_top_folder_is_selected_and_shows_its_subfolders_as_tiles() {
    let (view, out) = opened();
    assert_eq!(view.selected(), Some(""));
    assert_eq!(view.generation(), 11, "selecting starts a new generation");
    let folder = folder_events(&out)[0];
    let names: Vec<_> = folder.subfolders.iter().map(|t| t.name.as_str()).collect();
    let colon = if cfg!(target_os = "macos") {
        "2/9-5/9"
    } else {
        "2:9-5:9"
    };
    assert_eq!(names, [colon, "Split"]);
    assert_eq!(folder.total, 5);
    // One question per tile for its cover: the first folder with photos inside it.
    let covers: Vec<_> = out
        .commands
        .iter()
        .filter_map(|c| match c {
            Command::Rows {
                folder,
                len: crate::present::COVER_CANDIDATES,
                ..
            } => Some(folder.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(covers, ["2:9-5:9", "Split/Day 1"]);
}

#[test]
fn a_cover_answer_fills_its_tile_with_a_photo_that_can_be_drawn() {
    let (mut view, _) = opened();
    let out = view.on_event(Event::Rows {
        folder: "Split/Day 1".to_owned(),
        generation: 11,
        start: 0,
        photos: vec![
            PhotoEntry {
                placeholder: Some(leoht_ui_model::ErrorKind::UnsupportedHeic),
                ..photo("Split/Day 1/a.heic")
            },
            photo("Split/Day 1/a.jpg"),
        ],
    });
    let tile = &folder_events(&out)[0].subfolders[1];
    assert_eq!(tile.path, "Split");
    assert_eq!(tile.cover.as_deref(), Some("Split/Day 1/a.jpg"));
}

#[test]
fn clicking_a_tile_selects_that_folder_and_drops_late_answers() {
    let (mut view, _) = opened();
    let out = view.select("2:9-5:9");
    assert_eq!(view.selected(), Some("2:9-5:9"));
    assert!(
        out.commands
            .contains(&Command::CancelOlderThan { generation: 12 })
    );
    assert!(out.commands.contains(&Command::Count {
        folder: "2:9-5:9".to_owned(),
        generation: 12
    }));
    assert!(
        folder_events(&out)[0].subfolders.is_empty(),
        "it has photos: no tiles"
    );
    // An answer for the old view is dropped.
    let late = view.on_event(Event::Count {
        folder: String::new(),
        generation: 11,
        count: 0,
    });
    assert_eq!(late, Out::default());
}

#[test]
fn rows_for_the_selected_folder_go_to_the_grid() {
    let (mut view, _) = opened();
    view.select("2:9-5:9");
    assert!(
        view.rows(11, 0, 50).is_none(),
        "an old generation asks nothing"
    );
    let Some(Command::Rows {
        folder, start, len, ..
    }) = view.rows(12, 0, 50)
    else {
        panic!("a rows question");
    };
    assert_eq!((folder.as_str(), start, len), ("2:9-5:9", 0, 50));
    let out = view.on_event(Event::Rows {
        folder: "2:9-5:9".to_owned(),
        generation: 12,
        start: 0,
        photos: vec![photo("2:9-5:9/x.jpg")],
    });
    let UiEvent::Rows(rows) = &out.ui[0] else {
        panic!("rows for the grid");
    };
    assert_eq!(rows.photos[0].path, "2:9-5:9/x.jpg");
}

#[test]
fn the_arrow_keys_follow_the_models_folder_list() {
    let (mut view, _) = opened();
    let out = view.key(Action::NextFolder);
    assert_eq!(view.selected(), Some("2:9-5:9"));
    assert!(matches!(out.ui[0], UiEvent::Tree(_)));
    view.key(Action::NextFolder);
    view.key(Action::ExpandFolder);
    let out = view.key(Action::ExpandFolder);
    assert_eq!(view.selected(), Some("Split/Day 1"));
    assert_ne!(out.commands, []);
}

#[test]
fn a_wanted_folder_is_selected_when_the_scan_finds_it() {
    let (mut view, _) = View::open("/p", None, Some("b".to_owned()), 1);
    view.on_event(Event::Folders {
        opening: 1,
        folders: vec![stat("a", 1)],
    });
    assert_eq!(view.selected(), Some(""));
    view.on_event(Event::Folders {
        opening: 1,
        folders: vec![stat("a", 1), stat("b", 1)],
    });
    assert_eq!(view.selected(), Some("b"));
}

#[test]
fn news_from_another_opening_is_ignored() {
    let (mut view, _) = opened();
    let out = view.on_event(Event::Scanning {
        opening: 3,
        found: 9,
        committed: 9,
    });
    assert_eq!(out, Out::default());
    let out = view.on_event(Event::ScanFinished {
        opening: 10,
        photos: 5,
        damaged: 0,
    });
    assert!(matches!(&out.ui[0], UiEvent::Scan(s) if s.done && s.photos == 5));
}

#[test]
fn an_empty_first_list_still_selects_the_top_folder_once_photos_appear() {
    let (mut view, _) = View::open("/p", None, None, 1);
    view.on_event(Event::Folders {
        opening: 1,
        folders: Vec::new(),
    });
    assert_eq!(view.selected(), None);
    let out = view.on_event(Event::Folders {
        opening: 1,
        folders: vec![stat("a/b", 2)],
    });
    assert_eq!(view.selected(), Some(""));
    assert_eq!(folder_events(&out).len(), 1);
}

#[test]
fn a_finished_scan_counts_the_selected_folder_again() {
    let (mut view, _) = opened();
    let generation = view.generation();
    let out = view.on_event(Event::ScanFinished {
        opening: 10,
        photos: 5,
        damaged: 0,
    });
    assert_eq!(
        out.commands,
        vec![Command::Count {
            folder: String::new(),
            generation
        }]
    );
}

#[test]
fn a_wanted_folder_survives_an_empty_list_and_a_list_without_it() {
    let (mut view, _) = View::open("/p", None, Some("b".to_owned()), 1);
    view.on_event(Event::Folders {
        opening: 1,
        folders: Vec::new(),
    });
    view.on_event(Event::Folders {
        opening: 1,
        folders: vec![stat("a", 1)],
    });
    assert_eq!(view.selected(), Some(""));
    view.on_event(Event::Folders {
        opening: 1,
        folders: vec![stat("a", 1), stat("b", 1)],
    });
    assert_eq!(view.selected(), Some("b"));
}

#[test]
fn a_cover_is_looked_for_again_when_the_folder_gains_photos() {
    use leoht_ui_model::{FolderTree, Sort, TreeView};

    use crate::present::Covers;
    let view = |a: u64| {
        let mut view = TreeView::new(FolderTree::build(
            vec![stat("a", a), stat("b", 1)],
            "Trip",
            Sort::default(),
        ));
        view.select("");
        view
    };
    let mut covers = Covers::default();
    let first = covers.ask(&view(1), 5, Sort::default());
    assert_eq!(first.len(), 2, "one question per source folder");
    assert!(
        covers.ask(&view(1), 5, Sort::default()).is_empty(),
        "asked once"
    );
    // The first answer has only an unsupported photo; the folder then gains a drawable one.
    let mut heic = photo("a/1.heic");
    heic.placeholder = Some(leoht_ui_model::ErrorKind::Unexpected);
    covers.arrived("a", &[heic]);
    assert_eq!(covers.of("a"), None);
    covers.forget();
    assert_eq!(covers.ask(&view(2), 5, Sort::default()).len(), 2);
    covers.arrived("a", &[photo("a/2.jpg")]);
    assert_eq!(covers.of("a").as_deref(), Some("a/2.jpg"));
}

#[test]
fn a_reloaded_web_view_is_told_again_what_is_open() {
    let (mut view, _) = opened();
    view.on_event(Event::ScanFinished {
        opening: 10,
        photos: 5,
        damaged: 0,
    });
    let again = view.replay();
    assert!(matches!(again.first(), Some(UiEvent::Opened(_))));
    assert!(again.iter().any(|e| matches!(e, UiEvent::Tree(_))));
    assert!(
        again
            .iter()
            .any(|e| matches!(e, UiEvent::Scan(s) if s.done))
    );
    assert!(again.iter().any(|e| matches!(e, UiEvent::Folder(_))));
}
