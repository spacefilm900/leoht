//! `cargo xtask package-trial`: the Gt-LIB trial zip (binary, `try.sh`, README and
//! the generated sample photos), checked before it is written. The zip is a build
//! artifact only; publishing it is a separate decision (see `docs/process/`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use camino::Utf8PathBuf;
use leoht_testkit::trial::{TRIAL_PHOTO_COUNT, write_trial_samples};

use crate::trial;
use crate::zipfile::{self, Entry};

/// Name of the folder the zip unpacks to, and of the zip's single top-level entry.
const FOLDER: &str = "leoht-trial";

/// The zip's file name, which says what platform the binary inside is for.
fn zip_name() -> String {
    let os = std::env::consts::OS;
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    };
    format!("leoht-trial-{os}-{arch}.zip")
}

/// Builds the package from an already built `leoht` binary (built with
/// `--features trial`). Returns the zip path.
pub fn run(root: &Path, binary: &Path, out_dir: &Path) -> Result<PathBuf> {
    if !binary.is_file() {
        bail!(
            "no binary at {}: build it first with `cargo build --release -p leoht-cli --features trial`",
            binary.display()
        );
    }
    let stage = out_dir.join(FOLDER);
    if stage.exists() {
        fs::remove_dir_all(&stage).with_context(|| format!("clearing {}", stage.display()))?;
    }
    let samples = stage.join("samples");
    fs::create_dir_all(&samples)?;
    let samples_utf8 = Utf8PathBuf::from_path_buf(samples.clone())
        .map_err(|p| anyhow::anyhow!("non-UTF-8 path {}", p.display()))?;
    let listed = write_trial_samples(&samples_utf8).context("writing the sample photos")?;
    if listed.len() != TRIAL_PHOTO_COUNT {
        bail!(
            "expected {TRIAL_PHOTO_COUNT} sample photos, wrote {}",
            listed.len()
        );
    }

    // SQ-1: no HEIC decoding in the build, no HEIC in the samples.
    trial::check(
        root,
        "leoht-cli",
        &["trial".to_owned()],
        &[samples.to_string_lossy().into_owned()],
    )?;
    check_binary(binary)?;

    let mut entries = vec![
        file_entry("leoht", &fs::read(binary)?, 0o755),
        file_entry("try.sh", &fs::read(root.join("trial/try.sh"))?, 0o755),
        file_entry(
            "README.txt",
            &fs::read(root.join("trial/README.txt"))?,
            0o644,
        ),
    ];
    let mut sample_files = Vec::new();
    collect(&samples, &samples, &mut sample_files)?;
    sample_files.sort();
    for rel in sample_files {
        entries.push(file_entry(
            &format!("samples/{rel}"),
            &fs::read(samples.join(&rel))?,
            0o644,
        ));
    }
    let heic = trial::heif_entries(
        entries
            .iter()
            .map(|e| (e.name.as_str(), e.bytes.as_slice())),
    );
    if !heic.is_empty() {
        bail!(
            "the trial zip must not contain HEIC/HEIF files (FR-LIB-04, SQ-1): {}",
            heic.join(", ")
        );
    }
    let zip = out_dir.join(zip_name());
    fs::write(&zip, zipfile::build(&entries)?)?;
    println!(
        "wrote {} ({} files, {} bytes)",
        zip.display(),
        entries.len(),
        fs::metadata(&zip)?.len()
    );
    Ok(zip)
}

fn file_entry(name: &str, bytes: &[u8], mode: u32) -> Entry {
    Entry {
        name: format!("{FOLDER}/{name}"),
        bytes: bytes.to_vec(),
        mode,
    }
}

/// Asks the binary itself (not the dependency list) what it can do: it must
/// offer `trial feedback` and report that it does not decode HEIC.
fn check_binary(binary: &Path) -> Result<()> {
    let run = |args: &[&str]| -> Result<String> {
        let out = Command::new(binary)
            .args(args)
            .env_remove("LEOHT_CACHE_DIR")
            .output()
            .with_context(|| format!("running {}", binary.display()))?;
        if !out.status.success() {
            bail!(
                "`leoht {}` failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr)
            );
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let info = run(&["info", "--json"])?;
    let doc: serde_json::Value = serde_json::from_str(&info).context("parsing `leoht info`")?;
    let heic = doc["formats"]
        .as_array()
        .and_then(|all| all.iter().find(|f| f["format"] == "heic"))
        .context("`leoht info` lists no heic format")?;
    if heic["decoded"] != "no" {
        bail!("the binary claims to decode HEIC: {heic}");
    }
    run(&["trial", "feedback"]).context("the binary was not built with --features trial")?;
    println!("trial check: the binary offers `trial feedback` and does not decode HEIC");
    Ok(())
}

/// Library-relative `/`-separated paths of every file under `dir`, hidden ones too.
fn collect(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(base, &path, out)?;
        } else {
            let rel = path.strip_prefix(base)?;
            out.push(
                rel.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
    }
    Ok(())
}
