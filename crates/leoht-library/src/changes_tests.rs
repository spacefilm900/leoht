//! Unit tests for `Library::apply_changes`: the catalog follows a handful of
//! changed paths, and only those paths are looked at.

use std::fs;
use std::time::{Duration, SystemTime};

use camino::Utf8PathBuf;
use leoht_core::RelPath;
use leoht_testkit::{LibrarySpec, generate_library};

use super::*;

struct Fixture {
    _dirs: (tempfile::TempDir, tempfile::TempDir),
    root: Utf8PathBuf,
    lib: Library,
}

fn utf8(dir: &tempfile::TempDir) -> Utf8PathBuf {
    Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap()
}

/// A scanned library of 40 generated photos in folders of 10 (all JPEG/PNG/stand-ins).
fn fixture() -> Fixture {
    let (lib_dir, cache_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = utf8(&lib_dir);
    generate_library(
        &root,
        &LibrarySpec {
            count: 40,
            photos_per_folder: 10,
            ..LibrarySpec::default()
        },
    )
    .unwrap();
    let mut lib = Library::open(&root, Some(&utf8(&cache_dir))).unwrap();
    lib.scan(|_| {}).unwrap();
    // `Library` canonicalises the root (macOS temp dirs are symlinks).
    let root = lib.paths().root.clone();
    Fixture {
        _dirs: (lib_dir, cache_dir),
        root,
        lib,
    }
}

impl Fixture {
    /// The first catalogued JPEG, as (relative path, absolute path).
    fn a_jpeg(&self) -> (RelPath, Utf8PathBuf) {
        let photo = self
            .lib
            .catalog()
            .photos()
            .unwrap()
            .into_iter()
            .find(|p| p.format == leoht_core::PhotoFormat::Jpeg)
            .expect("fixture has a jpeg");
        let abs = photo.path.to_absolute(&self.root);
        (photo.path, abs)
    }

    fn count(&self) -> u64 {
        self.lib.catalog().photo_count().unwrap()
    }

    fn has(&self, rel: &str) -> bool {
        self.lib
            .catalog()
            .photo(&RelPath::new(rel).unwrap())
            .unwrap()
            .is_some()
    }
}

#[test]
fn a_new_file_is_added_and_nothing_else_is_probed() {
    let mut f = fixture();
    let (_, existing) = f.a_jpeg();
    let new = f.root.join("brand-new.jpg");
    fs::copy(&existing, &new).unwrap();
    let summary = f.lib.apply_changes(&[new]).unwrap();
    assert_eq!((summary.added, summary.updated, summary.removed), (1, 0, 0));
    assert_eq!(summary.probed, 1, "{summary:?}");
    assert_eq!(f.count(), 41);
    assert!(f.has("brand-new.jpg"));
}

#[test]
fn a_changed_file_is_probed_again_and_an_untouched_one_is_not() {
    let mut f = fixture();
    let (rel, abs) = f.a_jpeg();
    let before = f.lib.catalog().photo(&rel).unwrap().unwrap();
    // Same photo content under a later time and a different size.
    let mut bytes = fs::read(&abs).unwrap();
    bytes.extend_from_slice(b"trailing bytes");
    fs::write(&abs, bytes).unwrap();
    let later = SystemTime::now() + Duration::from_secs(5);
    fs::File::options()
        .write(true)
        .open(&abs)
        .unwrap()
        .set_modified(later)
        .unwrap();
    let summary = f.lib.apply_changes(std::slice::from_ref(&abs)).unwrap();
    assert_eq!((summary.added, summary.updated, summary.removed), (0, 1, 0));
    let after = f.lib.catalog().photo(&rel).unwrap().unwrap();
    assert_ne!(after.size_bytes, before.size_bytes);
    // Reporting it again changes nothing: the file is now unchanged.
    let again = f.lib.apply_changes(&[abs]).unwrap();
    assert_eq!((again.probed, again.unchanged), (0, 1), "{again:?}");
}

#[test]
fn a_removed_file_leaves_the_catalog() {
    let mut f = fixture();
    let (rel, abs) = f.a_jpeg();
    fs::remove_file(&abs).unwrap();
    let summary = f.lib.apply_changes(&[abs]).unwrap();
    assert_eq!(summary.removed, 1);
    assert!(!f.has(rel.as_str()));
    assert_eq!(f.count(), 39);
}

#[test]
fn a_renamed_file_moves_in_the_catalog() {
    let mut f = fixture();
    let (rel, abs) = f.a_jpeg();
    let renamed = abs.with_file_name("renamed.jpg");
    fs::rename(&abs, &renamed).unwrap();
    let summary = f.lib.apply_changes(&[abs, renamed]).unwrap();
    assert_eq!((summary.added, summary.removed), (1, 1));
    assert!(!f.has(rel.as_str()));
    let new_rel = format!("{}/renamed.jpg", rel.parent().unwrap().as_str());
    assert!(f.has(&new_rel), "{new_rel}");
    assert_eq!(f.count(), 40);
}

#[test]
fn a_renamed_folder_moves_all_its_photos() {
    let mut f = fixture();
    let (rel, _) = f.a_jpeg();
    let folder = rel.parent().unwrap();
    let old = folder.to_absolute(&f.root);
    let in_folder = f
        .lib
        .catalog()
        .photos()
        .unwrap()
        .iter()
        .filter(|p| p.path.parent().as_ref() == Some(&folder))
        .count();
    let new = f.root.join("moved-folder");
    fs::rename(&old, &new).unwrap();
    let summary = f.lib.apply_changes(&[old, new]).unwrap();
    assert_eq!((summary.added, summary.removed), (in_folder, in_folder));
    assert_eq!(f.count(), 40);
    assert!(
        f.lib
            .catalog()
            .photos()
            .unwrap()
            .iter()
            .all(|p| !p.path.as_str().starts_with(&format!("{folder}/")))
    );
}

#[test]
fn a_removed_folder_removes_everything_below_it() {
    let mut f = fixture();
    let (rel, _) = f.a_jpeg();
    let folder = rel.parent().unwrap().to_absolute(&f.root);
    fs::remove_dir_all(&folder).unwrap();
    let summary = f.lib.apply_changes(&[folder]).unwrap();
    assert_eq!(summary.removed, 10, "{summary:?}");
    assert_eq!(f.count(), 30);
}

#[test]
fn a_folder_copied_in_is_found_with_everything_in_it() {
    let mut f = fixture();
    let (_, abs) = f.a_jpeg();
    let new = f.root.join("incoming/deeper");
    fs::create_dir_all(&new).unwrap();
    for name in ["a.jpg", "b.jpg"] {
        fs::copy(&abs, new.join(name)).unwrap();
    }
    fs::write(new.join("notes.txt"), b"not a photo").unwrap();
    let summary = f.lib.apply_changes(&[f.root.join("incoming")]).unwrap();
    assert_eq!(summary.added, 2, "{summary:?}");
    assert!(f.has("incoming/deeper/a.jpg") && f.has("incoming/deeper/b.jpg"));
}

#[test]
fn hidden_ignored_foreign_and_non_photo_paths_are_left_alone() {
    let mut f = fixture();
    let (_, abs) = f.a_jpeg();
    fs::write(
        f.root.join("leoht-library.json"),
        r#"{"version":1,"ignore":["skipme/"]}"#,
    )
    .unwrap();
    for dir in [".hidden", "skipme"] {
        fs::create_dir_all(f.root.join(dir)).unwrap();
        fs::copy(&abs, f.root.join(dir).join("x.jpg")).unwrap();
    }
    let outside = tempfile::tempdir().unwrap();
    let foreign = utf8(&outside).join("y.jpg");
    fs::copy(&abs, &foreign).unwrap();
    fs::write(f.root.join("readme.txt"), b"hello").unwrap();
    let summary = f
        .lib
        .apply_changes(&[
            f.root.join(".hidden/x.jpg"),
            f.root.join(".hidden"),
            f.root.join("skipme/x.jpg"),
            f.root.join("skipme"),
            foreign,
            f.root.join("readme.txt"),
            f.root.clone(),
        ])
        .unwrap();
    assert_eq!((summary.added, summary.updated, summary.removed), (0, 0, 0));
    assert_eq!(summary.probed, 0);
    assert_eq!(f.count(), 40);
}

#[test]
fn a_file_that_is_not_there_and_never_was_is_harmless() {
    let mut f = fixture();
    let summary = f.lib.apply_changes(&[f.root.join("ghost.jpg")]).unwrap();
    assert_eq!((summary.added, summary.removed), (0, 0));
    assert_eq!(f.count(), 40);
}

#[cfg(unix)]
#[test]
fn paths_below_a_symlinked_folder_are_not_indexed_and_a_folder_replaced_by_a_link_is_dropped() {
    let mut f = fixture();
    let (_, existing) = f.a_jpeg();
    let outside = tempfile::tempdir().unwrap();
    fs::copy(&existing, outside.path().join("elsewhere.jpg")).unwrap();
    let link = f.root.join("link");
    std::os::unix::fs::symlink(outside.path(), &link).unwrap();
    let summary = f
        .lib
        .apply_changes(&[link.clone(), link.join("elsewhere.jpg")])
        .unwrap();
    assert_eq!((summary.added, summary.updated, summary.removed), (0, 0, 0));
    assert_eq!(f.count(), 40);

    // A catalogued folder swapped for a link to somewhere else: its photos are gone from the library.
    let folder = f.root.join("year-2000/folder-00000");
    let before = f.lib.catalog().photo_count().unwrap();
    fs::rename(&folder, f.root.join("moved-away")).unwrap();
    std::os::unix::fs::symlink(outside.path(), &folder).unwrap();
    let summary = f.lib.apply_changes(&[folder]).unwrap();
    assert_eq!(summary.removed, 10, "{summary:?}");
    assert_eq!(f.count(), before - 10);
}
