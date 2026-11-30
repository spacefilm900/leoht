//! Writes the synthetic library to disk.

use std::fs::{self, OpenOptions};
use std::io::Write as _;

use camino::{Utf8Path, Utf8PathBuf};
use thiserror::Error;

use crate::rng::SplitMix64;
use crate::synth::{encode_jpeg, encode_png};

/// Shape of the library to generate.
#[derive(Debug, Clone)]
pub struct LibrarySpec {
    /// Total number of photo files.
    pub count: usize,
    /// Seed; same seed + same spec = identical bytes.
    pub seed: u64,
    /// Photos per leaf folder.
    pub photos_per_folder: usize,
    /// Pixel width of generated JPEG and PNG files.
    pub width: u32,
    /// Pixel height of generated JPEG and PNG files.
    pub height: u32,
    /// Peak amplitude of per-pixel random noise added to the gradient (0 = none).
    /// Noise makes the files compress like real photographs (a smooth gradient
    /// gives a JPEG a few hundred bytes), so file sizes and decode times are realistic.
    pub noise: u8,
    /// Give JPEGs camera-like EXIF (date, camera, orientation, a 160x120
    /// embedded preview), so scans exercise the metadata path.
    pub exif: bool,
}

impl Default for LibrarySpec {
    /// Tiny 16x16 images without EXIF: fast to write, for functional tests.
    fn default() -> Self {
        Self {
            count: 1_000,
            seed: 0x1E_0F7,
            photos_per_folder: 100,
            width: 16,
            height: 16,
            noise: 0,
            exif: false,
        }
    }
}

impl LibrarySpec {
    /// The volume-test library (FR-FND-07): 640x480 JPEGs with camera-like
    /// EXIF and an embedded preview, 100 photos per folder. Real photos are
    /// far bigger (a 12 MP JPEG is 3 to 5 MB); this size keeps a 10k library
    /// generatable on CI in about a minute, at the cost of understating
    /// decode time. Volume reports say so.
    #[must_use]
    pub fn volume(count: usize) -> Self {
        Self {
            count,
            width: 640,
            height: 480,
            exif: true,
            ..Self::default()
        }
    }
}

impl LibrarySpec {
    /// A library of full-size camera files: 24-megapixel (6720x4480) noisy JPEGs with
    /// camera-like EXIF, about 8 MB each, like the 5D Mark IV files of the real sample
    /// photos. For full-size performance checks on CI without committing any photo; at a few
    /// hundred milliseconds per file to write, keep `count` to tens.
    #[must_use]
    pub fn camera(count: usize) -> Self {
        Self {
            count,
            width: 6720,
            height: 4480,
            noise: 8,
            exif: true,
            photos_per_folder: 20,
            ..Self::default()
        }
    }
}

/// What was written.
#[derive(Debug, PartialEq, Eq)]
pub struct GeneratedLibrary {
    /// Files written.
    pub photos: usize,
    /// Leaf folders created.
    pub folders: usize,
}

