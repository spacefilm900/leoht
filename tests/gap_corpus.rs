//! The generated gap-filler library through scan and thumbnails: the cases the real
//! sample photos do not cover (see `leoht_testkit::gaps`): every EXIF orientation including
//! the mirrored 2, 4, 5 and 7, PNG with transparency, a RAW preview, damaged files,
//! odd and hidden paths, and the capture-date edge cases.

mod common;

use common::{TempLibrary, tree_fingerprint};
use image::RgbImage;
use leoht_core::{DamageKind, DateSource, PhotoFormat};
use leoht_library::{Library, ThumbOptions};
use leoht_testkit::fixtures::quadrants;
use leoht_testkit::gaps::{
    IDENTICAL, NOT_LISTED, SAME_SECOND, display_of, orientation_jpeg, orientation_png, stored_for,
    upright_picture, write_gap_corpus,
};

struct Scanned {
    lib: TempLibrary,
    /// Kept so the cache folder lives as long as the library.
    _cache: TempLibrary,
    written: Vec<String>,
    library: Library,
}

fn scanned() -> Scanned {
    let lib = TempLibrary::new();
    let cache = TempLibrary::new();
    let written = write_gap_corpus(&lib.root).unwrap();
    let mut library = Library::open(&lib.root, Some(&cache.root)).unwrap();
    library.scan(|_| {}).unwrap();
    Scanned {
        lib,
        _cache: cache,
        written,
        library,
    }
}

fn photo(s: &Scanned, rel: &str) -> leoht_core::Photo {
    s.library
        .catalog()
        .photos()
        .unwrap()
        .into_iter()
        .find(|p| p.path.as_str() == rel)
        .unwrap_or_else(|| panic!("{rel} is not in the catalog"))
}

#[test]
fn exactly_the_visible_photo_files_are_listed() {
    let s = scanned();
    let listed: Vec<String> = s
        .library
        .catalog()
        .photos()
        .unwrap()
        .iter()
        .map(|p| p.path.to_string())
        .collect();
    let expected: Vec<String> = s
        .written
        .iter()
        .filter(|w| !NOT_LISTED.contains(&w.as_str()))
        .cloned()
        .collect();
    assert_eq!(listed, expected);
    // The awkward-path photos are all there.
    for rel in [
        "nested/a/b/c/d/e/f/deep-photo.jpg",
        "non-ascii/日本語/写真.jpg",
        "non-ascii/Ωmega/φωτο.png",
        "paths/visible-photo.jpg",
    ] {
        assert!(listed.iter().any(|l| l == rel), "{rel}");
    }
}

#[test]
fn every_orientation_is_recorded_for_jpeg_and_png() {
    let s = scanned();
    for o in 1..=8u8 {
        for (rel, format) in [
            (orientation_jpeg(u16::from(o)), PhotoFormat::Jpeg),
            (orientation_png(u16::from(o)), PhotoFormat::Png),
        ] {
            let p = photo(&s, &rel);
            assert_eq!(p.format, format, "{rel}");
            assert_eq!(p.meta.orientation.value(), o, "{rel}");
            assert!(p.damage.is_none(), "{rel}: {:?}", p.damage);
            // Stored pixel size is reported before orientation: turned for 5 to 8.
            let (w, h) = (p.meta.width.unwrap(), p.meta.height.unwrap());
            assert_eq!((w > h), o < 5, "{rel}: stored {w}x{h}");
        }
    }
}

/// Mean absolute difference per channel between two same-sized images.
#[allow(clippy::cast_precision_loss)] // pixel counts are far below 2^52
fn mean_diff(a: &RgbImage, b: &RgbImage) -> f64 {
    assert_eq!(a.dimensions(), b.dimensions());
    let total: u64 = a
        .as_raw()
        .iter()
        .zip(b.as_raw())
        .map(|(x, y)| u64::from(x.abs_diff(*y)))
        .sum();
    total as f64 / a.as_raw().len() as f64
}

/// The visible check of all eight orientations: every thumbnail, from a file stored
/// with any of the eight orientations, must equal the upright picture. Also writes a
/// contact sheet to `target/tmp/orientation-check.png` for a human to look at: row 1 the
/// pixels as stored, row 2 the JPEG thumbnails, row 3 the PNG thumbnails, row 4 the
/// upright picture they should all equal.
#[test]
fn thumbnails_of_all_eight_orientations_are_the_upright_picture() {
    let mut s = scanned();
    let summary = s
        .library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    assert!(
        summary.write_errors.is_empty(),
        "{:?}",
        summary.write_errors
    );
    let upright = upright_picture();
    let cell = 112;
    let mut sheet = RgbImage::from_pixel(8 * cell, 4 * cell, image::Rgb([40, 40, 40]));
    let paste = |sheet: &mut RgbImage, img: &RgbImage, col: u32, row: u32| {
        image::imageops::replace(
            sheet,
            img,
            i64::from(col * cell + 8),
            i64::from(row * cell + 8),
        );
    };
    for o in 1..=8u16 {
        let col = u32::from(o - 1);
        paste(&mut sheet, &stored_for(&upright, o), col, 0);
        paste(&mut sheet, &upright, col, 3);
        for (row, rel) in [(1, orientation_jpeg(o)), (2, orientation_png(o))] {
            let p = photo(&s, &rel);
            let thumb_path = s.library.thumbnail_path(p.hash.as_ref().unwrap(), 256);
            let thumb = image::open(&thumb_path).unwrap().to_rgb8();
            // The 96x64 test pictures are smaller than the 256 px box: never enlarged.
            assert_eq!(thumb.dimensions(), upright.dimensions(), "{rel}");
            let diff = mean_diff(&thumb, &upright);
            assert!(
                diff < 12.0,
                "{rel}: thumbnail is not upright (mean diff {diff:.1})"
            );
            paste(&mut sheet, &thumb, col, row);
        }
    }
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    sheet.save(dir.join("orientation-check.png")).unwrap();
}

