//! Unit tests for `PathFilter`: single-path answers must agree with the walk.

use std::fs;

use camino::Utf8PathBuf;

use super::*;

fn setup(ignore: &[&str]) -> (tempfile::TempDir, Utf8PathBuf, PathFilter) {
    let dir = tempfile::tempdir().unwrap();
    let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
    let config = LibraryConfig {
        ignore: ignore.iter().map(|s| (*s).to_owned()).collect(),
        ..LibraryConfig::default()
    };
    let filter = PathFilter::new(&root, &config).unwrap();
    (dir, root, filter)
}

#[test]
fn hidden_and_ignored_folders_hide_everything_below_them() {
    let (_dir, root, f) = setup(&["Backups/", "*.tmp.jpg"]);
    assert!(f.is_listed(&root.join("a/b.jpg"), false));
    assert!(f.is_listed(&root, true), "the root is always listed");
    assert!(!f.is_listed(&root.join(".cache/b.jpg"), false));
    assert!(!f.is_listed(&root.join("a/.hidden.jpg"), false));
    assert!(!f.is_listed(&root.join("Backups/2020/b.jpg"), false));
    assert!(!f.is_listed(&root.join("Backups"), true));
    assert!(
        f.is_listed(&root.join("Backups"), false),
        "a file named Backups"
    );
    assert!(!f.is_listed(&root.join("a/x.tmp.jpg"), false));
    assert!(!f.is_listed(Utf8Path::new("/somewhere/else.jpg"), false));
}

#[test]
fn stat_photo_reports_facts_for_photos_only() {
    let (_dir, root, f) = setup(&[]);
    fs::write(root.join("a.jpg"), b"12345").unwrap();
    fs::write(root.join("notes.txt"), b"x").unwrap();
    fs::create_dir(root.join("dir.jpg")).unwrap();
    let found = f.stat_photo(&root.join("a.jpg")).unwrap().unwrap();
    assert_eq!((found.rel.as_str(), found.size_bytes), ("a.jpg", 5));
    assert_eq!(f.stat_photo(&root.join("notes.txt")), Ok(None));
    assert_eq!(f.stat_photo(&root.join("dir.jpg")), Ok(None), "a folder");
    assert_eq!(f.stat_photo(&root.join("gone.jpg")), Ok(None));
}

#[test]
fn stat_photo_respects_switched_off_formats_and_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
    let mut config = LibraryConfig::default();
    config.formats.insert("png".to_owned(), false);
    let f = PathFilter::new(&root, &config).unwrap();
    fs::write(root.join("a.png"), b"x").unwrap();
    assert_eq!(f.stat_photo(&root.join("a.png")), Ok(None));
    #[cfg(unix)]
    {
        fs::write(root.join("real.jpg"), b"x").unwrap();
        std::os::unix::fs::symlink(root.join("real.jpg"), root.join("link.jpg")).unwrap();
        assert_eq!(
            f.stat_photo(&root.join("link.jpg")),
            Err(SkipReason::Symlink)
        );
    }
}

#[cfg(unix)]
#[test]
fn nothing_below_a_symlinked_folder_is_part_of_the_library() {
    let (_dir, root, f) = setup(&[]);
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("photo.jpg"), b"x").unwrap();
    std::os::unix::fs::symlink(outside.path(), root.join("link")).unwrap();
    fs::create_dir(root.join("real")).unwrap();
    fs::write(root.join("real/p.jpg"), b"x").unwrap();
    assert!(f.through_symlink(&root.join("link/photo.jpg")));
    assert!(f.through_symlink(&root.join("link/deeper/photo.jpg")));
    assert!(!f.through_symlink(&root.join("real/p.jpg")));
    assert!(!f.through_symlink(&root.join("photo.jpg")));
    assert!(matches!(
        f.stat_photo(&root.join("link/photo.jpg")),
        Err(SkipReason::Symlink)
    ));
    assert!(f.stat_photo(&root.join("real/p.jpg")).unwrap().is_some());
}
