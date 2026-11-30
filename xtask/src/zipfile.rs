//! A minimal zip writer for the trial package: stored (uncompressed) entries,
//! Unix permissions, a fixed timestamp so the same inputs give the same zip.
//!
//! Why not a crate: the package needs exactly this much of the format, a new
//! dependency would have to be reviewed for licence and supply chain (ADR-0003),
//! and the system `zip` tool is missing on some machines. `unzip` and Finder read
//! the result; `unzip -t` is part of the tests. Archives over 4 GiB are refused
//! (no Zip64): a trial is a few megabytes.

use anyhow::{Result, bail};

/// 2026-01-01 00:00:00 in MS-DOS date/time form.
const DOS_DATE: u16 = ((2026 - 1980) << 9) | (1 << 5) | 1;
const DOS_TIME: u16 = 0;

/// One file in the archive.
pub struct Entry {
    /// Path inside the zip, `/`-separated, no leading slash.
    pub name: String,
    pub bytes: Vec<u8>,
    /// Unix permission bits, for example `0o755` for programs.
    pub mode: u32,
}

/// CRC-32 (IEEE, as used by zip).
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn le16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn le32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Builds the archive for `entries`, in the order given.
pub fn build(entries: &[Entry]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        if entry.name.starts_with('/') || entry.name.contains("..") || entry.name.contains('\\') {
            bail!("unsafe zip entry name {:?}", entry.name);
        }
        let (Ok(size), Ok(name_len), Ok(offset)) = (
            u32::try_from(entry.bytes.len()),
            u16::try_from(entry.name.len()),
            u32::try_from(out.len()),
        ) else {
            bail!("zip entry {:?} is too large for this writer", entry.name);
        };
        let crc = crc32(&entry.bytes);
        // Local file header.
        le32(&mut out, 0x0403_4b50);
        le16(&mut out, 20); // version needed
        le16(&mut out, 0x0800); // flags: UTF-8 names
        le16(&mut out, 0); // method: stored
        le16(&mut out, DOS_TIME);
        le16(&mut out, DOS_DATE);
        le32(&mut out, crc);
        le32(&mut out, size);
        le32(&mut out, size);
        le16(&mut out, name_len);
        le16(&mut out, 0); // extra length
        out.extend_from_slice(entry.name.as_bytes());
        out.extend_from_slice(&entry.bytes);
        // Central directory header.
        le32(&mut central, 0x0201_4b50);
        le16(&mut central, 0x0314); // made by: Unix (3), spec 2.0
        le16(&mut central, 20);
        le16(&mut central, 0x0800);
        le16(&mut central, 0);
        le16(&mut central, DOS_TIME);
        le16(&mut central, DOS_DATE);
        le32(&mut central, crc);
        le32(&mut central, size);
        le32(&mut central, size);
        le16(&mut central, name_len);
        le16(&mut central, 0); // extra
        le16(&mut central, 0); // comment
        le16(&mut central, 0); // disk number
        le16(&mut central, 0); // internal attributes
        le32(&mut central, (0o100_000 | entry.mode) << 16); // regular file + permissions
        le32(&mut central, offset);
        central.extend_from_slice(entry.name.as_bytes());
    }
    let (Ok(count), Ok(central_offset), Ok(central_len)) = (
        u16::try_from(entries.len()),
        u32::try_from(out.len()),
        u32::try_from(central.len()),
    ) else {
        bail!("zip archive is too large for this writer");
    };
    out.extend_from_slice(&central);
    le32(&mut out, 0x0605_4b50);
    le16(&mut out, 0);
    le16(&mut out, 0);
    le16(&mut out, count);
    le16(&mut out, count);
    le32(&mut out, central_len);
    le32(&mut out, central_offset);
    le16(&mut out, 0); // comment length
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn rejects_names_that_could_escape_the_extraction_folder() {
        for name in ["/etc/x", "../x", "a/../b", "a\\b"] {
            let entry = Entry {
                name: name.into(),
                bytes: vec![],
                mode: 0o644,
            };
            assert!(build(&[entry]).is_err(), "{name}");
        }
    }

    /// The archive must open in a real `unzip` (independent reader), keep
    /// contents and the executable bit. Skipped where `unzip` is not installed.
    #[test]
    fn unzip_reads_the_archive_back() {
        let have_unzip = Command::new("unzip")
            .arg("-v")
            .output()
            .is_ok_and(|o| o.status.success());
        if !have_unzip {
            eprintln!("skipped: `unzip` is not installed");
            return;
        }
        let entries = [
            Entry {
                name: "pkg/run.sh".into(),
                bytes: b"#!/bin/sh\necho hi\n".to_vec(),
                mode: 0o755,
            },
            Entry {
                name: "pkg/data/empty.jpg".into(),
                bytes: vec![],
                mode: 0o644,
            },
            Entry {
                name: "pkg/data/big.bin".into(),
                bytes: (0..100_000u32).map(|i| (i % 251) as u8).collect(),
                mode: 0o644,
            },
        ];
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("t.zip");
        std::fs::write(&zip, build(&entries).unwrap()).unwrap();
        let test = Command::new("unzip").arg("-tq").arg(&zip).output().unwrap();
        assert!(
            test.status.success(),
            "{}",
            String::from_utf8_lossy(&test.stdout)
        );
        let out = dir.path().join("out");
        let status = Command::new("unzip")
            .arg("-q")
            .arg(&zip)
            .arg("-d")
            .arg(&out)
            .status()
            .unwrap();
        assert!(status.success());
        for entry in &entries {
            assert_eq!(std::fs::read(out.join(&entry.name)).unwrap(), entry.bytes);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(out.join("pkg/run.sh"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o755);
        }
    }
}
