//! Decoding and resizing.

use std::fs::{self, File};
use std::io::BufReader;

use camino::Utf8Path;
use image::metadata::Orientation;
use image::{
    ColorType, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage, imageops::FilterType,
};

use crate::{MemoryBudget, ThumbError};

/// Sources more than this many times the target edge are pre-shrunk.
const PRE_SHRINK_FACTOR: u32 = 4;

/// Shrinks `img` so its longest edge is at most `max_edge`, preserving aspect
/// ratio. Images already small enough are returned as RGB without upscaling.
#[must_use]
pub fn resize_to_fit(img: &DynamicImage, max_edge: u32) -> RgbImage {
    if img.width().max(img.height()) <= max_edge {
        return img.to_rgb8();
    }
    // Lanczos3 is the sharpest of the standard filters, but its cost grows
    // with the *source* size. For big photos, first shrink cheaply (a box
    // filter, `thumbnail`) to twice the target, then finish with Lanczos3:
    // the result is visually the same and many times faster on a 24 MP photo.
    let long = img.width().max(img.height());
    if long > max_edge.saturating_mul(PRE_SHRINK_FACTOR) {
        let mid = max_edge.saturating_mul(2);
        let pre = DynamicImage::ImageRgb8(img.thumbnail(mid, mid).to_rgb8());
        return pre
            .resize(max_edge, max_edge, FilterType::Lanczos3)
            .to_rgb8();
    }
    img.resize(max_edge, max_edge, FilterType::Lanczos3)
        .to_rgb8()
}

/// Working bytes per pixel a full `image`-crate decode needs beyond the decoded
/// picture itself: the decoder's own planes and buffers. Measured: an RGB PNG of
/// 30 MP peaks at about 3 bytes per pixel (just the picture), a 4:2:0 JPEG at about 4.
const FULL_DECODE_SLACK_PER_PIXEL: u64 = 1;

/// Extra bytes per pixel when the decoded picture is not already 8-bit RGB: the
/// conversion to RGB makes a second copy.
const CONVERSION_COPY_PER_PIXEL: u64 = 3;

/// How many bytes a full decode of the image behind `decoder` is expected to need.
pub(crate) fn full_decode_estimate(decoder: &impl ImageDecoder) -> u64 {
    let (width, height) = decoder.dimensions();
    let color = decoder.color_type();
    let mut per_pixel = u64::from(color.bytes_per_pixel()) + FULL_DECODE_SLACK_PER_PIXEL;
    if color != ColorType::Rgb8 {
        per_pixel += CONVERSION_COPY_PER_PIXEL;
    }
    u64::from(width) * u64::from(height) * per_pixel
}

/// Decodes `path` as small as is useful for a thumbnail of `max_edge`, makes the
/// thumbnail and applies the file's EXIF orientation to it, so a phone photo
/// stored sideways (orientation 6, say) comes out upright. The `image` crate
/// does not rotate by itself: the orientation is read from the decoder here.
///
/// Memory: a JPEG is decoded reduced by the DCT (see [`crate::jpeg`]), so even a
/// 24 MP photo costs a few MB. Everything else is decoded in full, after
/// reserving its expected size from `budget`. The rotation is done last, on the
/// thumbnail, not on the decoded picture, so it costs nothing either.
fn decode_thumbnail(
    path: &Utf8Path,
    max_edge: u32,
    budget: &MemoryBudget,
) -> Result<RgbImage, image::ImageError> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    reader.limits(crate::decode_limits());
    let is_jpeg = reader.format() == Some(ImageFormat::Jpeg);
    if is_jpeg && let Some(reduced) = crate::jpeg::decode_reduced(path, max_edge, budget)? {
        let thumb = resize_to_fit(&DynamicImage::ImageRgb8(reduced.image), max_edge);
        return Ok(upright(thumb, reduced.orientation));
    }
    // The full decoder below is lenient: it fills a cut-off picture with grey and
    // reports success. Reject a truncated JPEG first (FR-LIB-10).
    if is_jpeg && !crate::jpeg::is_complete(BufReader::new(File::open(path)?))? {
        return Err(crate::jpeg::truncated());
    }
    let mut decoder = reader.into_decoder()?;
    // A missing or unreadable orientation tag means "as stored", not a failure.
    let orientation = decoder.orientation().ok();
    let _permit = budget.acquire(full_decode_estimate(&decoder));
    let img = DynamicImage::from_decoder(decoder)?;
    let thumb = resize_to_fit(&img, max_edge);
    Ok(upright(thumb, orientation))
}