#[test]
fn a_raw_preview_gives_an_upright_thumbnail_from_the_preview() {
    let mut s = scanned();
    let summary = s
        .library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    assert_eq!(summary.from_preview, 1, "{summary:?}");
    let p = photo(&s, "raw/preview-640x480.raf");
    assert_eq!(p.format, PhotoFormat::Raw);
    assert_eq!(p.meta.orientation.value(), 6);
    let thumb = image::open(s.library.thumbnail_path(p.hash.as_ref().unwrap(), 256))
        .unwrap()
        .to_rgb8();
    assert_eq!(
        thumb.dimensions(),
        (192, 256),
        "640x480 turned a quarter, fitted to 256"
    );
    // Compare the four quadrant centres with what the EXIF definitions say.
    let want = display_of(&quadrants(640, 480), 6);
    for (fx, fy) in [(1, 1), (3, 1), (1, 3), (3, 3)] {
        let at = |img: &RgbImage| {
            let (w, h) = img.dimensions();
            img.get_pixel(w * fx / 4, h * fy / 4).0
        };
        let (got, exp) = (at(&thumb), at(&want));
        for c in 0..3 {
            assert!(
                got[c].abs_diff(exp[c]) < 40,
                "quadrant ({fx},{fy}): {got:?} vs {exp:?}"
            );
        }
    }
}

#[test]
fn transparent_png_and_grayscale_jpeg_get_thumbnails() {
    let mut s = scanned();
    s.library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    for rel in ["formats/alpha.png", "formats/grayscale.jpg"] {
        let p = photo(&s, rel);
        assert!(p.damage.is_none(), "{rel}: {:?}", p.damage);
        let thumb = s.library.thumbnail_path(p.hash.as_ref().unwrap(), 256);
        assert!(thumb.is_file(), "{rel}: no thumbnail");
    }
}

#[test]
fn zero_byte_files_are_damaged_with_a_reason() {
    let s = scanned();
    for rel in ["damaged/zero-byte.jpg", "damaged/zero-byte.png"] {
        let d = photo(&s, rel).damage.unwrap();
        assert_eq!(d.kind, DamageKind::Empty, "{rel}");
        assert!(!d.detail.is_empty(), "{rel}");
    }
}

/// KNOWN GAP (found with the real photos, 2026-11-30): the JPEG decoder fills in what a
/// cut-off file is missing, so a JPEG truncated inside its picture data (even at 5% of its
/// length) passes the scan, makes a thumbnail whose lower part is plain grey, and is never
/// marked damaged. FR-LIB-10 wants it reported. Run with `--ignored` to see it fail; the fix
/// (for example "no end-of-image marker, or the decoder reported missing data, means
/// damaged") belongs to a Phase 1 follow-up, not to this fixtures change.
#[test]
#[ignore = "known gap, FR-LIB-10: a JPEG cut inside its picture data is not detected as damaged"]
fn a_jpeg_cut_inside_the_picture_data_is_reported_as_damaged() {
    let mut s = scanned();
    s.library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    let rel = "damaged/cut-inside-picture.jpg";
    assert!(
        photo(&s, rel).damage.is_some(),
        "{rel} was cut off and still counts as a good photo"
    );
}

#[test]
fn capture_date_edge_cases() {
    let mut sc = scanned();
    // No EXIF: the file date, marked as such (every corpus file has a fixed mtime).
    let when = photo(&sc, "time/no-exif-file-date.jpg")
        .meta
        .capture_time
        .unwrap();
    assert_eq!(when.source, DateSource::FileModified);
    assert_eq!(when.local, "2021-03-04T05:06:07Z");
    // A recorded zone offset is kept.
    let when = photo(&sc, "time/with-zone-offset.jpg")
        .meta
        .capture_time
        .unwrap();
    assert_eq!(when.local, "2024-12-24T18:30:00");
    assert_eq!(when.offset.as_deref(), Some("-08:00"));
    // Two different photos in the same second both keep their time, and listing is stable.
    for rel in SAME_SECOND {
        let when = photo(&sc, rel).meta.capture_time.unwrap();
        assert_eq!(when.local, "2024-03-03T03:03:03", "{rel}");
        assert_eq!(when.source, DateSource::ExifOriginal);
    }
    sc.library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    let [first, second] = SAME_SECOND.map(|r| photo(&sc, r).hash.unwrap());
    assert_ne!(
        first, second,
        "different pictures must have different hashes"
    );
    // Byte-identical copies share one content hash (and so one thumbnail).
    let [one, two] = IDENTICAL.map(|r| photo(&sc, r).hash.unwrap());
    assert_eq!(one, two);
    let first = sc.library.thumbnail_path(&one, 256);
    assert!(first.is_file());
}

#[test]
fn scanning_and_thumbnailing_the_gap_corpus_changes_nothing_on_disk() {
    // One handle only: Windows will not open a second one on the same catalog.
    let mut s = scanned();
    let before = tree_fingerprint(&s.lib.root);
    s.library.scan(|_| {}).unwrap();
    s.library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    s.library.rebuild(|_| {}).unwrap();
    assert_eq!(tree_fingerprint(&s.lib.root), before);
}
