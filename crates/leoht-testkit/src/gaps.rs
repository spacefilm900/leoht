//! The gap-filler library: generated cases the real photos (`tests/fixtures/real-photos`)
//! do not cover, for FR-LIB-04/06/07/10 and FR-FND-10.
//!
//! * all eight EXIF orientations, JPEG and PNG, including the four mirrored ones
//!   (2, 4, 5, 7) that no camera in the real set produced;
//! * PNG with transparency, a grayscale JPEG, a RAW with a big embedded preview;
//! * a zero-byte file and a JPEG cut off inside its picture data;
//! * deeply nested, non-ASCII and hidden paths, and non-photo litter;
//! * the capture-date cases: no EXIF (file date), two photos in the same second,
//!   byte-identical copies, and a zone offset.
//!
//! Everything is deterministic and carries nothing personal. Modification times are
//! fixed ([`CORPUS_MTIME_SECS`](crate::corpus::CORPUS_MTIME_SECS)).

use camino::Utf8Path;
use image::{ExtendedColorType, ImageEncoder, Rgb, RgbImage, codecs::jpeg::JpegEncoder};
use image::{Rgba, RgbaImage, codecs::png::PngEncoder};

use crate::TestkitError;
use crate::corpus::write;
use crate::fixtures::{ExifSpec, jpeg, png, quadrants, raf};

/// Size of the upright test picture (landscape, so a quarter turn changes the shape).
pub const UPRIGHT_SIZE: (u32, u32) = (96, 64);

/// The picture a viewer must show for every orientation: four solid quadrants,
/// top-left red, top-right green, bottom-left blue, bottom-right white.
#[must_use]
pub fn upright_picture() -> RgbImage {
    quadrants(UPRIGHT_SIZE.0, UPRIGHT_SIZE.1)
}

/// What a viewer must display for `stored` pixels carrying EXIF `orientation` (1 to 8;
/// anything else is "as stored"). Written from the EXIF specification's definitions,
/// independently of the `image` crate, so it can check the code that applies them:
/// 2 mirror left-right, 3 rotate 180, 4 mirror top-bottom, 5 transpose, 6 rotate 90
/// clockwise, 7 transverse (transpose, then rotate 180), 8 rotate 90 counter-clockwise.
#[must_use]
pub fn display_of(stored: &RgbImage, orientation: u16) -> RgbImage {
    let (w, h) = stored.dimensions();
    let (dw, dh) = if (5..=8).contains(&orientation) {
        (h, w)
    } else {
        (w, h)
    };
    RgbImage::from_fn(dw, dh, |x, y| {
        let (sx, sy) = match orientation {
            2 => (w - 1 - x, y),
            3 => (w - 1 - x, h - 1 - y),
            4 => (x, h - 1 - y),
            5 => (y, x),
            6 => (y, h - 1 - x),
            7 => (w - 1 - y, h - 1 - x),
            8 => (w - 1 - y, x),
            _ => (x, y),
        };
        *stored.get_pixel(sx, sy)
    })
}

/// The pixels a camera would store so that `orientation` turns them into `upright`
/// (the inverse of [`display_of`]).
#[must_use]
pub fn stored_for(upright: &RgbImage, orientation: u16) -> RgbImage {
    let (uw, uh) = upright.dimensions();
    let (sw, sh) = if (5..=8).contains(&orientation) {
        (uh, uw)
    } else {
        (uw, uh)
    };
    RgbImage::from_fn(sw, sh, |sx, sy| {
        let (x, y) = match orientation {
            2 => (sw - 1 - sx, sy),
            3 => (sw - 1 - sx, sh - 1 - sy),
            4 => (sx, sh - 1 - sy),
            5 => (sy, sx),
            6 => (sh - 1 - sy, sx),
            7 => (sh - 1 - sy, sw - 1 - sx),
            8 => (sy, sw - 1 - sx),
            _ => (sx, sy),
        };
        *upright.get_pixel(x, y)
    })
}