/// Applies an EXIF orientation to a finished thumbnail, if there is one.
fn upright(thumb: RgbImage, orientation: Option<Orientation>) -> RgbImage {
    let Some(orientation) = orientation else {
        return thumb;
    };
    let mut img = DynamicImage::ImageRgb8(thumb);
    img.apply_orientation(orientation);
    img.into_rgb8()
}

/// Decodes the image at `path` and returns an upright thumbnail no larger than `max_edge`.
/// Decodes share the process-wide [`MemoryBudget::shared`].
///
/// # Errors
/// Returns [`ThumbError::Decode`] if the file cannot be opened or decoded.
pub fn thumbnail(path: &Utf8Path, max_edge: u32) -> Result<RgbImage, ThumbError> {
    thumbnail_within(path, max_edge, MemoryBudget::shared())
}

/// Like [`thumbnail`], reserving decode memory from `budget` instead of the shared one.
///
/// # Errors
/// Returns [`ThumbError::Decode`] if the file cannot be opened or decoded.
pub fn thumbnail_within(
    path: &Utf8Path,
    max_edge: u32,
    budget: &MemoryBudget,
) -> Result<RgbImage, ThumbError> {
    decode_thumbnail(path, max_edge, budget).map_err(|source| ThumbError::Decode {
        path: path.to_owned(),
        source,
    })
}

/// True when `a` and `b` are the same file: same canonical path, or (Unix) the
/// same device and inode, which also catches hard links. A destination that
/// does not exist yet cannot alias anything.
fn same_file(a: &Utf8Path, b: &Utf8Path) -> bool {
    let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ma.dev() == mb.dev() && ma.ino() == mb.ino()
    }
    #[cfg(not(unix))]
    {
        let _ = (ma, mb);
        matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
    }
}

