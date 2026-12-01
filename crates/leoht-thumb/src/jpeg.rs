//! Reduced-size JPEG decoding: the main memory saving for thumbnails.
//!
//! A JPEG stores each 8x8 block of pixels as 64 frequency coefficients. The
//! decoder can rebuild a block at 1/2, 1/4 or 1/8 of its size straight from the
//! low-frequency coefficients, skipping most of the work and never allocating the
//! full-size picture. A 6720x4480 camera JPEG reduced to 1/8 is 840x560: about
//! 1.4 MB instead of 90 MB, and much faster to produce. Thumbnails are at most a
//! few hundred pixels, so nothing visible is lost.
//!
//! This module only handles what is simple and common (8-bit grey or RGB). Anything
//! else, such as CMYK or an unusual encoding, returns `Ok(None)` and the caller
//! falls back to a full decode.

use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Read};

use camino::Utf8Path;
use image::error::{DecodingError, ImageFormatHint};
use image::error::{LimitError, LimitErrorKind};
use image::metadata::Orientation;
use image::{ImageError, ImageFormat, RgbImage};
use jpeg_decoder::{CodingProcess, Decoder, PixelFormat};

use crate::{MAX_DECODE_BYTES, MemoryBudget};

/// The reduced picture is kept at least this many times the target edge, so the
/// final resize still has real pixels to work from (it is a sharper filter than
/// the decoder's block scaling).
const HEADROOM: u32 = 2;

/// Working bytes per pixel of the reduced picture: the component planes, the
/// colour conversion and the RGB result, with room to spare.
const BYTES_PER_REDUCED_PIXEL: u64 = 8;

/// Progressive JPEGs keep every coefficient of the full-size picture (two bytes
/// each, three components) until the last scan is read, so they cost this much per
/// full-size pixel whatever the reduction. That is the worst case, 4:4:4: 4:2:0
/// files measure about 3.2, but the decoder does not say which it has, and
/// under-counting would let a huge file past the cap, so it is charged at 6.
const BYTES_PER_PROGRESSIVE_PIXEL: u64 = 6;

/// Rounds a length up to a whole number of 96-pixel units. The decoder pads every
/// component to whole MCUs, which are 8 x (sampling factor) pixels: 8, 16, 24 or 32.
/// 96 is a multiple of all four, so whatever the sampling factors, the padding is
/// covered, and a very narrow picture costs far more than width x height suggests.
/// On a real photo the over-charge is under 1%.
fn padded(length: u16) -> u64 {
    u64::from(length).div_ceil(96) * 96
}

/// Working bytes needed to decode a `full`-size picture reduced to `reduced`.
fn estimate(full: (u16, u16), reduced: (u16, u16), progressive: bool) -> u64 {
    let mut bytes = padded(reduced.0) * padded(reduced.1) * BYTES_PER_REDUCED_PIXEL;
    if progressive {
        bytes += padded(full.0) * padded(full.1) * BYTES_PER_PROGRESSIVE_PIXEL;
    }
    bytes
}

/// A reduced picture and the orientation its EXIF asks for.
#[derive(Debug)]
pub(crate) struct Reduced {
    /// The pixels, as stored (not rotated).
    pub image: RgbImage,
    /// The EXIF orientation, if the file has a readable one.
    pub orientation: Option<Orientation>,
}

/// Decodes the JPEG at `path` reduced so its longest edge is at least
/// `HEADROOM * target_edge` where the picture is that large, holding permits of
/// `budget` while it works. Streams the file: unlike the `image` crate's JPEG
/// decoder, it never holds the whole file in memory.
///
/// Returns `Ok(None)` for JPEGs this decoder does not handle, and for pictures too
/// small to reduce, so the caller can fall back to a full decode.
///
/// # Errors
/// The file cannot be read, or the JPEG is damaged or cut short. This decoder is
/// strict: a JPEG whose picture data ends early is an error, not a grey patch.
pub(crate) fn decode_reduced(
    path: &Utf8Path,
    target_edge: u32,
    budget: &MemoryBudget,
) -> Result<Option<Reduced>, ImageError> {
    let mut decoder = Decoder::new(BufReader::new(File::open(path)?));
    match decoder.read_info() {
        Ok(()) => {}
        Err(jpeg_decoder::Error::Unsupported(_)) => return Ok(None),
        Err(e) => return Err(decoding_error(e)),
    }
    let Some(info) = decoder.info() else {
        return Ok(None);
    };
    if !matches!(info.pixel_format, PixelFormat::L8 | PixelFormat::RGB24) {
        return Ok(None);
    }
    let want = u16::try_from(target_edge.saturating_mul(HEADROOM)).unwrap_or(u16::MAX);
    let (width, height) = decoder.scale(want, want).map_err(decoding_error)?;
    if (width, height) == (info.width, info.height) {
        // Nothing to reduce: a small picture. The `image` crate's decoder is faster at a
        // full-size decode (measured: this decoder was about 19% slower on 640x480
        // files), and a small file costs little memory either way, so leave it to that.
        return Ok(None);
    }

    let progressive = info.coding_process == CodingProcess::DctProgressive;
    let bytes = estimate((info.width, info.height), (width, height), progressive);
    if bytes > MAX_DECODE_BYTES {
        // Refused, not attempted: a hostile header must not be able to ask for gigabytes.
        return Err(ImageError::Limits(LimitError::from_kind(
            LimitErrorKind::InsufficientMemory,
        )));
    }
    let permit = budget.acquire(bytes);
    let outcome = decoder.decode();
    let orientation = decoder.exif_data().and_then(exif_orientation);
    // Progressive JPEGs keep their coefficient buffers inside the decoder after `decode`
    // returns: free them *before* handing the memory back to the budget.
    drop(decoder);
    drop(permit);
    let pixels = match outcome {
        Ok(pixels) => pixels,
        Err(jpeg_decoder::Error::Unsupported(_)) => return Ok(None),
        Err(e) => return Err(decoding_error(e)),
    };
    let rgb = if info.pixel_format == PixelFormat::L8 {
        pixels.iter().flat_map(|&g| [g, g, g]).collect()
    } else {
        pixels
    };
    Ok(RgbImage::from_raw(u32::from(width), u32::from(height), rgb)
        .map(|image| Reduced { image, orientation }))
}

