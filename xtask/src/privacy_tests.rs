//! Tests for the privacy check: each kind of personal metadata must be refused.

use super::*;
use exif::{Field, Rational, Tag, Value};
use leoht_testkit::fixtures::{ExifSpec, jpeg, png, quadrants};

fn field(tag: Tag, value: Value) -> Field {
    Field {
        tag,
        ifd_num: In::PRIMARY,
        value,
    }
}

fn ascii(text: &str) -> Value {
    Value::Ascii(vec![text.as_bytes().to_vec()])
}

fn is_clean(name: &str, bytes: &[u8]) -> bool {
    problems_in(name, bytes).is_empty()
}

fn jpeg_with(extra: Vec<Field>) -> Vec<u8> {
    let spec = ExifSpec {
        make: Some("Leoht Test Camera Co.".into()),
        date_original: Some("2023:08:19 17:45:12".into()),
        orientation: Some(6),
        extra,
        ..ExifSpec::default()
    };
    jpeg(&quadrants(16, 16), Some(&spec), None).unwrap()
}

#[test]
fn a_photo_with_only_allowed_metadata_passes() {
    assert_eq!(
        problems_in("ok.jpg", &jpeg_with(Vec::new())),
        Vec::<String>::new()
    );
    assert!(is_clean(
        "none.jpg",
        &jpeg(&quadrants(8, 8), None, None).unwrap()
    ));
}

#[test]
fn each_kind_of_personal_metadata_is_refused() {
    let rational = |n| Value::Rational(vec![Rational { num: n, denom: 1 }]);
    let cases = [
        (
            "gps latitude",
            field(
                Tag::GPSLatitude,
                Value::Rational(vec![Rational { num: 45, denom: 1 }]),
            ),
        ),
        ("gps altitude", field(Tag::GPSAltitude, rational(10))),
        ("body serial", field(Tag::BodySerialNumber, ascii("123456"))),
        ("lens serial", field(Tag::LensSerialNumber, ascii("654321"))),
        ("owner", field(Tag::CameraOwnerName, ascii("Someone"))),
        ("artist", field(Tag::Artist, ascii("Someone"))),
        ("copyright", field(Tag::Copyright, ascii("(c) Someone"))),
        (
            "host",
            field(Tag(Context::Tiff, 316), ascii("Someone's iPhone")),
        ),
        ("software", field(Tag::Software, ascii("16.3.1"))),
        (
            "unique id",
            field(Tag::ImageUniqueID, ascii("0123456789abcdef")),
        ),
        (
            "comment",
            field(
                Tag(Context::Exif, 37510),
                Value::Undefined(b"hi".to_vec(), 0),
            ),
        ),
        (
            "maker note",
            field(Tag::MakerNote, Value::Undefined(b"Apple iOS".to_vec(), 0)),
        ),
        (
            "description",
            field(Tag::ImageDescription, ascii("Our house")),
        ),
    ];
    for (what, extra) in cases {
        let problems = problems_in("x.jpg", &jpeg_with(vec![extra]));
        assert!(!problems.is_empty(), "{what} slipped through");
    }
}

#[test]
fn xmp_iptc_and_the_apple_header_are_refused_by_content() {
    for (bytes, what) in [
        (&b"...<x:xmpmeta xmlns:x=...>"[..], "XMP"),
        (b"...http://ns.adobe.com/xap/1.0/...", "Adobe namespace"),
        (b"..Photoshop 3.0\0..", "IPTC"),
        (b"..Apple iOS\0\0\x01MM..", "Apple maker note"),
    ] {
        assert!(!problems_in("x.jpg", bytes).is_empty(), "{what}");
    }
}

#[test]
fn exif_in_a_png_is_checked_and_text_chunks_are_refused() {
    let spec = ExifSpec {
        model: Some("Cam".into()),
        extra: vec![field(Tag::BodySerialNumber, ascii("1"))],
        ..ExifSpec::default()
    };
    let dirty = png(&quadrants(8, 8), Some(&spec), None).unwrap();
    assert!(!is_clean("x.png", &dirty));
    let clean = png(&quadrants(8, 8), None, None).unwrap();
    assert!(is_clean("x.png", &clean));
    // Splice a tEXt chunk in after the signature.
    let mut with_text = clean[..8].to_vec();
    with_text.extend_from_slice(&[0, 0, 0, 5]);
    with_text.extend_from_slice(b"tEXtSoftware");
    with_text.extend_from_slice(&[0; 4]);
    with_text.extend_from_slice(&clean[8..]);
    assert!(!is_clean("x.png", &with_text));
}

#[test]
fn provenance_rows_cover_a_file_by_path_or_by_folder_glob() {
    let rows = "| `a/b.png` | x |\n| `tests/fixtures/real-photos/**` | y |";
    assert!(has_provenance(rows, "a/b.png"));
    assert!(has_provenance(
        rows,
        "tests/fixtures/real-photos/Italy/IMG.JPG"
    ));
    assert!(!has_provenance(rows, "tests/fixtures/other/IMG.JPG"));
    assert!(!has_provenance(rows, "c/d.png"));
}

#[test]
fn the_committed_photos_pass_their_own_check() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    check(root).unwrap();
}

#[test]
fn the_allow_list_matches_the_stripper() {
    // prepare.py keeps these tag numbers; the two lists must stay identical.
    let script = include_str!("../../tests/fixtures/real-photos/prepare.py");
    for (context, number) in ALLOWED {
        if *number == 34665 {
            continue; // the Exif IFD pointer is structure, written by the EXIF writer
        }
        assert!(
            script.contains(&number.to_string()),
            "prepare.py does not mention {context:?} tag {number}"
        );
    }
}