/// Relative path of the JPEG stored with `orientation`.
#[must_use]
pub fn orientation_jpeg(orientation: u16) -> String {
    format!("orientation/jpeg/orientation-{orientation}.jpg")
}

/// Relative path of the PNG stored with `orientation`.
#[must_use]
pub fn orientation_png(orientation: u16) -> String {
    format!("orientation/png/orientation-{orientation}.png")
}

/// Files in the corpus that are not photos or must be skipped (hidden): never listed.
pub const NOT_LISTED: &[&str] = &[
    ".hidden-folder/inside.jpg",
    "paths/.hidden-photo.jpg",
    "paths/.DS_Store",
    "paths/Thumbs.db",
    "paths/desktop.ini",
    "paths/notes.txt",
];

/// The same-second pair and the byte-identical pair, for tests to look up.
pub const SAME_SECOND: [&str; 2] = ["time/same-second-a.jpg", "time/same-second-b.jpg"];
/// Two files with identical bytes (so the same content hash).
pub const IDENTICAL: [&str; 2] = ["time/identical-a.jpg", "time/identical-b.jpg"];
/// The capture time both [`SAME_SECOND`] files carry.
pub const SAME_SECOND_DATE: &str = "2024:03:03 03:03:03";

fn dated(orientation: u16, date: &str) -> ExifSpec {
    ExifSpec {
        date_original: Some(date.into()),
        make: Some("Leoht Gap Camera".into()),
        model: Some("Gap 1".into()),
        orientation: Some(orientation),
        ..ExifSpec::default()
    }
}

/// `v` as a byte, saturating.
fn byte(v: u32) -> u8 {
    u8::try_from(v.min(255)).unwrap_or(255)
}

fn rgba_png() -> Result<Vec<u8>, TestkitError> {
    let img = RgbaImage::from_fn(64, 48, |x, y| {
        // Opaque left half, transparent right half, so a wrong alpha path is visible.
        Rgba([byte(x * 4), byte(y * 5), 200, if x < 32 { 255 } else { 0 }])
    });
    let mut out = Vec::new();
    PngEncoder::new(&mut out).write_image(img.as_raw(), 64, 48, ExtendedColorType::Rgba8)?;
    Ok(out)
}

fn gray_jpeg() -> Result<Vec<u8>, TestkitError> {
    let pixels: Vec<u8> = (0..64u32 * 48).map(|i| byte(i % 251)).collect();
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90).write_image(
        &pixels,
        64,
        48,
        ExtendedColorType::L8,
    )?;
    Ok(out)
}

/// A recognisable picture that is not the quadrants (so two photos differ in content).
fn tinted(shade: u8) -> RgbImage {
    RgbImage::from_fn(UPRIGHT_SIZE.0, UPRIGHT_SIZE.1, |x, y| {
        Rgb([shade, byte(x * 2), byte(y * 3)])
    })
}

