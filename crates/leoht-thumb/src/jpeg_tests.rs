//! Reduced JPEG decoding, and what happens to JPEGs that are cut short (FR-LIB-10).

use std::io::Cursor;

use camino::Utf8PathBuf;
use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage, codecs::jpeg::JpegEncoder};

use super::*;
use crate::thumbnail_within;

/// A baseline JPEG of a coloured pattern, big enough to span many entropy-coded blocks.
fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let img = RgbImage::from_fn(width, height, |x, y| {
        let v = |n: u32| u8::try_from(n % 256).unwrap_or(0);
        Rgb([v(x * 7), v(y * 11), v(x * y)])
    });
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90)
        .write_image(img.as_raw(), width, height, ExtendedColorType::Rgb8)
        .unwrap();
    out
}

fn write(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> Utf8PathBuf {
    let path = Utf8PathBuf::from_path_buf(dir.path().join(name)).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

fn budget() -> MemoryBudget {
    MemoryBudget::new(1 << 30)
}

/// Positions worth cutting a JPEG at: nothing, inside the headers, around the start of
/// the picture data, through the middle of it, and the last few bytes.
fn cut_points(len: usize) -> Vec<usize> {
    let mut points = vec![0, 1, 2, 3, 20, 150, 400];
    points.extend([len / 10, len / 4, len / 2, len * 9 / 10, len - 100]);
    points.extend([len - 10, len - 3, len - 2, len - 1]);
    points
}

#[test]
fn a_big_photo_is_decoded_at_a_fraction_of_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "big.jpg", &jpeg(640, 480));
    let used = budget();
    let reduced = decode_reduced(&path, 64, &used).unwrap().unwrap();
    // 64 px thumbnails ask for at least 128 px: 1/4 scale gives 160x120 (1/8 would give 80x60).
    assert_eq!(reduced.image.dimensions(), (160, 120));
    assert_eq!(reduced.orientation, None);
    assert_eq!(
        used.in_use(),
        0,
        "the permit is returned when the decode ends"
    );
}

#[test]
fn a_photo_smaller_than_the_target_is_left_to_the_full_decoder() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "small.jpg", &jpeg(100, 80));
    assert!(decode_reduced(&path, 256, &budget()).unwrap().is_none());
    // 640 x 480 for a 256 px thumbnail: 1/2 would give 320 x 240, under the 512 px
    // headroom on both axes, so it is not reduced either.
    let path = write(&dir, "vga.jpg", &jpeg(640, 480));
    assert!(decode_reduced(&path, 256, &budget()).unwrap().is_none());
}

#[test]
fn a_grey_jpeg_becomes_grey_rgb() {
    let dir = tempfile::tempdir().unwrap();
    let pixels: Vec<u8> = (0..640u32 * 480)
        .map(|i| u8::try_from(i % 251).unwrap())
        .collect();
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 95)
        .write_image(&pixels, 640, 480, ExtendedColorType::L8)
        .unwrap();
    let path = write(&dir, "grey.jpg", &bytes);
    let reduced = decode_reduced(&path, 64, &budget()).unwrap().unwrap();
    assert!(reduced.image.pixels().all(|p| p[0] == p[1] && p[1] == p[2]));
}

#[test]
fn features_the_decoder_lacks_are_handed_back_for_a_full_decode() {
    // Turn the baseline frame header (SOF0, FF C0) into an arithmetic-coded one (SOF9, FF C9).
    let mut bytes = jpeg(64, 48);
    let sof = bytes.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    bytes[sof + 1] = 0xC9;
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "arith.jpg", &bytes);
    assert!(decode_reduced(&path, 32, &budget()).unwrap().is_none());
}

#[test]
fn a_header_that_asks_for_gigabytes_is_refused_not_attempted() {
    // Make a 60000 x 60000 progressive frame (SOF2): its coefficients alone would be ~14 GB.
    let mut bytes = jpeg(64, 48);
    let sof = bytes.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    bytes[sof + 1] = 0xC2;
    bytes[sof + 5..sof + 9].copy_from_slice(&[0xEA, 0x60, 0xEA, 0x60]);
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "huge.jpg", &bytes);
    let err = decode_reduced(&path, 256, &budget()).unwrap_err();
    assert!(matches!(err, ImageError::Limits(_)), "{err}");
}

#[test]
fn a_jpeg_cut_off_anywhere_is_an_error_with_a_clear_reason() {
    let full = jpeg(300, 200);
    let dir = tempfile::tempdir().unwrap();
    for cut in cut_points(full.len()) {
        let path = write(&dir, "cut.jpg", &full[..cut]);
        let err = decode_reduced(&path, 64, &budget()).expect_err(&format!("cut at {cut}"));
        // Cut inside the headers the decoder says the data ends early; the rest is "truncated".
        assert!(
            err.to_string().contains("truncated"),
            "cut at {cut} of {}: {err}",
            full.len()
        );
        let thumb = thumbnail_within(&path, 64, &budget());
        assert!(
            matches!(thumb, Err(crate::ThumbError::Decode { .. })),
            "thumbnail of a file cut at {cut} must fail"
        );
    }
    // Control: the whole file is fine.
    let path = write(&dir, "whole.jpg", &full);
    assert!(decode_reduced(&path, 64, &budget()).unwrap().is_some());
}

