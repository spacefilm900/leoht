//! Repo automation, run as `cargo xtask <command>`.
//!
//! Commands:
//! * `gen-library`  – write a deterministic synthetic photo library (for volume tests).
//! * `bless`        – regenerate golden-image references after an intended change.
//! * `check-size`   – enforce the source-file size limits from ADR-0003.
//! * `check-trial` – fail if the trial build could decode HEIC or ships HEIC samples (FR-LIB-04).
//! * `check-ui-boundary` – fail if the engine or the UI model depends, even indirectly, on a GUI toolkit (ADR-0010).
//! * `record-baselines` – rewrite `perf/baselines.json` as the median of the runs in `perf/samples/` (FR-FND-07).
//! * `check-privacy` – fail if a committed photo carries GPS, serial numbers or other personal metadata (FR-FND-14).
//! * `package-trial` – build the Gt-LIB trial zip from a built `leoht` binary.
//! * `package-ui-trial` – build the Gt-BRW trial zip (`Leoht.app`, samples, README) from a built `leoht-ui`.
//! * `walkthrough` – capture the usability review's screenshots and state catalogue (needs a graphics adapter).
//! * `ci`           – run the same required checks as CI, locally (needs `cargo-deny`).
//!
//! Every command works from the workspace root, whatever folder it is invoked from.

// Automation prints progress; the workspace print lints target library crates.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod baselines;
mod package;
mod package_ui;
mod privacy;
mod size;
mod trial;
mod ui_boundary;
mod zipfile;

use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, Result, bail};
use camino::{Utf8Path, Utf8PathBuf};
use clap::{Parser, Subcommand};
use leoht_testkit::{LibrarySpec, generate_library};

