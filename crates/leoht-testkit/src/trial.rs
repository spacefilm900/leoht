//! The sample photos bundled with the Gt-LIB trial.
//!
//! Generated from code (nothing to license, nothing personal; see
//! `tests/fixtures/PROVENANCE.md`) and deterministic: the same call writes the
//! same photo bytes. Only JPEG and PNG, never HEIC (SQ-1, FR-LIB-04). The
//! pictures are smooth little "scenes" (sky, hills, a sun) with an asymmetric
//! marker in the top-left corner, so a wrong rotation or mirror is visible in a
//! thumbnail, unlike the noise images of the volume tests.

// Drawing a picture is float arithmetic on small pixel coordinates (well under 2^23)
// and colours clamped to 0..=255; the casts cannot lose anything that matters here.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::fs;

use camino::{Utf8Path, Utf8PathBuf};
use image::{Rgb, RgbImage, imageops};

use crate::TestkitError;
use crate::fixtures::{ExifSpec, jpeg, png};

/// Photos the trial library lists (damaged ones included).
pub const TRIAL_PHOTO_COUNT: usize = 18;
/// How many of them are damaged on purpose.
pub const TRIAL_DAMAGED_COUNT: usize = 2;

/// One sample file to write.
struct Sample {
    path: &'static str,
    seed: u32,
    kind: Kind,
}

enum Kind {
    /// JPEG with EXIF: capture time, camera, and the orientation to record.
    Jpeg {
        date: &'static str,
        model: &'static str,
        orientation: u16,
    },
    /// PNG without metadata (a screenshot).
    Png,
    /// JPEG without EXIF: its date falls back to the file date.
    PlainJpeg,
}

const SAMPLES: [Sample; 16] = [
    jpeg_sample(
        "2024-summer-trip/IMG_0101.jpg",
        1,
        "2024:06:14 09:12:03",
        "Leoht Cam One",
        1,
    ),
    jpeg_sample(
        "2024-summer-trip/IMG_0102.jpg",
        2,
        "2024:06:14 09:40:51",
        "Leoht Cam One",
        6,
    ),
    jpeg_sample(
        "2024-summer-trip/IMG_0103.jpg",
        3,
        "2024:06:14 12:03:17",
        "Leoht Cam One",
        8,
    ),
    jpeg_sample(
        "2024-summer-trip/IMG_0104.jpg",
        4,
        "2024:06:15 08:55:00",
        "Leoht Cam One",
        3,
    ),
    jpeg_sample(
        "2024-summer-trip/IMG_0105.jpg",
        5,
        "2024:06:15 17:21:44",
        "Leoht Cam One",
        1,
    ),
    jpeg_sample(
        "2024-summer-trip/IMG_0106.jpg",
        6,
        "2024:06:16 06:30:12",
        "Leoht Cam One",
        6,
    ),
    jpeg_sample(
        "family/birthday-1.jpg",
        7,
        "2023:11:02 15:00:09",
        "Leoht Phone 12",
        1,
    ),
    jpeg_sample(
        "family/birthday-2.jpg",
        8,
        "2023:11:02 15:03:30",
        "Leoht Phone 12",
        6,
    ),
    jpeg_sample(
        "family/birthday-3.jpg",
        9,
        "2023:11:02 15:07:48",
        "Leoht Phone 12",
        8,
    ),
    jpeg_sample(
        "family/garden.jpg",
        10,
        "2022:05:01 11:11:11",
        "Leoht Phone 9",
        1,
    ),
    png_sample("screenshots/settings.png", 11),
    png_sample("screenshots/map.png", 12),
    png_sample("screenshots/receipt.png", 13),
    png_sample("screenshots/chat.png", 14),
    plain_sample("scans/letter-1.jpg", 15),
    plain_sample("scans/letter-2.jpg", 16),
];

const fn jpeg_sample(
    path: &'static str,
    seed: u32,
    date: &'static str,
    model: &'static str,
    orientation: u16,
) -> Sample {
    Sample {
        path,
        seed,
        kind: Kind::Jpeg {
            date,
            model,
            orientation,
        },
    }
}

const fn png_sample(path: &'static str, seed: u32) -> Sample {
    Sample {
        path,
        seed,
        kind: Kind::Png,
    }
}

const fn plain_sample(path: &'static str, seed: u32) -> Sample {
    Sample {
        path,
        seed,
        kind: Kind::PlainJpeg,
    }
}

