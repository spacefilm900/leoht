//! FR-LIB-10: a JPEG that is cut short is reported as damaged, with a reason.
//!
//! Found with Keith's real photos on 2026-11-30: the lenient decoder used to fill in what a
//! cut-off file was missing, so a JPEG truncated inside its picture data (even at 5% of its
//! length) passed the scan, got a thumbnail with a grey lower part and was never marked
//! damaged. The thumbnail decoder is now strict about the end of the picture data. The unit
//! tests in `leoht-thumb` cover each decoder path; these run the whole library flow.

mod common;

use common::TempLibrary;
use leoht_core::DamageKind;
use leoht_library::{Library, ThumbOptions};
use leoht_testkit::gaps::{orientation_jpeg, write_gap_corpus};

/// Scans a library and makes its thumbnails.
fn processed(root: &camino::Utf8Path, cache: &TempLibrary) -> Library {
    let mut library = Library::open(root, Some(&cache.root)).unwrap();
    library.scan(|_| {}).unwrap();
    library
        .make_thumbnails(ThumbOptions::default(), |_| {})
        .unwrap();
    library
}

/// The gap-filler corpus's own cut file: 60% of a JPEG.
#[test]
fn a_jpeg_cut_inside_the_picture_data_is_reported_as_damaged() {
    let (lib, cache) = (TempLibrary::new(), TempLibrary::new());
    write_gap_corpus(&lib.root).unwrap();
    let library = processed(&lib.root, &cache);
    let rel = "damaged/cut-inside-picture.jpg";
    let photo = library
        .catalog()
        .photos()
        .unwrap()
        .into_iter()
        .find(|p| p.path.as_str() == rel)
        .unwrap();
    let damage = photo
        .damage
        .unwrap_or_else(|| panic!("{rel} was cut off and still counts as a good photo"));
    assert_eq!(damage.kind, DamageKind::DecodeFailed);
    assert!(damage.detail.contains("truncated"), "{}", damage.detail);
}

/// The same JPEG cut at many points, from the headers to the last byte: every cut file is
/// damaged with a reason, and the whole file stays good.
#[test]
fn jpegs_cut_at_any_point_are_damaged_and_the_whole_one_is_not() {
    let source = TempLibrary::new();
    write_gap_corpus(&source.root).unwrap();
    let whole = std::fs::read(source.root.join(orientation_jpeg(1))).unwrap();
    let (lib, cache) = (TempLibrary::new(), TempLibrary::new());
    let len = whole.len();
    let cuts = [
        2,
        100,
        600,
        len / 20,
        len / 4,
        len / 2,
        len * 9 / 10,
        len - 2,
        len - 1,
    ];
    for cut in cuts {
        let name = format!("cut-{cut:08}.jpg");
        std::fs::write(lib.root.join(name), &whole[..cut]).unwrap();
    }
    std::fs::write(lib.root.join("whole.jpg"), &whole).unwrap();
    let library = processed(&lib.root, &cache);
    let photos = library.catalog().photos().unwrap();
    assert_eq!(photos.len(), cuts.len() + 1);
    for p in photos {
        let name = p.path.as_str();
        if name == "whole.jpg" {
            assert!(p.damage.is_none(), "{name}: {:?}", p.damage);
        } else {
            let damage = p
                .damage
                .unwrap_or_else(|| panic!("{name} is cut off but not damaged"));
            assert!(!damage.detail.is_empty(), "{name}");
        }
    }
}
