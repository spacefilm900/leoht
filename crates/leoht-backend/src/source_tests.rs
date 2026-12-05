use leoht_core::{Photo, PhotoFormat, RelPath};

use super::*;

fn photo(path: &str, bytes: u64, modified: i64) -> Photo {
    Photo::new(
        RelPath::new(path).unwrap(),
        PhotoFormat::Jpeg,
        bytes,
        modified,
    )
}

#[test]
fn folder_stats_add_up_size_and_keep_the_newest_date_per_folder() {
    let source = CatalogSource::new(vec![
        photo("a.jpg", 10, 5),
        photo("trip/b.jpg", 100, 50),
        photo("trip/c.jpg", 200, 40),
    ]);
    let stats = source.folder_stats();
    assert_eq!(
        stats,
        [
            FolderStat {
                path: String::new(),
                photo_count: 1,
                total_bytes: 10,
                newest_unix_secs: 5,
            },
            FolderStat {
                path: "trip".to_owned(),
                photo_count: 2,
                total_bytes: 300,
                newest_unix_secs: 50,
            },
        ]
    );
}

fn sized(path: &str, size: u64) -> Photo {
    Photo::new(
        leoht_core::RelPath::new(path).unwrap(),
        leoht_core::PhotoFormat::Jpeg,
        size,
        0,
    )
}

#[test]
fn an_update_for_a_file_that_has_changed_since_is_ignored() {
    let mut source = CatalogSource::new(vec![sized("a.jpg", 2)]);
    let mut learned = sized("a.jpg", 1);
    learned.hash = Some(leoht_core::ContentHash::from_hex(&"ab".repeat(32)).unwrap());
    source.update(vec![learned.clone()]);
    assert_eq!(source.photo("a.jpg").unwrap().hash, None);
    learned.size_bytes = 2;
    source.update(vec![learned]);
    assert!(source.photo("a.jpg").unwrap().hash.is_some());
}