/// Renders a thumbnail of `source` and writes it as JPEG to `dest`
/// (typically from [`crate::cache_path`]), creating parent folders as needed.
///
/// # Errors
/// [`ThumbError::DestIsSource`] if `dest` is the source photo (checked before anything
/// is written), plus decode, directory-creation or encode/write failure.
pub fn render_to_cache(
    source: &Utf8Path,
    dest: &Utf8Path,
    max_edge: u32,
) -> Result<(), ThumbError> {
    // Originals are never overwritten, whatever the caller passes as `dest`.
    if same_file(source, dest) {
        return Err(ThumbError::DestIsSource {
            path: dest.to_owned(),
        });
    }
    let thumb = thumbnail(source, max_edge)?;
    crate::write_atomically(&thumb, dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use camino::Utf8PathBuf;

    fn gradient(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([
                u8::try_from(x % 256).unwrap_or(0),
                u8::try_from(y % 256).unwrap_or(0),
                128,
            ])
        }))
    }

    #[test]
    fn landscape_is_limited_by_width_and_keeps_aspect() {
        let t = resize_to_fit(&gradient(400, 200), 100);
        assert_eq!((t.width(), t.height()), (100, 50));
    }

    #[test]
    fn portrait_is_limited_by_height() {
        let t = resize_to_fit(&gradient(200, 400), 100);
        assert_eq!((t.width(), t.height()), (50, 100));
    }

    #[test]
    fn small_images_are_not_upscaled() {
        let t = resize_to_fit(&gradient(40, 30), 100);
        assert_eq!((t.width(), t.height()), (40, 30));
    }

    #[test]
    fn render_to_cache_writes_a_decodable_jpeg() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
        let src = root.join("src.png");
        gradient(300, 200).save(&src).unwrap();
        let dest = root.join("cache/deep/t.jpg");
        render_to_cache(&src, &dest, 64).unwrap();
        let back = image::open(&dest).unwrap();
        assert_eq!((back.width(), back.height()), (64, 43));
    }

    #[test]
    fn undecodable_file_is_a_decode_error() {
        let dir = tempfile::tempdir().unwrap();
        let p = Utf8PathBuf::from_path_buf(dir.path().join("bad.jpg")).unwrap();
        std::fs::write(&p, b"nope").unwrap();
        assert!(matches!(thumbnail(&p, 64), Err(ThumbError::Decode { .. })));
    }

    /// Encodes a 40x20 two-colour JPEG (left half red, right half blue) carrying an
    /// EXIF orientation tag, built by hand so the fixture is deterministic.
    fn jpeg_with_orientation(orientation: u8) -> Vec<u8> {
        let img = RgbImage::from_fn(40, 20, |x, _| {
            if x < 20 {
                image::Rgb([255, 0, 0])
            } else {
                image::Rgb([0, 0, 255])
            }
        });
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
            .encode_image(&img)
            .unwrap();
        // APP1 "Exif" segment: big-endian TIFF, one IFD entry (tag 0x0112 = Orientation).
        let mut exif: Vec<u8> = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
        exif.extend_from_slice(&[0, orientation, 0, 0, 0, 0, 0, 0]);
        let len = u16::try_from(exif.len() + 2).unwrap();
        let mut out = jpeg[..2].to_vec(); // SOI
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(&exif);
        out.extend_from_slice(&jpeg[2..]);
        out
    }

    #[test]
    fn exif_orientation_6_is_applied_to_the_thumbnail() {
        let dir = tempfile::tempdir().unwrap();
        let p = Utf8PathBuf::from_path_buf(dir.path().join("rot.jpg")).unwrap();
        std::fs::write(&p, jpeg_with_orientation(6)).unwrap();
        let t = thumbnail(&p, 100).unwrap();
        // Stored 40x20 landscape, rotated 90 degrees clockwise: 20x40 portrait,
        // with the red (left) half now on top.
        assert_eq!((t.width(), t.height()), (20, 40));
        assert!(t.get_pixel(10, 5)[0] > 200, "top should be red");
        assert!(t.get_pixel(10, 35)[2] > 200, "bottom should be blue");
    }

    #[test]
    fn orientation_1_is_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let p = Utf8PathBuf::from_path_buf(dir.path().join("upright.jpg")).unwrap();
        std::fs::write(&p, jpeg_with_orientation(1)).unwrap();
        let t = thumbnail(&p, 100).unwrap();
        assert_eq!((t.width(), t.height()), (40, 20));
        assert!(t.get_pixel(5, 10)[0] > 200, "left should be red");
    }

    #[test]
    fn destination_that_is_the_source_is_refused_and_original_survives() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
        let src = root.join("a.jpg");
        let original = jpeg_with_orientation(1);
        std::fs::write(&src, &original).unwrap();
        assert!(matches!(
            render_to_cache(&src, &src, 16),
            Err(ThumbError::DestIsSource { .. })
        ));
        // Also through a hard link (a filesystem alias of the same file); Unix only,
        // where we compare device+inode.
        #[cfg(unix)]
        {
            let link = root.join("alias.jpg");
            std::fs::hard_link(&src, &link).unwrap();
            assert!(matches!(
                render_to_cache(&src, &link, 16),
                Err(ThumbError::DestIsSource { .. })
            ));
        }
        assert_eq!(std::fs::read(&src).unwrap(), original);
    }
}