/// Writes the trial sample library into `root` (which must not hold these
/// files yet) and returns the library-relative paths of the listed photos.
/// Besides the photos there is a note, a hidden folder with a JPEG that scans
/// must not list, and two damaged files (an empty JPEG and a truncated one).
///
/// # Errors
/// Filesystem or encoding failure.
pub fn write_trial_samples(root: &Utf8Path) -> Result<Vec<String>, TestkitError> {
    let mut written = Vec::new();
    for sample in &SAMPLES {
        let bytes = match &sample.kind {
            Kind::Jpeg {
                date,
                model,
                orientation,
            } => {
                let exif = ExifSpec {
                    date_original: Some((*date).into()),
                    offset_original: Some("+01:00".into()),
                    make: Some("Leoht".into()),
                    model: Some((*model).into()),
                    lens: Some("24-70mm f/2.8".into()),
                    exposure_time: Some((1, 250)),
                    f_number: Some((56, 10)),
                    iso: Some(100),
                    focal_length: Some((35, 1)),
                    orientation: Some(*orientation),
                    color_space: Some(1),
                    ..ExifSpec::default()
                };
                jpeg(&stored_for(*orientation, sample.seed), Some(&exif), None)?
            }
            Kind::Png => png(&scene(sample.seed, 640, 400), None, None)?,
            Kind::PlainJpeg => jpeg(&scene(sample.seed, 800, 600), None, None)?,
        };
        write(root, sample.path, &bytes)?;
        written.push(sample.path.to_owned());
    }
    // Damaged on purpose: an empty file and a JPEG cut off after its header.
    write(root, "to-check/empty.jpg", &[])?;
    let whole = jpeg(&scene(99, 800, 600), None, None)?;
    write(root, "to-check/cut-off.jpg", &whole[..whole.len().min(300)])?;
    written.push("to-check/empty.jpg".to_owned());
    written.push("to-check/cut-off.jpg".to_owned());
    // Not listed by a scan: not a photo, and a hidden folder.
    write(
        root,
        "README-samples.txt",
        b"Sample photos for the Leoht trial. They are generated pictures, not real photos.\n",
    )?;
    write(
        root,
        ".hidden-folder/not-listed.jpg",
        &jpeg(&scene(98, 320, 240), None, None)?,
    )?;
    written.sort();
    Ok(written)
}

fn write(root: &Utf8Path, rel: &str, bytes: &[u8]) -> Result<(), TestkitError> {
    let path: Utf8PathBuf = root.join(rel);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|source| TestkitError::Io {
            path: dir.to_owned(),
            source,
        })?;
    }
    // Never overwrite: this may be pointed at a folder holding someone's photos.
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, bytes));
    file.map_err(|source| TestkitError::Io { path, source })
}

/// The pixels to store so that a viewer applying EXIF `orientation` shows the
/// upright scene (only the orientations the samples use).
fn stored_for(orientation: u16, seed: u32) -> RgbImage {
    let upright = scene(seed, 800, 600);
    match orientation {
        3 => imageops::rotate180(&upright),
        6 => imageops::rotate270(&upright), // shown rotated 90 degrees clockwise
        8 => imageops::rotate90(&upright),  // shown rotated 90 degrees counter-clockwise
        _ => upright,
    }
}

/// A `w` x `h` scene: sky gradient, two hills, a sun, and a red-and-blue
/// "L" marker top-left (it is asymmetric: any flip or turn changes it).
fn scene(seed: u32, w: u32, h: u32) -> RgbImage {
    let hue = (seed * 37 % 90) as f32;
    let (sun_x, sun_y) = (
        w as f32 * (0.2 + 0.6 * ((seed * 13 % 10) as f32 / 10.0)),
        h as f32 * 0.28,
    );
    let mut img = RgbImage::from_fn(w, h, |x, y| {
        let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
        let ridge1 = 0.62 + 0.08 * (fx * 6.0 + seed as f32).sin();
        let ridge2 = 0.78 + 0.05 * (fx * 9.0 + seed as f32 * 2.0).sin();
        if fy > ridge2 {
            Rgb([30, (90.0 + hue) as u8, 50])
        } else if fy > ridge1 {
            Rgb([60, (120.0 + hue) as u8, 80])
        } else {
            let t = fy / ridge1;
            Rgb([
                (90.0 + 120.0 * t) as u8,
                (140.0 + 80.0 * t) as u8,
                (230.0 - 40.0 * t) as u8,
            ])
        }
    });
    let radius = h as f32 * 0.09;
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f32 - sun_x, y as f32 - sun_y);
            if dx * dx + dy * dy < radius * radius {
                img.put_pixel(x, y, Rgb([255, 226, 120]));
            }
        }
    }
    // The marker: a tall red bar with a blue foot, in the top-left corner.
    let unit = (h / 20).max(2);
    for y in unit..unit * 9 {
        for x in unit..unit * 3 {
            img.put_pixel(x, y, Rgb([210, 30, 30]));
        }
    }
    for y in unit * 7..unit * 9 {
        for x in unit * 3..unit * 6 {
            img.put_pixel(x, y, Rgb([20, 40, 200]));
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_are_deterministic_and_jpeg_or_png_only() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let ra = Utf8Path::from_path(a.path()).unwrap();
        let rb = Utf8Path::from_path(b.path()).unwrap();
        let listed = write_trial_samples(ra).unwrap();
        write_trial_samples(rb).unwrap();
        assert_eq!(listed.len(), TRIAL_PHOTO_COUNT);
        for rel in &listed {
            assert_eq!(
                fs::read(ra.join(rel)).unwrap(),
                fs::read(rb.join(rel)).unwrap(),
                "{rel}"
            );
            let ext = Utf8Path::new(rel).extension().unwrap();
            assert!(ext == "jpg" || ext == "png", "{rel}");
        }
    }

    #[test]
    fn it_refuses_to_overwrite_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8Path::from_path(dir.path()).unwrap();
        write_trial_samples(root).unwrap();
        assert!(write_trial_samples(root).is_err());
    }
}