#[test]
fn the_completeness_check_agrees_at_every_cut_point() {
    let full = jpeg(300, 200);
    for cut in cut_points(full.len()) {
        assert!(
            !is_complete(Cursor::new(&full[..cut])).unwrap(),
            "cut at {cut} of {} looked complete",
            full.len()
        );
    }
    assert!(is_complete(Cursor::new(&full)).unwrap());
}

#[test]
fn bytes_after_the_end_marker_do_not_matter() {
    let mut with_trailer = jpeg(120, 90);
    // A motion-photo style trailer, including bytes that look like markers.
    with_trailer.extend((0..5000u32).flat_map(|i| [0xFF, u8::try_from(i % 256).unwrap()]));
    assert!(is_complete(Cursor::new(&with_trailer)).unwrap());
    let mut padded = jpeg(120, 90);
    padded.extend([0u8; 64]);
    assert!(is_complete(Cursor::new(&padded)).unwrap());
}

#[test]
fn things_that_are_not_a_whole_jpeg_are_not_complete() {
    assert!(!is_complete(Cursor::new(b"")).unwrap());
    assert!(!is_complete(Cursor::new(b"GIF89a")).unwrap());
    assert!(
        !is_complete(Cursor::new([0xFF, 0xD8])).unwrap(),
        "SOI alone"
    );
    assert!(
        !is_complete(Cursor::new([0xFF, 0xD8, 0xFF, 0xD9])).unwrap(),
        "an end marker with no picture before it"
    );
}

#[test]
fn escaped_bytes_and_restart_markers_inside_picture_data_are_not_the_end() {
    // SOI, a tiny SOS header (length 4, two payload bytes), data holding FF 00 and FF D3,
    // then EOI: complete. The same without the EOI is cut off.
    let head = [0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x04, 0x01, 0x02];
    let data = [0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD3, 0x56];
    let mut whole = head.to_vec();
    whole.extend(data);
    let mut cut = whole.clone();
    whole.extend([0xFF, 0xD9]);
    assert!(is_complete(Cursor::new(&whole)).unwrap());
    cut.push(0xFF);
    assert!(!is_complete(Cursor::new(&cut)).unwrap());
}

#[test]
fn a_cut_jpeg_sent_to_the_full_decoder_is_still_caught() {
    // Arithmetic-coded frames go to the lenient full decoder; the completeness check runs first.
    let full = jpeg(300, 200);
    let mut bytes = full[..full.len() / 2].to_vec();
    let sof = bytes.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    bytes[sof + 1] = 0xC9;
    let dir = tempfile::tempdir().unwrap();
    let path = write(&dir, "cut-arith.jpg", &bytes);
    let err = thumbnail_within(&path, 64, &budget()).unwrap_err();
    assert!(err.to_string().contains("truncated"), "{err}");
}

#[test]
fn the_estimate_counts_the_padding_of_very_narrow_pictures() {
    // jpeg-decoder allocated 393,216 bytes of coefficients for an 8192 x 1 progressive
    // 4:4:4 file (8192 x 8 samples x 3 components x 2 bytes) and 57,344 was once the estimate.
    assert!(estimate((8192, 1), (1024, 1), true) >= 393_216);
    // A baseline file costs only its reduced picture.
    assert!(estimate((8192, 1), (1024, 1), false) < estimate((8192, 1), (1024, 1), true));
    // Sampling factors above 1 widen the MCU (32 pixels at factor 4): a 1 x 8192 file
    // with 4:1:1 luma needs 32 x 8192 x 2 bytes for luma plus two chroma planes.
    assert!(estimate((1, 8192), (1, 1024), true) >= 32 * 8192 * 2 + 2 * 8 * 8192 * 2);
    // A vertical factor of 3 makes 24-pixel MCUs, which 32 does not divide: 8192 x 32 needs
    // 8192 x 48 samples per component, 3 components, 2 bytes.
    assert!(estimate((8192, 32), (1024, 4), true) >= 8192 * 48 * 3 * 2);
    // A large file is not over-charged by the padding: within 1% of width x height.
    let exact = 6720_u64 * 4480 * BYTES_PER_PROGRESSIVE_PIXEL;
    let charged = padded(6720) * padded(4480) * BYTES_PER_PROGRESSIVE_PIXEL;
    assert!(charged >= exact && charged - exact < exact / 100);
}
