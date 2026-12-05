#![allow(clippy::unwrap_used, reason = "tests")]

use std::time::{Duration, UNIX_EPOCH};

use camino::{Utf8Path, Utf8PathBuf};

use super::{CheckError, baseline_file, compare, keep_first, read_kept, snapshot};

fn temp() -> (tempfile::TempDir, Utf8PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = Utf8PathBuf::from_path_buf(dir.path().canonicalize().unwrap()).unwrap();
    (dir, path)
}

#[test]
fn a_folder_nobody_touched_compares_unchanged() {
    let (_t, dir) = temp();
    std::fs::create_dir_all(dir.join("a/.hidden")).unwrap();
    std::fs::write(dir.join("a/x.jpg"), b"xx").unwrap();
    std::fs::write(dir.join("a/.hidden/y.jpg"), b"y").unwrap();
    let before = snapshot(&dir).unwrap();
    assert_eq!(before.files.len(), 2);
    let after = compare(&before, &snapshot(&dir).unwrap());
    assert!(after.unchanged());
    assert_eq!(after.files, 2);
}

#[test]
fn a_changed_an_added_and_a_removed_file_are_all_reported() {
    let (_t, dir) = temp();
    std::fs::write(dir.join("keep.jpg"), b"k").unwrap();
    std::fs::write(dir.join("edit.jpg"), b"e").unwrap();
    std::fs::write(dir.join("gone.jpg"), b"g").unwrap();
    let before = snapshot(&dir).unwrap();
    std::fs::write(dir.join("edit.jpg"), b"edited").unwrap();
    std::fs::remove_file(dir.join("gone.jpg")).unwrap();
    std::fs::write(dir.join("new.jpg"), b"n").unwrap();
    let after = compare(&before, &snapshot(&dir).unwrap());
    assert_eq!(after.changed, vec!["edit.jpg", "gone.jpg", "new.jpg"]);
    // keep, edit, gone and new: four distinct paths were compared.
    assert_eq!(after.files, 4);
}

#[test]
fn the_count_is_of_distinct_paths_when_one_file_replaces_another() {
    let (_t, dir) = temp();
    std::fs::write(dir.join("a.jpg"), b"a").unwrap();
    std::fs::write(dir.join("b.jpg"), b"b").unwrap();
    let before = snapshot(&dir).unwrap();
    std::fs::remove_file(dir.join("b.jpg")).unwrap();
    std::fs::write(dir.join("c.jpg"), b"c").unwrap();
    let after = compare(&before, &snapshot(&dir).unwrap());
    assert_eq!(after.files, 3);
    assert_eq!(after.changed.len(), 2);
}

#[test]
fn the_first_snapshot_is_kept_across_runs() {
    let (_p, photos) = temp();
    let (_d, data) = temp();
    std::fs::write(photos.join("a.jpg"), b"a").unwrap();
    let first = keep_first(&data, &photos).unwrap();
    std::fs::write(photos.join("b.jpg"), b"b").unwrap();
    // A second run must not replace the first record, or a change between runs would hide.
    let second = keep_first(&data, &photos).unwrap();
    assert_eq!(first, second);
    assert_eq!(read_kept(&data, &photos).unwrap(), Some(first));
    assert_eq!(
        read_kept(&data, Utf8Path::new("/some/other/folder")).unwrap(),
        None
    );
}

#[test]
fn opening_another_folder_keeps_the_first_snapshot_of_each() {
    let (_a, a) = temp();
    let (_b, b) = temp();
    let (_d, data) = temp();
    std::fs::write(a.join("a.jpg"), b"a").unwrap();
    std::fs::write(b.join("b.jpg"), b"b").unwrap();
    let first_a = keep_first(&data, &a).unwrap();
    keep_first(&data, &b).unwrap();
    std::fs::write(a.join("a.jpg"), b"changed").unwrap();
    assert_eq!(keep_first(&data, &a).unwrap(), first_a);
    let now = snapshot(&a).unwrap();
    assert_eq!(compare(&first_a, &now).changed, vec!["a.jpg"]);
}

#[test]
fn a_damaged_record_is_an_error_and_is_not_replaced() {
    let (_p, photos) = temp();
    let (_d, data) = temp();
    let file = baseline_file(&data, &photos);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "not json").unwrap();
    assert!(matches!(
        read_kept(&data, &photos),
        Err(CheckError::Damaged(_))
    ));
    assert!(keep_first(&data, &photos).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "not json");
}

#[test]
fn modification_times_before_1970_are_kept_apart() {
    let (_t, dir) = temp();
    let file = dir.join("old.jpg");
    std::fs::write(&file, b"o").unwrap();
    let set = |secs| {
        let f = std::fs::File::options().write(true).open(&file).unwrap();
        f.set_modified(UNIX_EPOCH - Duration::from_secs(secs))
            .unwrap();
    };
    set(100);
    let before = snapshot(&dir).unwrap();
    assert!(before.files["old.jpg"].1 < 0, "{:?}", before.files);
    set(200);
    let after = compare(&before, &snapshot(&dir).unwrap());
    assert_eq!(after.changed, vec!["old.jpg"]);
}

#[test]
fn a_folder_that_holds_or_lies_inside_the_working_folder_is_refused() {
    let (_t, trial) = temp();
    let data = trial.join("data");
    std::fs::create_dir_all(data.join("cache")).unwrap();
    std::fs::write(trial.join("a.jpg"), b"a").unwrap();
    // The trial folder itself, the working folder itself, and a folder inside it: the check
    // would write into the chosen folder, so it refuses before writing anything.
    for chosen in [trial.clone(), data.clone(), data.join("cache")] {
        assert!(
            matches!(keep_first(&data, &chosen), Err(CheckError::Overlaps)),
            "{chosen}"
        );
        assert!(!baseline_file(&data, &chosen).exists());
    }
    assert!(!data.join("folder-check").exists());
    let (_o, other) = temp();
    assert!(keep_first(&data, &other).is_ok());
}

#[cfg(unix)]
#[test]
fn a_working_folder_not_made_yet_and_reached_through_a_link_still_overlaps() {
    let (_t, real) = temp();
    let trial = real.join("trial");
    std::fs::create_dir_all(&trial).unwrap();
    std::fs::write(trial.join("a.jpg"), b"a").unwrap();
    let alias = real.join("alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    // The working folder does not exist yet and is reached through a link.
    let data = alias.join("trial").join("data");
    assert!(matches!(
        keep_first(&data, &trial),
        Err(CheckError::Overlaps)
    ));
    assert!(!trial.join("data").exists());
    // Not made yet, but plainly elsewhere: no overlap, so the first record is kept.
    let (_o, other) = temp();
    assert!(keep_first(&other.join("data"), &trial).is_ok());
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_is_refused_rather_than_renamed() {
    use std::os::unix::ffi::OsStrExt as _;
    let (_t, dir) = temp();
    let name = std::ffi::OsStr::from_bytes(b"bad\xff.jpg");
    std::fs::write(dir.as_std_path().join(name), b"x").unwrap();
    assert!(matches!(snapshot(&dir), Err(CheckError::NotUtf8(_))));
}
