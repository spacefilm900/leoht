//! Tests for the read-only second connection a UI's query thread uses.

use camino::Utf8PathBuf;
use leoht_core::{ContentHash, PhotoFormat, RelPath};

use super::*;

fn photo(path: &str) -> Photo {
    Photo::new(
        RelPath::new(path).unwrap(),
        PhotoFormat::Jpeg,
        42,
        1_700_000_000,
    )
}

fn db() -> (tempfile::TempDir, Utf8PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = Utf8PathBuf::from_path_buf(dir.path().join("catalog.sqlite")).unwrap();
    (dir, path)
}

#[test]
fn a_read_only_connection_sees_each_batch_the_writer_commits() {
    let (_dir, path) = db();
    let mut writer = Catalog::open(&path).unwrap();
    let reader = Catalog::open_read_only(&path).unwrap();
    assert_eq!(reader.photo_count().unwrap(), 0);
    writer
        .upsert_photos(&[photo("a.jpg"), photo("b.jpg")])
        .unwrap();
    assert_eq!(reader.photo_count().unwrap(), 2);
    writer.upsert_photos(&[photo("c.jpg")]).unwrap();
    assert_eq!(reader.photos().unwrap().len(), 3);
    assert_eq!(reader.folder_counts().unwrap(), [(String::new(), 3)]);
}

#[test]
fn a_read_only_connection_cannot_write() {
    let (_dir, path) = db();
    Catalog::open(&path)
        .unwrap()
        .upsert_photos(&[photo("a.jpg")])
        .unwrap();
    let mut reader = Catalog::open_read_only(&path).unwrap();
    assert!(reader.upsert_photos(&[photo("b.jpg")]).is_err());
    assert!(
        reader
            .set_hash(
                &RelPath::new("a.jpg").unwrap(),
                &ContentHash::from_hex(&"0".repeat(64)).unwrap()
            )
            .is_err()
    );
    assert_eq!(reader.photo_count().unwrap(), 1);
}

#[test]
fn opening_a_missing_catalog_read_only_fails_and_creates_nothing() {
    let (_dir, path) = db();
    assert!(Catalog::open_read_only(&path).is_err());
    assert!(!path.exists());
}
