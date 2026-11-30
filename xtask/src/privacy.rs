//! `cargo xtask check-privacy`: committed sample photos carry no personal metadata
//! (FR-FND-14, SQ-6).
//!
//! The rule is an **allow-list**, so a tag nobody thought of is refused rather than let
//! through: a photo may keep only the capture date and time, camera make and model,
//! exposure settings, orientation, colour profile and pixel size. Anything else in the
//! EXIF (GPS, body/lens/internal serial numbers, owner, artist, maker notes, thumbnails,
//! unique IDs, software or host names) fails, as does XMP, IPTC, Apple's maker-note
//! header and PNG text chunks. The allow-list here must match `prepare.py` in
//! `tests/fixtures/real-photos/`, which strips the files.
//!
//! Every image must also have a row in `tests/fixtures/PROVENANCE.md` (its path, or a
//! `folder/**` entry).
//!
//! What it cannot see: faces or text in the pixels, and metadata in a format it does
//! not parse (it reads EXIF from JPEG, PNG, HEIF, WebP and TIFF).

use std::fs;
use std::io::Cursor;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use exif::{Context, In};

/// Image file extensions that are checked (lower case).
const EXTENSIONS: [&str; 15] = [
    "jpg", "jpeg", "png", "heic", "heif", "hif", "tif", "tiff", "webp", "raf", "cr2", "cr3", "nef",
    "arw", "dng",
];

/// Folders never searched.
const SKIP_DIRS: [&str; 4] = ["target", ".git", "node_modules", "venv"];

/// The EXIF tags a committed photo may keep: (context, tag number).
const ALLOWED: &[(Context, u16)] = &[
    (Context::Tiff, 271),   // Make
    (Context::Tiff, 272),   // Model
    (Context::Tiff, 274),   // Orientation
    (Context::Tiff, 34665), // the pointer to the Exif IFD (structure, not data)
    (Context::Exif, 36864), // ExifVersion
    (Context::Exif, 36867), // DateTimeOriginal
    (Context::Exif, 36868), // DateTimeDigitized
    (Context::Exif, 36880), // OffsetTime
    (Context::Exif, 36881), // OffsetTimeOriginal
    (Context::Exif, 36882), // OffsetTimeDigitized
    (Context::Exif, 37520), // SubSecTime
    (Context::Exif, 37521), // SubSecTimeOriginal
    (Context::Exif, 37522), // SubSecTimeDigitized
    (Context::Exif, 33434), // ExposureTime
    (Context::Exif, 33437), // FNumber
    (Context::Exif, 34850), // ExposureProgram
    (Context::Exif, 34855), // PhotographicSensitivity (ISO)
    (Context::Exif, 37377), // ShutterSpeedValue
    (Context::Exif, 37378), // ApertureValue
    (Context::Exif, 37379), // BrightnessValue
    (Context::Exif, 37380), // ExposureBiasValue
    (Context::Exif, 37383), // MeteringMode
    (Context::Exif, 37385), // Flash
    (Context::Exif, 37386), // FocalLength
    (Context::Exif, 40961), // ColorSpace
    (Context::Exif, 40962), // PixelXDimension
    (Context::Exif, 40963), // PixelYDimension
    (Context::Exif, 41986), // ExposureMode
    (Context::Exif, 41987), // WhiteBalance
    (Context::Exif, 41989), // FocalLengthIn35mmFilm
    (Context::Exif, 42035), // LensMake
    (Context::Exif, 42036), // LensModel
];

/// Byte strings that must not appear anywhere in a committed photo, with why.
const FORBIDDEN_BYTES: &[(&[u8], &str)] = &[
    (b"<x:xmpmeta", "an XMP packet"),
    (b"http://ns.adobe.com/", "XMP or Photoshop metadata"),
    (b"Photoshop 3.0", "IPTC/Photoshop metadata"),
    (b"Apple iOS\0", "an Apple maker note"),
];