/// Writes the gap-filler library under `root`; returns every relative path written,
/// sorted (photos, hidden files and litter alike; see [`NOT_LISTED`]).
///
/// # Errors
/// Filesystem or encoding failure.
pub fn write_gap_corpus(root: &Utf8Path) -> Result<Vec<String>, TestkitError> {
    let upright = upright_picture();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for o in 1..=8u16 {
        let stored = stored_for(&upright, o);
        let date = format!("2025:01:0{o} 12:00:00");
        let spec = dated(o, &date);
        files.push((orientation_jpeg(o), jpeg(&stored, Some(&spec), None)?));
        files.push((orientation_png(o), png(&stored, Some(&spec), None)?));
    }
    let raf_preview = jpeg(
        &quadrants(640, 480),
        Some(&dated(6, "2025:02:02 09:00:00")),
        None,
    )?;
    let cut = jpeg(&tinted(90), Some(&dated(1, "2025:03:01 10:00:00")), None)?;
    let plain = jpeg(&upright, None, None)?;
    let photo = |shade, date: &str| jpeg(&tinted(shade), Some(&dated(1, date)), None);
    let offset = ExifSpec {
        offset_original: Some("-08:00".into()),
        ..dated(1, "2024:12:24 18:30:00")
    };
    let identical = photo(40, "2024:06:06 06:06:06")?;
    let named: Vec<(&str, Vec<u8>)> = vec![
        ("formats/alpha.png", rgba_png()?),
        ("formats/grayscale.jpg", gray_jpeg()?),
        ("raw/preview-640x480.raf", raf(&raf_preview)),
        ("damaged/zero-byte.jpg", Vec::new()),
        ("damaged/zero-byte.png", Vec::new()),
        (
            "damaged/cut-inside-picture.jpg",
            cut[..cut.len() * 6 / 10].to_vec(),
        ),
        ("nested/a/b/c/d/e/f/deep-photo.jpg", plain.clone()),
        ("non-ascii/日本語/写真.jpg", plain.clone()),
        ("non-ascii/Ωmega/φωτο.png", png(&upright, None, None)?),
        (".hidden-folder/inside.jpg", plain.clone()),
        ("paths/.hidden-photo.jpg", plain.clone()),
        ("paths/visible-photo.jpg", plain.clone()),
        ("paths/.DS_Store", b"\0\0\0\x01Bud1".to_vec()),
        ("paths/Thumbs.db", b"thumbs".to_vec()),
        ("paths/desktop.ini", b"[.ShellClassInfo]".to_vec()),
        ("paths/notes.txt", b"not a photo".to_vec()),
        ("time/no-exif-file-date.jpg", plain),
        (SAME_SECOND[0], photo(70, SAME_SECOND_DATE)?),
        (SAME_SECOND[1], photo(130, SAME_SECOND_DATE)?),
        (IDENTICAL[0], identical.clone()),
        (IDENTICAL[1], identical),
        (
            "time/with-zone-offset.jpg",
            jpeg(&tinted(160), Some(&offset), None)?,
        ),
    ];
    files.extend(named.into_iter().map(|(p, b)| (p.to_owned(), b)));
    let mut written = Vec::with_capacity(files.len());
    for (rel, bytes) in &files {
        write(root, rel, bytes)?;
        written.push(rel.clone());
    }
    written.sort();
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_of_is_the_inverse_of_stored_for() {
        let up = upright_picture();
        for o in 1..=8 {
            assert_eq!(display_of(&stored_for(&up, o), o), up, "orientation {o}");
        }
    }

    /// Where the stored picture's top-left (red) corner lands, by the EXIF definitions.
    #[test]
    fn the_definitions_put_the_marker_where_the_exif_spec_says() {
        let mut stored = RgbImage::from_pixel(6, 4, Rgb([0, 0, 0]));
        stored.put_pixel(0, 0, Rgb([255, 0, 0])); // the marker: stored top-left
        let at = |o| {
            let d = display_of(&stored, o);
            let (w, h) = d.dimensions();
            let corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)];
            let names = ["top-left", "top-right", "bottom-left", "bottom-right"];
            let i = corners
                .iter()
                .position(|&(x, y)| d.get_pixel(x, y).0 == [255, 0, 0]);
            (d.dimensions(), names[i.unwrap()])
        };
        assert_eq!(at(1), ((6, 4), "top-left"));
        assert_eq!(at(2), ((6, 4), "top-right"));
        assert_eq!(at(3), ((6, 4), "bottom-right"));
        assert_eq!(at(4), ((6, 4), "bottom-left"));
        assert_eq!(at(5), ((4, 6), "top-left"));
        assert_eq!(at(6), ((4, 6), "top-right"));
        assert_eq!(at(7), ((4, 6), "bottom-right"));
        assert_eq!(at(8), ((4, 6), "bottom-left"));
    }

    #[test]
    fn writes_the_documented_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8Path::from_path(dir.path()).unwrap();
        let written = write_gap_corpus(root).unwrap();
        for rel in NOT_LISTED.iter().chain(&SAME_SECOND).chain(&IDENTICAL) {
            assert!(written.iter().any(|w| w == rel), "{rel}");
        }
        assert_eq!(
            written
                .iter()
                .filter(|w| w.starts_with("orientation/"))
                .count(),
            16
        );
    }
}
