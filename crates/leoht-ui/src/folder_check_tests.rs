#![allow(clippy::unwrap_used, reason = "tests")]

use super::{compare, keep_first, read_kept, snapshot};

#[test]
fn a_folder_nobody_touched_compares_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("a/.hidden")).unwrap();
    std::fs::write(dir.path().join("a/x.jpg"), b"xx").unwrap();
    std::fs::write(dir.path().join("a/.hidden/y.jpg"), b"y").unwrap();
    let before = snapshot(dir.path()).unwrap();
    assert_eq!(before.files.len(), 2);
    let after = compare(&before, &snapshot(dir.path()).unwrap());
    assert!(after.unchanged());
    assert_eq!(after.files, 2);
}

#[test]
fn a_changed_an_added_and_a_removed_file_are_all_reported() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("keep.jpg"), b"k").unwrap();
    std::fs::write(dir.path().join("edit.jpg"), b"e").unwrap();
    std::fs::write(dir.path().join("gone.jpg"), b"g").unwrap();
    let before = snapshot(dir.path()).unwrap();
    std::fs::write(dir.path().join("edit.jpg"), b"edited").unwrap();
    std::fs::remove_file(dir.path().join("gone.jpg")).unwrap();
    std::fs::write(dir.path().join("new.jpg"), b"n").unwrap();
    let after = compare(&before, &snapshot(dir.path()).unwrap());
    assert_eq!(after.changed, vec!["edit.jpg", "gone.jpg", "new.jpg"]);
}

#[test]
fn the_first_snapshot_is_kept_across_runs() {
    let photos = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    std::fs::write(photos.path().join("a.jpg"), b"a").unwrap();
    let first = keep_first(data.path(), photos.path()).unwrap();
    std::fs::write(photos.path().join("b.jpg"), b"b").unwrap();
    // A second run must not replace the first record, or a change between runs would hide.
    let second = keep_first(data.path(), photos.path()).unwrap();
    assert_eq!(first, second);
    let root = photos.path().to_string_lossy().into_owned();
    assert_eq!(read_kept(data.path(), &root), Some(first));
    assert_eq!(read_kept(data.path(), "/some/other/folder"), None);
}