/// PNG chunks that can hold free text or a timestamp.
const PNG_TEXT_CHUNKS: [&[u8; 4]; 4] = [b"tEXt", b"zTXt", b"iTXt", b"tIME"];

/// True if `path` has a checked image extension.
fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Problems with one file's bytes; empty means it is clean. `name` is for messages only.
#[must_use]
pub fn problems_in(name: &str, bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    for (needle, what) in FORBIDDEN_BYTES {
        if bytes.windows(needle.len()).any(|w| w == *needle) {
            out.push(format!("{name}: contains {what}"));
        }
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        out.extend(png_chunk_problems(name, bytes));
    }
    let mut reader = Cursor::new(bytes);
    // No EXIF at all is fine (and so is a format the reader does not parse).
    if let Ok(exif) = exif::Reader::new().read_from_container(&mut reader) {
        for field in exif.fields() {
            let allowed = field.ifd_num == In::PRIMARY
                && ALLOWED.contains(&(field.tag.context(), field.tag.number()));
            if !allowed {
                out.push(format!(
                    "{name}: EXIF {} ({} IFD, {:?}) is not on the allow-list",
                    field.tag,
                    if field.ifd_num == In::PRIMARY {
                        "primary"
                    } else {
                        "thumbnail"
                    },
                    field.tag.context()
                ));
            }
        }
    }
    out
}

fn png_chunk_problems(name: &str, bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 8;
    while let Some(head) = bytes.get(at..at + 8) {
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let kind = &head[4..8];
        if PNG_TEXT_CHUNKS.iter().any(|c| c.as_slice() == kind) {
            out.push(format!(
                "{name}: PNG chunk {} (free text or a timestamp)",
                String::from_utf8_lossy(kind)
            ));
        }
        at = at.saturating_add(12).saturating_add(len);
    }
    out
}

fn walk(dir: &Path, files: &mut Vec<std::path::PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            let skip = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| SKIP_DIRS.contains(&n));
            if !skip {
                walk(&path, files)?;
            }
        } else if is_image(&path) {
            files.push(path);
        }
    }
    Ok(())
}

/// True if `rel` (repo-relative, `/`-separated) has a row in `provenance`: its exact path,
/// or a `folder/**` entry that covers it.
#[must_use]
pub fn has_provenance(provenance: &str, rel: &str) -> bool {
    provenance.contains(rel)
        || rel.match_indices('/').any(|(i, _)| {
            let glob = format!("{}/**", &rel[..i]);
            provenance.contains(&glob)
        })
}

/// Checks every image file under `root` (skipping `target`, `.git`, `venv`). Prints a
/// summary; fails listing every problem.
pub fn check(root: &Path) -> Result<()> {
    let mut files = Vec::new();
    walk(root, &mut files)?;
    files.sort();
    // No PROVENANCE.md means no file is covered (so every photo is reported).
    let provenance =
        fs::read_to_string(root.join("tests/fixtures/PROVENANCE.md")).unwrap_or_default();
    let mut problems = Vec::new();
    for path in &files {
        let bytes = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let name = path
            .strip_prefix(root)
            .unwrap_or(path)
            .display()
            .to_string();
        problems.extend(problems_in(&name, &bytes));
        if !has_provenance(&provenance, &name.replace('\\', "/")) {
            problems.push(format!(
                "{name}: no row in tests/fixtures/PROVENANCE.md (source and licence are required)"
            ));
        }
    }
    if problems.is_empty() {
        println!(
            "privacy check: {} committed image files, none with GPS, serial numbers, owner names, Apple identifiers, maker notes, XMP or IPTC, and each has a provenance row",
            files.len()
        );
        return Ok(());
    }
    for p in &problems {
        eprintln!("privacy check: {p}");
    }
    bail!(
        "{} privacy problem(s) in committed photos (FR-FND-14): strip them (tests/fixtures/real-photos/prepare.py) before committing",
        problems.len()
    )
}

#[cfg(test)]
#[path = "privacy_tests.rs"]
mod tests;
