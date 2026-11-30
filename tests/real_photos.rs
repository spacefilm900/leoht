//! Keith's real sample photos (`tests/fixtures/real-photos`, FR-FND-14, SQ-6) through the
//! scanner and thumbnails: camera JPEGs from a Canon EOS 5D Mark IV, a Sony RX100 V and
//! two iPhones, `.jpeg` as well as `.JPG`, sideways shots, Display P3, folders with spaces,
//! and iPhone HEIC copies.
//!
//! The pictures are downscaled copies with GPS, serial numbers and Apple identifiers
//! removed (`cargo xtask check-privacy` guards that). They are read **in place**: scanning
//! must not add or change a thing in the repository folder.

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use camino::Utf8PathBuf;
use common::{TempLibrary, tree_fingerprint};
use leoht_core::{ColorInfo, DateSource, Photo, PhotoFormat};
use leoht_library::{Library, ThumbOptions};

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/real-photos");

fn root() -> Utf8PathBuf {
    Utf8PathBuf::from(FOLDER)
}

fn scanned(cache: &TempLibrary) -> Library {
    let mut library = Library::open(&root(), Some(&cache.root)).unwrap();
    library.scan(|_| {}).unwrap();
    library
}

fn photos(library: &Library) -> Vec<Photo> {
    library.catalog().photos().unwrap()
}

#[test]
fn the_corpus_is_listed_with_its_metadata() {
    let cache = TempLibrary::new();
    let all = photos(&scanned(&cache));
    let mut table = String::new();
    for p in &all {
        let m = &p.meta;
        let time = m.capture_time.as_ref().unwrap();
        let color = match &m.color {
            ColorInfo::Untagged => "untagged".to_owned(),
            ColorInfo::Srgb => "srgb".to_owned(),
            ColorInfo::Icc { description } => {
                format!("icc:{}", description.as_deref().unwrap_or("?"))
            }
        };
        writeln!(
            table,
            "{} | {:?} | {}x{} o{} | {} {:?}{} | {} {} | {} | {}",
            p.path,
            p.format,
            m.width.unwrap_or(0),
            m.height.unwrap_or(0),
            m.orientation.value(),
            time.local,
            time.source,
            time.offset
                .as_deref()
                .map(|o| format!(" {o}"))
                .unwrap_or_default(),
            m.camera_make.as_deref().unwrap_or("-"),
            m.camera_model.as_deref().unwrap_or("-"),
            m.lens_model.as_deref().unwrap_or("-"),
            color,
        )
        .unwrap();
    }
    insta::assert_snapshot!("real_photos", table);
}

#[test]
fn counts_formats_cameras_and_dates() {
    let cache = TempLibrary::new();
    let all = photos(&scanned(&cache));
    assert_eq!(all.len(), 39);
    assert!(all.iter().all(|p| p.damage.is_none()));
    let count = |f: PhotoFormat| all.iter().filter(|p| p.format == f).count();
    assert_eq!(
        (count(PhotoFormat::Jpeg), count(PhotoFormat::Heic)),
        (33, 6)
    );
    // Both `.jpeg` and `.JPG` are recognised.
    assert_eq!(
        all.iter()
            .filter(|p| camino::Utf8Path::new(p.path.as_str()).extension() == Some("jpeg"))
            .count(),
        6
    );
    // Every photo has its EXIF capture time, camera and stored size (long edge 2048).
    let mut cameras: BTreeMap<String, usize> = BTreeMap::new();
    for p in &all {
        let t = p.meta.capture_time.as_ref().unwrap();
        assert_eq!(t.source, DateSource::ExifOriginal, "{}", p.path);
        let long = p.meta.width.unwrap().max(p.meta.height.unwrap());
        assert_eq!(long, 2048, "{}", p.path);
        // Stored landscape: orientation is reported, never applied to the stored size.
        assert!(p.meta.width > p.meta.height, "{}", p.path);
        *cameras
            .entry(p.meta.camera_model.clone().unwrap())
            .or_default() += 1;
    }
    assert_eq!(
        cameras,
        BTreeMap::from([
            ("Canon EOS 5D Mark IV".to_owned(), 21),
            ("DSC-RX100M5".to_owned(), 6),
            ("iPhone 12 Pro Max".to_owned(), 6),
            ("iPhone 16 Pro Max".to_owned(), 6),
        ])
    );
    // Mixed dates across folders: June 2024 to September 2026.
    let mut dates: Vec<&str> = all
        .iter()
        .map(|p| p.meta.capture_time.as_ref().unwrap().local.as_str())
        .collect();
    dates.sort_unstable();
    assert_eq!(
        (dates[0], dates[dates.len() - 1]),
        ("2024-06-10T06:36:12", "2026-09-05T19:05:22")
    );
    // Only orientations 1 and 6 occur: 5 JPEGs and 3 HEICs are sideways.
    let sideways: Vec<_> = all
        .iter()
        .filter(|p| p.meta.orientation.value() == 6)
        .collect();
    assert_eq!(sideways.len(), 8);
    assert!(
        all.iter()
            .all(|p| matches!(p.meta.orientation.value(), 1 | 6))
    );
}

#[test]
fn thumbnails_are_made_for_jpeg_not_heic_and_sideways_ones_stand_up() {
    let cache = TempLibrary::new();
    let mut library = scanned(&cache);
    let summary = library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    assert_eq!(summary.eligible, 33, "{summary:?}");
    assert_eq!(summary.generated, 33, "{summary:?}");
    assert_eq!(summary.unsupported, 6, "{summary:?}");
    assert_eq!(summary.newly_damaged, 0, "{summary:?}");
    assert_eq!(summary.write_errors, Vec::<String>::new());
    for p in photos(&library) {
        let hash = p.hash.as_ref();
        if p.format == PhotoFormat::Heic {
            // The trial and Phase 1 builds do not decode HEIC (SQ-1): listed, no thumbnail.
            assert!(hash.is_none() || !library.thumbnail_path(hash.unwrap(), 256).exists());
            continue;
        }
        let thumb = image::open(library.thumbnail_path(hash.unwrap(), 256)).unwrap();
        let sideways = p.meta.orientation.value() == 6;
        assert_eq!(
            thumb.height() > thumb.width(),
            sideways,
            "{}: a {} photo must give a {} thumbnail",
            p.path,
            if sideways { "sideways" } else { "upright" },
            if sideways { "portrait" } else { "landscape" }
        );
        assert_eq!(thumb.width().max(thumb.height()), 256, "{}", p.path);
    }
}

#[test]
fn reading_the_fixture_folder_in_place_changes_nothing_in_it() {
    let before = tree_fingerprint(&root());
    let cache = TempLibrary::new();
    let mut library = scanned(&cache);
    library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    assert!(library.verify(true).unwrap().in_sync());
    assert_eq!(tree_fingerprint(&root()), before);
}
