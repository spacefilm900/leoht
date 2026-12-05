//! `cargo xtask package-ui-trial`: the Gt-BRW trial zip (ADR-0010 section 10): `Leoht.app`
//! (arm64, macOS 15.0 or later, ad-hoc signed), the generated sample photos and a README, in
//! one folder `leoht-trial/`. On macOS it also checks the architecture, the minimum system,
//! the signature and a `--smoke` run of the packaged app. The zip is a build artifact only;
//! publishing it is a separate decision.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use camino::Utf8PathBuf;
use leoht_testkit::trial::{TRIAL_PHOTO_COUNT, write_trial_samples};

use crate::trial;
use crate::zipfile::{self, Entry};

const FOLDER: &str = "leoht-trial";
const APP: &str = "Leoht.app";
const EXECUTABLE: &str = "leoht-ui";
/// The oldest macOS the trial runs on (ADR-0010).
pub const MINIMUM_MACOS: &str = "15.0";
/// The zip's name.
pub const ZIP: &str = "leoht-trial-macos-arm64.zip";

/// The bundle's `Info.plist`.
fn info_plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleDisplayName</key><string>Leoht</string>
    <key>CFBundleExecutable</key><string>{EXECUTABLE}</string>
    <key>CFBundleIdentifier</key><string>dev.leoht.trial</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>Leoht</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>{version}</string>
    <key>CFBundleVersion</key><string>{version}</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.photography</string>
    <key>LSMinimumSystemVersion</key><string>{MINIMUM_MACOS}</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
"#
    )
}

/// Builds the zip from an already built `leoht-ui` binary (`--features trial`, release,
/// `MACOSX_DEPLOYMENT_TARGET=15.0`). Returns the zip's path.
pub fn run(root: &Path, binary: &Path, out_dir: &Path) -> Result<PathBuf> {
    if !binary.is_file() {
        bail!(
            "no binary at {}: build it with `MACOSX_DEPLOYMENT_TARGET={MINIMUM_MACOS} cargo build --release -p leoht-ui --features trial`",
            binary.display()
        );
    }
    let stage = out_dir.join(FOLDER);
    if stage.exists() {
        fs::remove_dir_all(&stage).with_context(|| format!("clearing {}", stage.display()))?;
    }
    let macos = stage.join(APP).join("Contents/MacOS");
    fs::create_dir_all(&macos)?;
    let packaged = macos.join(EXECUTABLE);
    fs::copy(binary, &packaged)?;
    set_executable(&packaged)?;
    let version = env!("CARGO_PKG_VERSION");
    fs::write(
        stage.join(APP).join("Contents/Info.plist"),
        info_plist(version),
    )?;
    fs::copy(root.join("trial/app/README.txt"), stage.join("README.txt"))?;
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
        "leoht-ui",
        &["trial".to_owned()],
        &[samples.to_string_lossy().into_owned()],
    )?;
    if cfg!(target_os = "macos") {
        mac_checks(&stage)?;
    } else {
        println!("not on macOS: architecture, minimum system, signature and smoke checks skipped");
    }
    let mut files = Vec::new();
    collect(&stage, &stage, &mut files)?;
    files.sort();
    let mut entries = Vec::new();
    for rel in &files {
        let executable = rel.ends_with(&format!("MacOS/{EXECUTABLE}"));
        entries.push(Entry {
            name: format!("{FOLDER}/{rel}"),
            bytes: fs::read(stage.join(rel))?,
            mode: if executable { 0o755 } else { 0o644 },
        });
    }
    let heic = trial::heif_entries(
        entries
            .iter()
            .map(|e| (e.name.as_str(), e.bytes.as_slice())),
    );
    if !heic.is_empty() {
        bail!(
            "the trial zip must not contain HEIC/HEIF files (SQ-1): {}",
            heic.join(", ")
        );
    }
    let zip = out_dir.join(ZIP);
    fs::write(&zip, zipfile::build(&entries)?)?;
    println!(
        "wrote {} ({} files, {} bytes)",
        zip.display(),
        entries.len(),
        fs::metadata(&zip)?.len()
    );
    Ok(zip)
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// Runs a tool and returns what it printed (both streams), failing if it fails.
fn tool(program: &str, args: &[&str], envs: &[(&str, &Path)]) -> Result<String> {
    let mut command = Command::new(program);
    command.args(args);
    for (key, value) in envs {
        command.env(key, value);
    }
    let out = command
        .output()
        .with_context(|| format!("running {program}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        bail!("`{program} {}` failed: {text}", args.join(" "));
    }
    Ok(text)
}

/// Architecture, minimum system, ad-hoc signature and a smoke run of the packaged app.
fn mac_checks(stage: &Path) -> Result<()> {
    let app = stage.join(APP);
    let app_text = app.to_string_lossy().into_owned();
    let exe = app.join("Contents/MacOS").join(EXECUTABLE);
    let exe_text = exe.to_string_lossy().into_owned();
    let archs = tool("lipo", &["-archs", &exe_text], &[])?;
    if archs.trim() != "arm64" {
        bail!("the app must be arm64 only, it is: {}", archs.trim());
    }
    let build = tool("vtool", &["-show-build", &exe_text], &[])?;
    let minos = build
        .lines()
        .find_map(|l| l.trim().strip_prefix("minos "))
        .map(str::trim)
        .unwrap_or_default()
        .to_owned();
    if minos != MINIMUM_MACOS {
        bail!("the app must need macOS {MINIMUM_MACOS}, it needs {minos:?}");
    }
    tool(
        "codesign",
        &["--force", "--sign", "-", "--timestamp=none", &app_text],
        &[],
    )?;
    tool(
        "codesign",
        &["--verify", "--strict", "--verbose=2", &app_text],
        &[],
    )?;
    let signature = tool("codesign", &["-dv", &app_text], &[])?;
    if !signature.contains("Signature=adhoc") {
        bail!("expected an ad-hoc signature: {signature}");
    }
    // The smoke run writes its working files elsewhere, so the zip holds no `data/` folder.
    let scratch = tempfile::tempdir()?;
    let smoke = tool(
        &exe_text,
        &["--smoke"],
        &[
            ("LEOHT_DATA_DIR", scratch.path()),
            ("LEOHT_CACHE_DIR", &scratch.path().join("cache")),
        ],
    )?;
    if !smoke.contains("smoke ok") || !smoke.contains("samples opened true") {
        bail!("the packaged app's smoke run failed: {smoke}");
    }
    if stage.join("data").exists() {
        bail!("the smoke run wrote into the trial folder");
    }
    println!(
        "mac checks: arm64, minos {minos}, ad-hoc signed, {}",
        smoke.trim()
    );
    Ok(())
}

/// `/`-separated paths of every file under `dir`.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_says_arm64_era_macos_and_names_its_program() {
        let plist = info_plist("0.1.0");
        assert!(plist.contains("<key>LSMinimumSystemVersion</key><string>15.0</string>"));
        assert!(plist.contains("<key>CFBundleExecutable</key><string>leoht-ui</string>"));
        assert!(plist.contains("<key>NSHighResolutionCapable</key><true/>"));
    }
}
