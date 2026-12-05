#![allow(clippy::unwrap_used, reason = "tests")]

use leoht_backend::{Command, Want};
use leoht_ui_model::{ErrorKind, PhotoEntry};

use super::{FolderPhotos, Tile};

fn entry(i: usize) -> PhotoEntry {
    PhotoEntry {
        path: format!("f/IMG_{i:05}.jpg"),
        name: format!("IMG_{i:05}.jpg"),
        size_bytes: 1000,
        modified_unix_secs: 0,
        placeholder: None,
    }
}

fn filled(n: usize) -> FolderPhotos {
    let mut photos = FolderPhotos::new("f", 7, n);
    photos.take_rows(0, (0..n).map(entry).collect());
    photos
}

fn asked(commands: &[Command]) -> Vec<(Want, usize)> {
    commands
        .iter()
        .filter_map(|c| match c {
            Command::Thumbnails {
                paths,
                want,
                generation: 7,
                ..
            } => Some((*want, paths.len())),
            _ => None,
        })
        .collect()
}

#[test]
fn before_the_rows_arrive_every_tile_is_loading() {
    let photos = FolderPhotos::new("f", 7, 3);
    assert_eq!(photos.len(), 3);
    assert_eq!(photos.tile(2), Tile::Loading);
    assert!(photos.entry(2).is_none());
}

#[test]
fn visible_tiles_are_asked_for_first_then_the_margin_and_only_once() {
    let mut photos = filled(100);
    let commands = photos.thumbnails_for(0..12, 12..24, 256);
    assert_eq!(
        asked(&commands),
        vec![(Want::Visible, 12), (Want::Prefetch, 12)]
    );
    assert_eq!(photos.thumbnails_for(0..12, 12..24, 256), Vec::new());
}

#[test]
fn a_larger_edge_asks_again() {
    let mut photos = filled(10);
    photos.thumbnails_for(0..4, 4..4, 256);
    let commands = photos.thumbnails_for(0..4, 4..4, 512);
    assert_eq!(asked(&commands), vec![(Want::Visible, 4)]);
}

#[test]
fn a_photo_the_catalogue_already_cannot_show_is_never_asked_for() {
    let mut photos = FolderPhotos::new("f", 7, 2);
    let mut heic = entry(1);
    heic.placeholder = Some(ErrorKind::UnsupportedHeic);
    photos.take_rows(0, vec![entry(0), heic]);
    let commands = photos.thumbnails_for(0..2, 2..2, 256);
    assert_eq!(asked(&commands), vec![(Want::Visible, 1)]);
    assert_eq!(
        photos.tile(1),
        Tile::Placeholder(ErrorKind::UnsupportedHeic)
    );
}

#[test]
fn ten_thousand_photos_ask_only_for_what_is_on_screen_and_ahead() {
    let mut photos = filled(10_000);
    let commands = photos.thumbnails_for(0..30, 30..50, 256);
    let total: usize = asked(&commands).iter().map(|(_, n)| n).sum();
    assert_eq!(total, 50);
}

#[test]
fn ready_and_placeholder_answers_fill_the_tiles() {
    let mut photos = filled(3);
    photos.take_ready("f/IMG_00000.jpg", 256, "/cache/a.jpg");
    photos.take_placeholder("f/IMG_00001.jpg", ErrorKind::DamagedEmpty);
    assert_eq!(
        photos.tile(0),
        Tile::Ready {
            file: "/cache/a.jpg".to_owned(),
            edge: 256
        }
    );
    assert_eq!(photos.tile(1), Tile::Placeholder(ErrorKind::DamagedEmpty));
    assert_eq!(photos.tile(2), Tile::Loading);
}

#[test]
fn a_forgotten_tile_is_asked_for_again() {
    let mut photos = filled(3);
    photos.thumbnails_for(0..3, 3..3, 256);
    photos.take_ready("f/IMG_00000.jpg", 256, "/cache/a.jpg");
    photos.forget("f/IMG_00000.jpg");
    let commands = photos.thumbnails_for(0..3, 3..3, 256);
    assert_eq!(asked(&commands), vec![(Want::Visible, 1)]);
}

#[test]
fn rows_past_the_count_are_ignored() {
    let mut photos = FolderPhotos::new("f", 7, 2);
    photos.take_rows(1, vec![entry(1), entry(2), entry(3)]);
    assert!(photos.entry(0).is_none());
    assert_eq!(photos.entry(1).unwrap().name, "IMG_00001.jpg");
    assert_eq!(photos.len(), 2);
}

#[test]
fn a_smaller_thumbnail_finishing_late_never_replaces_a_sharper_one() {
    let mut photos = filled(1);
    let path = entry(0).path;
    photos.take_ready(&path, 512, "/c/512.png");
    photos.take_ready(&path, 256, "/c/256.png");
    assert_eq!(
        photos.tile(0),
        Tile::Ready {
            file: "/c/512.png".to_owned(),
            edge: 512
        }
    );
    photos.take_ready(&path, 512, "/c/512-new.png");
    assert!(matches!(photos.tile(0), Tile::Ready { file, .. } if file == "/c/512-new.png"));
}

#[test]
fn refreshed_rows_forget_where_a_replaced_photo_was() {
    let mut photos = filled(1);
    let mut other = entry(0);
    other.path = "f/other.jpg".to_owned();
    photos.take_rows(0, vec![other]);
    assert_eq!(photos.index_of(&entry(0).path), None);
    assert_eq!(photos.index_of("f/other.jpg"), Some(0));
}
