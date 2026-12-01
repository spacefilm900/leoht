//! Thumbnail memory regression test (FR-FND-07: browsing stays under 500 MB).
//!
//! Decoding a camera photo in full costs about 4 bytes per pixel *per worker*, which
//! put the first thumbnail run over Keith's full-size photos at 836 to 955 MB. Two
//! things now keep it low, and each is checked here against the process's own peak
//! resident memory (Linux `VmHWM`; the macOS numbers come from the `Full-size`
//! workflow, because reading RSS from Rust without `unsafe` is Linux-only):
//!
//! 1. a JPEG is decoded reduced by the DCT (1/8 size for a thumbnail), so a 12 MP
//!    photo costs about 1 MB, not 48 MB;
//! 2. everything else (PNG, CMYK) is decoded in full but only as many at once as fit
//!    the [`MemoryBudget`], so six workers cannot all hold a big picture together.
//!
//! One `#[test]` on purpose: the peak is per process, so parallel tests would pollute it.

mod common;

use camino::{Utf8Path, Utf8PathBuf};
use common::TempLibrary;
use image::{ImageEncoder, Rgb, RgbImage, codecs::jpeg::JpegEncoder, codecs::png::PngEncoder};
use leoht_library::{Library, ThumbOptions};
use leoht_thumb::{MemoryBudget, thumbnail_within};

/// 4000x3000 = 12 MP: a full decode needs 36 MB for the pixels alone.
const WIDTH: u32 = 4000;
const HEIGHT: u32 = 3000;
const MB: u64 = 1024 * 1024;

fn byte(v: u32) -> u8 {
    u8::try_from(v).unwrap_or(u8::MAX)
}

/// A picture that compresses like a photo (smooth with noise), different for each `seed`.
fn picture(seed: u32) -> RgbImage {
    let mut state = 0x9E37_79B9_u32 ^ seed.wrapping_mul(0x85EB_CA6B);
    RgbImage::from_fn(WIDTH, HEIGHT, |x, y| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = byte(state >> 28); // 0..=15
        Rgb([
            byte((x / 16) % 200) + noise,
            byte((y / 12) % 200) + noise,
            byte((x + y) / 40 % 200) + noise,
        ])
    })
}

fn write_all(dir: &Utf8Path, ext: &str, count: u32) -> Vec<Utf8PathBuf> {
    let base = picture(7);
    (0..count)
        .map(|i| {
            let mut img = base.clone();
            img.put_pixel(0, 0, Rgb([byte(i), 1, 2])); // distinct bytes, so distinct hashes
            let mut bytes = Vec::new();
            if ext == "jpg" {
                JpegEncoder::new_with_quality(&mut bytes, 85)
                    .write_image(img.as_raw(), WIDTH, HEIGHT, image::ExtendedColorType::Rgb8)
                    .unwrap();
            } else {
                PngEncoder::new(&mut bytes)
                    .write_image(img.as_raw(), WIDTH, HEIGHT, image::ExtendedColorType::Rgb8)
                    .unwrap();
            }
            let path = dir.join(format!("p{i}.{ext}"));
            std::fs::write(&path, bytes).unwrap();
            path
        })
        .collect()
}

#[cfg(target_os = "linux")]
mod peak {
    /// Starts a new measurement: the peak becomes the current resident size.
    pub fn reset() -> u64 {
        std::fs::write("/proc/self/clear_refs", "5").expect("reset the peak (Linux 4.0+)");
        resident_peak()
    }

    /// Peak resident memory since the last [`reset`], in bytes.
    pub fn resident_peak() -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let kb: u64 = status
            .lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
            .expect("VmHWM in /proc/self/status");
        kb * 1024
    }
}

#[cfg(target_os = "linux")]
#[test]
fn thumbnails_of_big_photos_stay_within_the_memory_budget() {
    let library = TempLibrary::new();
    let cache = TempLibrary::new();
    write_all(&library.root, "jpg", 6);
    let mut lib = Library::open(&library.root, Some(&cache.root)).unwrap();
    lib.scan(|_| {}).unwrap();

    // 1. Six 12 MP JPEGs, six workers. Full decodes would add about 6 x 48 = 290 MB.
    let before = peak::reset();
    let options = ThumbOptions {
        workers: Some(6),
        ..ThumbOptions::default()
    };
    let summary = lib.make_thumbnails(options, |_| {}).unwrap();
    let grew = peak::resident_peak().saturating_sub(before);
    assert_eq!(summary.generated, 6, "{summary:?}");
    assert!(
        grew < 110 * MB,
        "JPEG thumbnails grew resident memory by {} MB; reduced decoding should stay well under half of that",
        grew / MB
    );

    // 2. Six 12 MP PNGs in six threads share a 100 MB budget; each needs about 48 MB
    // (36 MB of pixels), so two at a time. Unlimited would add about 6 x 40 = 240 MB.
    let pngs = TempLibrary::new();
    let files = write_all(&pngs.root, "png", 6);
    let budget = MemoryBudget::new(100 * MB);
    let before = peak::reset();
    std::thread::scope(|scope| {
        for file in &files {
            let budget = &budget;
            scope.spawn(move || {
                let thumb = thumbnail_within(file, 256, budget).unwrap();
                assert_eq!(thumb.width(), 256);
            });
        }
    });
    let grew = peak::resident_peak().saturating_sub(before);
    assert_eq!(budget.in_use(), 0, "every permit must be returned");
    assert!(
        grew < 130 * MB,
        "PNG decodes grew resident memory by {} MB; the 100 MB budget should hold it near 80",
        grew / MB
    );
}

/// Where RSS cannot be read, the budget's own accounting is still checked in the unit tests.
#[cfg(not(target_os = "linux"))]
#[test]
fn memory_is_measured_on_linux_only() {
    let _ = (write_all, picture);
}