/// Generation failed.
#[derive(Debug, Error)]
pub enum TestkitError {
    /// Filesystem failure.
    #[error("cannot write {path}: {source}")]
    Io {
        /// The path involved.
        path: Utf8PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// Image encoding failure.
    #[error("cannot encode synthetic image: {0}")]
    Encode(#[from] image::ImageError),
    /// EXIF block could not be written.
    #[error("cannot write synthetic EXIF: {0}")]
    Exif(String),
    /// `photos_per_folder` was zero.
    #[error("photos_per_folder must be at least 1")]
    EmptyFolders,
}

/// Generates `spec.count` files under `root`, laid out as
/// `year-NNNN/folder-NNNNN/IMG_NNNNNN.<ext>`.
///
/// Mix: ~80% JPEG, ~10% PNG, ~5% HEIC and ~5% RAW. The HEIC and RAW files are
/// placeholders with a valid signature followed by noise: the scanner only
/// *detects* those formats in Phase 1 (ADR-0004), so their pixels never matter.
///
/// # Errors
/// Filesystem or encoding failure, `photos_per_folder == 0`, or a target file that already
/// exists (existing files are never overwritten: generate into a fresh folder).
pub fn generate_library(
    root: &Utf8Path,
    spec: &LibrarySpec,
) -> Result<GeneratedLibrary, TestkitError> {
    if spec.photos_per_folder == 0 {
        return Err(TestkitError::EmptyFolders);
    }
    for index in 0..spec.count {
        let folder = index / spec.photos_per_folder;
        let dir = root
            .join(format!("year-{}", 2000 + folder % 25))
            .join(format!("folder-{folder:05}"));
        // Each photo gets its own RNG stream so files are independent of generation order.
        let mut rng = SplitMix64::new(spec.seed ^ (index as u64).wrapping_mul(0x9E37_79B9));
        let (ext, bytes) = match rng.next_u64() % 20 {
            0..=15 => ("jpg", encode_jpeg(&mut rng, spec, index)?),
            16..=17 => ("png", encode_png(&mut rng, spec)?),
            18 => ("heic", placeholder(HEIC_MAGIC, &mut rng)),
            _ => ("cr2", placeholder(CR2_MAGIC, &mut rng)),
        };
        fs::create_dir_all(&dir).map_err(|source| TestkitError::Io {
            path: dir.clone(),
            source,
        })?;
        let file = dir.join(format!("IMG_{index:06}.{ext}"));
        // `create_new` refuses to overwrite: generating into a folder that already holds
        // a file with this name must never destroy it (it could be someone's real photo).
        write_new(&file, &bytes).map_err(|source| TestkitError::Io { path: file, source })?;
    }
    Ok(GeneratedLibrary {
        photos: spec.count,
        folders: spec.count.div_ceil(spec.photos_per_folder),
    })
}

/// Writes `bytes` to a file that must not exist yet (atomic check, no race).
fn write_new(path: &Utf8Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)
}

/// An ISOBMFF `ftyp` box with HEIC brands: what makes a file detectable as HEIC.
const HEIC_MAGIC: &[u8] = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic";
/// A little-endian TIFF header with the `CR` marker Canon CR2 files carry.
const CR2_MAGIC: &[u8] = b"II*\0\x10\0\0\0CR\x02\0";

/// A valid signature followed by 64 bytes of seeded noise, standing in for an
/// undecodable HEIC/RAW file.
fn placeholder(magic: &[u8], rng: &mut SplitMix64) -> Vec<u8> {
    let mut out = magic.to_vec();
    out.extend((0..8).flat_map(|_| rng.next_u64().to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hash of every file's relative path and contents, in sorted order.
    fn fingerprint(root: &Utf8Path) -> String {
        let mut files = Vec::new();
        let mut stack = vec![root.to_owned()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let path = Utf8PathBuf::from_path_buf(entry.unwrap().path()).unwrap();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    files.push(path);
                }
            }
        }
        files.sort();
        let mut hasher = blake3::Hasher::new();
        for f in files {
            hasher.update(f.strip_prefix(root).unwrap().as_str().as_bytes());
            hasher.update(&fs::read(&f).unwrap());
        }
        hasher.finalize().to_hex().to_string()
    }

    fn generate(spec: &LibrarySpec) -> (tempfile::TempDir, Utf8PathBuf, GeneratedLibrary) {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
        let report = generate_library(&root, spec).unwrap();
        (dir, root, report)
    }

    #[test]
    fn same_spec_gives_identical_bytes_and_a_different_seed_does_not() {
        let spec = LibrarySpec {
            count: 60,
            photos_per_folder: 25,
            ..LibrarySpec::default()
        };
        let (_d1, r1, report) = generate(&spec);
        let (_d2, r2, _) = generate(&spec);
        let (_d3, r3, _) = generate(&LibrarySpec {
            seed: spec.seed + 1,
            ..spec.clone()
        });
        assert_eq!(
            report,
            GeneratedLibrary {
                photos: 60,
                folders: 3
            }
        );
        assert_eq!(fingerprint(&r1), fingerprint(&r2));
        assert_ne!(fingerprint(&r1), fingerprint(&r3));
    }

    #[test]
    fn volume_spec_writes_camera_like_jpegs() {
        let (_dir, root, _) = generate(&LibrarySpec {
            photos_per_folder: 10,
            ..LibrarySpec::volume(10)
        });
        let first = root.join("year-2000/folder-00000/IMG_000000.jpg");
        let img = image::open(&first).unwrap();
        assert_eq!((img.width(), img.height()), (640, 480));
        let bytes = fs::read(&first).unwrap();
        let exif = exif::Reader::new()
            .read_from_container(&mut std::io::Cursor::new(bytes))
            .unwrap();
        assert!(
            exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)
                .is_some()
        );
        assert!(
            exif.get_field(exif::Tag::JPEGInterchangeFormat, exif::In::THUMBNAIL)
                .is_some()
        );
    }

    #[test]
    fn noise_makes_files_compress_like_photographs_and_zero_noise_changes_nothing() {
        let size_of = |noise| {
            let dir = tempfile::tempdir().unwrap();
            let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
            let spec = LibrarySpec {
                count: 1,
                width: 320,
                height: 240,
                noise,
                ..LibrarySpec::default()
            };
            generate_library(&root, &spec).unwrap();
            let file = walk_files(&root).pop().unwrap();
            fs::metadata(file).unwrap().len()
        };
        let (smooth, noisy) = (size_of(0), size_of(8));
        assert!(noisy > smooth * 2, "{smooth} bytes smooth, {noisy} noisy");
        assert_eq!(size_of(8), noisy, "noise is deterministic");
    }

    fn walk_files(dir: &Utf8Path) -> Vec<Utf8PathBuf> {
        let mut out = Vec::new();
        for entry in fs::read_dir(dir).unwrap() {
            let path = Utf8PathBuf::from_path_buf(entry.unwrap().path()).unwrap();
            if path.is_dir() {
                out.extend(walk_files(&path));
            } else {
                out.push(path);
            }
        }
        out
    }

    #[test]
    fn zero_photos_per_folder_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
        let spec = LibrarySpec {
            photos_per_folder: 0,
            ..LibrarySpec::default()
        };
        assert!(matches!(
            generate_library(&root, &spec),
            Err(TestkitError::EmptyFolders)
        ));
    }

    #[test]
    fn existing_files_are_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let root = Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap();
        let spec = LibrarySpec {
            count: 1,
            seed: 1,
            ..LibrarySpec::default()
        };
        // Pre-create the exact file the generator would write first.
        let victim = root.join("year-2000/folder-00000").join("IMG_000000.jpg");
        fs::create_dir_all(victim.parent().unwrap()).unwrap();
        fs::write(&victim, b"someone's real photo").unwrap();
        let err = generate_library(&root, &spec).unwrap_err();
        assert!(matches!(err, TestkitError::Io { .. }), "got {err:?}");
        assert_eq!(fs::read(&victim).unwrap(), b"someone's real photo");
    }
}
