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