#[derive(Parser)]
#[command(name = "xtask", about = "Leoht repo automation")]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Generate a deterministic synthetic library.
    GenLibrary {
        /// Number of photos.
        #[arg(long, default_value_t = 1_000)]
        count: usize,
        /// Output folder (created if missing).
        #[arg(long, default_value = "target/volume-library")]
        out: Utf8PathBuf,
        /// Seed; the same seed always produces the same bytes.
        #[arg(long, default_value_t = LibrarySpec::default().seed)]
        seed: u64,
        /// Photos per leaf folder.
        #[arg(long, default_value_t = LibrarySpec::default().photos_per_folder)]
        per_folder: usize,
        /// Tiny 16x16 images without EXIF instead of the volume-test library
        /// (640x480 JPEGs with EXIF and embedded previews).
        #[arg(long)]
        tiny: bool,
        /// Full-size camera files instead: 24-megapixel noisy JPEGs with EXIF, about 8 MB
        /// each (keep `--count` to tens). For full-size performance checks.
        #[arg(long, conflicts_with = "tiny")]
        camera: bool,
    },
    /// Re-record golden-image references (review the diff before committing!).
    Bless,
    /// Fail if any Rust file exceeds the hard size limit; warn above the soft limit.
    CheckSize,
    /// Fail if the trial build could decode HEIC or ships HEIC samples (FR-LIB-04, SQ-1).
    CheckTrial {
        /// The package built for the trial.
        #[arg(long, default_value = "leoht-cli")]
        package: String,
        /// Extra features the trial build enables.
        #[arg(long, value_delimiter = ',', default_value = "trial")]
        features: Vec<String>,
        /// Sample folders shipped with the trial (repo-relative; missing ones are fine).
        #[arg(long = "samples", default_value = "trial/samples")]
        samples: Vec<String>,
    },
    /// Fail if any committed photo carries GPS, serial numbers, owner names, Apple
    /// identifiers, maker notes, XMP or IPTC (FR-FND-14, SQ-6).
    CheckPrivacy {
        /// Folder to search (default: the whole repository).
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// Fail if any crate outside the front end depends, even indirectly, on a GUI toolkit
    /// (ADR-0010, FR-MAC-09). The toolkits are listed in `xtask/gui-crates.txt`.
    CheckUiBoundary,
    /// Rewrite `perf/baselines.json` as the median of the CI runs in `perf/samples/` (at least five
    /// per platform; see `perf/README.md`).
    RecordBaselines,
    /// Build the Gt-LIB trial zip (binary, try.sh, README, sample photos) from a built binary.
    PackageTrial {
        /// The `leoht` binary built with `--features trial` (default: `target/release/leoht`
        /// in the workspace; an explicit relative path is relative to where you run this).
        #[arg(long)]
        binary: Option<PathBuf>,
        /// Where the staging folder and the zip are written (default: `target/trial` in the workspace).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Build the Gt-BRW trial zip (Leoht.app, sample photos, README) from a built `leoht-ui`.
    PackageUiTrial {
        /// The `leoht-ui` binary built with `--features trial` (default:
        /// `target/release/leoht-ui` in the workspace).
        #[arg(long)]
        binary: Option<PathBuf>,
        /// Where the staging folder and the zip are written (default: `target/ui-trial`).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Capture the usability review's walkthrough and catalogue into a folder.
    Walkthrough {
        /// Where the pictures and the log go (default: `target/walkthrough`).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// fmt, clippy, tests, docs, cargo-deny, size, privacy and trial checks: the required CI checks.
    Ci,
}

/// The workspace root. `cargo xtask` runs from the caller's folder (the alias does not
/// `cd`), so repo-relative work must anchor here: xtask lives one level below the root.
fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map_or(manifest_dir.clone(), PathBuf::from)
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Task::GenLibrary {
            count,
            out,
            seed,
            per_folder,
            tiny,
            camera,
        } => gen_library(count, &out, seed, per_folder, tiny, camera),
        Task::Bless => run(
            "cargo",
            &["test", "-p", "leoht-it", "--test", "golden"],
            &[("LEOHT_BLESS", "1")],
        ),
        Task::CheckSize => size::check(&workspace_root()),
        Task::CheckTrial {
            package,
            features,
            samples,
        } => trial::check(&workspace_root(), &package, &features, &samples),
        Task::CheckUiBoundary => ui_boundary::check(&workspace_root()),
        Task::RecordBaselines => baselines::record(&workspace_root()),
        Task::CheckPrivacy { root } => privacy::check(&root.unwrap_or_else(workspace_root)),
        Task::PackageTrial { binary, out } => {
            let root = workspace_root();
            let absolute = |p: PathBuf| {
                if p.is_absolute() {
                    p
                } else {
                    std::env::current_dir().map_or(p.clone(), |d| d.join(&p))
                }
            };
            let binary = binary.map_or_else(|| root.join("target/release/leoht"), absolute);
            let out = out.map_or_else(|| root.join("target/trial"), absolute);
            package::run(&root, &binary, &out).map(|_| ())
        }
        Task::PackageUiTrial { binary, out } => {
            let root = workspace_root();
            let binary = binary.map_or_else(|| root.join("target/release/leoht-ui"), absolute);
            let out = out.map_or_else(|| root.join("target/ui-trial"), absolute);
            package_ui::run(&root, &binary, &out).map(|_| ())
        }
        Task::Walkthrough { out } => {
            let out = out.map_or_else(|| workspace_root().join("target/walkthrough"), absolute);
            std::fs::create_dir_all(&out)?;
            let dir = out.to_string_lossy().into_owned();
            run(
                "cargo",
                &[
                    "test",
                    "-p",
                    "leoht-ui",
                    "--test",
                    "walkthrough",
                    "--",
                    "--nocapture",
                ],
                &[("LEOHT_WALKTHROUGH_DIR", dir.as_str())],
            )
        }
        Task::Ci => ci(),
    }
}

/// `p` made absolute against the folder this was run from.
fn absolute(p: PathBuf) -> PathBuf {
    if p.is_absolute() {
        p
    } else {
        std::env::current_dir().map_or(p.clone(), |d| d.join(&p))
    }
}

/// `cargo xtask ci`: the required CI checks, run locally.
fn ci() -> Result<()> {
    run("cargo", &["fmt", "--all", "--check"], &[])?;
    run(
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--all-features",
            "--",
            "-D",
            "warnings",
        ],
        &[],
    )?;
    // Same flags as the CI `test` job (`--no-fail-fast` shows every failure at once).
    run(
        "cargo",
        &["test", "--workspace", "--all-features", "--no-fail-fast"],
        &[],
    )?;
    // Same as the CI `docs` job: broken intra-doc links fail the build.
    run(
        "cargo",
        &["doc", "--workspace", "--no-deps", "--all-features"],
        &[("RUSTDOCFLAGS", "-D warnings")],
    )?;
    // Same as the CI `cargo-deny` job (licences, advisories, bans, sources).
    if !Command::new("cargo")
        .args(["deny", "--version"])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        bail!("cargo-deny is required by CI: install it with `cargo install cargo-deny --locked`");
    }
    run("cargo", &["deny", "--all-features", "check"], &[])?;
    size::check(&workspace_root())?;
    privacy::check(&workspace_root())?;
    ui_boundary::check(&workspace_root())?;
    trial::check(
        &workspace_root(),
        "leoht-cli",
        &["trial".to_owned()],
        &["trial/samples".to_owned()],
    )
}

/// `cargo xtask gen-library`.
fn gen_library(
    count: usize,
    out: &Utf8Path,
    seed: u64,
    per_folder: usize,
    tiny: bool,
    camera: bool,
) -> Result<()> {
    let base = if tiny {
        LibrarySpec::default()
    } else if camera {
        LibrarySpec::camera(count)
    } else {
        LibrarySpec::volume(count)
    };
    let spec = LibrarySpec {
        count,
        seed,
        photos_per_folder: per_folder,
        ..base
    };
    let report = generate_library(out, &spec).context("generating library")?;
    println!(
        "wrote {} photos in {} folders to {out}",
        report.photos, report.folders
    );
    Ok(())
}

/// Runs a command, inheriting stdio, and fails if it exits non-zero.
fn run(program: &str, args: &[&str], env: &[(&str, &str)]) -> Result<()> {
    println!("$ {program} {}", args.join(" "));
    let status = Command::new(program)
        .current_dir(workspace_root())
        .args(args)
        .envs(env.iter().copied())
        .status()
        .with_context(|| format!("failed to start `{program}`"))?;
    if !status.success() {
        bail!("`{program} {}` failed with {status}", args.join(" "));
    }
    Ok(())
}