/// The orientation in raw EXIF data (starting at the TIFF header), as the scanner reads it.
fn exif_orientation(data: &[u8]) -> Option<Orientation> {
    let exif = exif::Reader::new().read_raw(data.to_vec()).ok()?;
    let value = exif
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)?
        .value
        .get_uint(0)?;
    Orientation::from_exif(u8::try_from(value).ok()?)
}

/// Wraps a decoder failure in the error type the rest of the crate uses. The
/// decoder reports a file that ends too early as a bare "failed to fill whole
/// buffer"; that is turned into a message a person can act on.
fn decoding_error(e: jpeg_decoder::Error) -> ImageError {
    match e {
        jpeg_decoder::Error::Io(io) if io.kind() == ErrorKind::UnexpectedEof => truncated(),
        jpeg_decoder::Error::Io(io) => ImageError::IoError(io),
        other => ImageError::Decoding(DecodingError::new(
            ImageFormatHint::Exact(ImageFormat::Jpeg),
            other,
        )),
    }
}

/// The error for a JPEG whose picture data stops early (FR-LIB-10).
pub(crate) fn truncated() -> ImageError {
    ImageError::Decoding(DecodingError::new(
        ImageFormatHint::Exact(ImageFormat::Jpeg),
        "truncated JPEG: the file ends before the picture data does",
    ))
}

/// Checks that the JPEG in `reader` is complete: its headers, all of its picture
/// data and the end-of-image marker are there. Walks the JPEG's marker segments
/// and skips over the picture data, so it costs one sequential read of the file
/// and no memory to speak of. Bytes after the end marker (thumbnails, maker
/// notes, a motion-photo video) are ignored.
///
/// The decoder in this module already notices a truncated file; this is the check
/// for JPEGs it hands to the lenient full decoder, which would otherwise fill the
/// missing part with grey and call the file fine.
///
/// # Errors
/// Only read errors; a cut-off file is `Ok(false)`.
pub(crate) fn is_complete(mut reader: impl BufRead) -> std::io::Result<bool> {
    let mut soi = [0u8; 2];
    if reader.read_exact(&mut soi).is_err() || soi != [0xFF, 0xD8] {
        return Ok(false);
    }
    let mut saw_scan = false;
    let mut marker = next_marker(&mut reader)?;
    while let Some(m) = marker {
        match m {
            // End of image: complete if there was a picture to end.
            0xD9 => return Ok(saw_scan),
            // Markers without a length: restart, SOI, TEM.
            0x01 | 0xD0..=0xD8 => marker = next_marker(&mut reader)?,
            _ => {
                let mut len = [0u8; 2];
                if reader.read_exact(&mut len).is_err() {
                    return Ok(false);
                }
                let payload = u64::from(u16::from_be_bytes(len)).saturating_sub(2);
                if skip(&mut reader, payload)? != payload {
                    return Ok(false);
                }
                if m == 0xDA {
                    saw_scan = true;
                    marker = skip_entropy_data(&mut reader)?;
                } else {
                    marker = next_marker(&mut reader)?;
                }
            }
        }
    }
    Ok(false)
}

/// Reads up to the next marker and returns its code; `None` at the end of the file.
fn next_marker(reader: &mut impl BufRead) -> std::io::Result<Option<u8>> {
    let mut byte = [0u8; 1];
    loop {
        if reader.read(&mut byte)? == 0 {
            return Ok(None);
        }
        if byte[0] != 0xFF {
            continue; // Garbage between segments: tolerated, as decoders do.
        }
        // Any number of 0xFF fill bytes may precede the code.
        loop {
            if reader.read(&mut byte)? == 0 {
                return Ok(None);
            }
            match byte[0] {
                0xFF => {}
                0x00 => break, // An escaped 0xFF, not a marker.
                code => return Ok(Some(code)),
            }
        }
    }
}

/// Skips the entropy-coded picture data after a scan header and returns the marker
/// that ends it: `FF 00` is an escaped data byte and `FF D0..D7` a restart, both
/// part of the data.
fn skip_entropy_data(reader: &mut impl BufRead) -> std::io::Result<Option<u8>> {
    loop {
        match next_marker(reader)? {
            Some(0xD0..=0xD7) => {}
            other => return Ok(other),
        }
    }
}

/// Discards up to `n` bytes; returns how many there were.
fn skip(reader: &mut impl BufRead, n: u64) -> std::io::Result<u64> {
    std::io::copy(&mut reader.take(n), &mut std::io::sink())
}

#[cfg(test)]
#[path = "jpeg_tests.rs"]
mod tests;
