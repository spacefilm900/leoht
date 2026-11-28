//! The `trial` feature (requirement T10): `leoht trial feedback` exists only in
//! the trial build, and its link and details are well-formed.

// All test code: unwrap and expect are the failure mode.
#![allow(clippy::unwrap_used)]

use std::process::Command;

fn leoht(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_leoht"))
        .args(args)
        .env_remove("LEOHT_CACHE_DIR")
        .env_remove("RUST_LOG")
        .output()
        .unwrap()
}

#[cfg(feature = "trial")]
#[test]
fn feedback_prints_details_and_one_prefilled_link() {
    let cache = tempfile::tempdir().unwrap();
    let cache = cache.path().to_str().unwrap();
    let out = leoht(&["--json", "--cache-dir", cache, "trial", "feedback"]);
    assert_eq!(out.status.code(), Some(0));
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["schema_version"], 1);
    assert_eq!(doc["command"], "trial-feedback");
    let details = doc["details"].as_str().unwrap();
    assert!(details.contains(&format!("leoht: {}", env!("CARGO_PKG_VERSION"))));
    assert!(details.contains(&format!("platform: {}-", std::env::consts::OS)));
    assert!(
        details.contains(cache),
        "the cache folder is named: {details}"
    );
    let link = doc["link"].as_str().unwrap();
    assert!(link.starts_with(
        "https://github.com/spacefilm900/leoht/issues/new?template=trial.md&labels=trial&title="
    ));
    assert!(
        !link.contains(' ') && !link.contains('\n'),
        "fully percent-encoded"
    );
    assert!(
        link.contains("body=") && link.len() < 2000,
        "short enough for a browser: {}",
        link.len()
    );
    // Nothing was created in the cache folder just by asking for feedback.
    assert_eq!(std::fs::read_dir(cache).unwrap().count(), 0);
}

#[cfg(not(feature = "trial"))]
#[test]
fn the_normal_build_has_no_trial_command() {
    let out = leoht(&["trial", "feedback"]);
    assert_eq!(out.status.code(), Some(2), "usage error");
    let help = String::from_utf8(leoht(&["--help"]).stdout).unwrap();
    assert!(
        !help.lines().any(|l| l.trim_start().starts_with("trial ")),
        "{help}"
    );
}
