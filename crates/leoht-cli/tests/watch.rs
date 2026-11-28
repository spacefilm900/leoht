//! `leoht watch` contract: JSON Lines events, a change reaching the catalog
//! within 5 seconds, `--poll`, and the originals left untouched.

// All test code: unwrap and expect are the failure mode.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use camino::Utf8PathBuf;
use leoht_testkit::corpus::write_metadata_corpus;
use serde_json::Value;

struct Watch {
    child: Child,
    lines: Receiver<String>,
}

impl Watch {
    fn start(root: &Utf8PathBuf, cache: &str, extra: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_leoht"))
            .args(["--json", "--cache-dir", cache, "watch"])
            .args(extra)
            .arg(root.as_str())
            .env_remove("LEOHT_CACHE_DIR")
            .env_remove("RUST_LOG")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (tx, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, lines }
    }

    /// The next JSON line within `wait`, which must have `event == name`.
    fn expect(&self, name: &str, wait: Duration) -> Value {
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let line = self
                .lines
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("no `{name}` line within {wait:?}"));
            let doc: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(doc["schema_version"], 1, "{line}");
            assert_eq!(doc["command"], "watch", "{line}");
            if doc["event"] == name {
                return doc;
            }
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn setup() -> (tempfile::TempDir, tempfile::TempDir, Utf8PathBuf, String) {
    let (lib, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = Utf8PathBuf::from_path_buf(lib.path().canonicalize().unwrap()).unwrap();
    write_metadata_corpus(&root).unwrap();
    let cache_path = cache.path().to_str().unwrap().to_owned();
    (lib, cache, root, cache_path)
}

fn first_jpeg(root: &Utf8PathBuf) -> Utf8PathBuf {
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = Utf8PathBuf::from_path_buf(entry.unwrap().path()).unwrap();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension() == Some("jpg") {
                return path;
            }
        }
    }
    panic!("no jpg in the corpus");
}

#[test]
fn a_new_photo_is_reported_within_5_seconds_and_listed() {
    let (_lib, _cache, root, cache) = setup();
    let watch = Watch::start(&root, &cache, &[]);
    let initial = watch.expect("initial_scan", Duration::from_secs(60));
    assert!(
        initial["summary"]["found"].as_u64().unwrap() > 5,
        "{initial}"
    );

    let before = fs::read(first_jpeg(&root)).unwrap();
    fs::write(root.join("arrived.jpg"), &before).unwrap();
    let change = watch.expect("changes", Duration::from_secs(5));
    assert_eq!(change["summary"]["added"], 1, "{change}");

    let list = Command::new(env!("CARGO_BIN_EXE_leoht"))
        .args(["--json", "--cache-dir", &cache, "list"])
        .arg(root.as_str())
        .output()
        .unwrap();
    assert!(
        String::from_utf8(list.stdout)
            .unwrap()
            .contains("arrived.jpg")
    );
}

#[test]
fn poll_mode_finds_changes_with_the_rescan_interval() {
    let (_lib, _cache, root, cache) = setup();
    let watch = Watch::start(&root, &cache, &["--poll", "--interval", "1"]);
    watch.expect("initial_scan", Duration::from_secs(60));
    let bytes = fs::read(first_jpeg(&root)).unwrap();
    fs::write(root.join("polled.jpg"), bytes).unwrap();
    // One deadline: a reconcile that ran before the file was written finds nothing and is skipped.
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let rescan = watch.expect("reconcile", left);
        if rescan["summary"]["added"] == 1 {
            break;
        }
    }
}

#[test]
fn for_stops_the_watch_with_exit_code_0() {
    let (_lib, _cache, root, cache) = setup();
    let mut watch = Watch::start(&root, &cache, &["--for", "1"]);
    watch.expect("initial_scan", Duration::from_secs(60));
    let status = watch.child.wait().unwrap();
    assert_eq!(status.code(), Some(0));
}

#[test]
fn watching_leaves_the_library_untouched() {
    let (_lib, _cache, root, cache) = setup();
    let snapshot = |root: &Utf8PathBuf| {
        let mut files = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let path = Utf8PathBuf::from_path_buf(entry.unwrap().path()).unwrap();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    let meta = fs::metadata(&path).unwrap();
                    files.push((
                        path.clone(),
                        fs::read(&path).unwrap(),
                        meta.modified().unwrap(),
                    ));
                }
            }
        }
        files.sort();
        files
    };
    let before = snapshot(&root);
    let mut watch = Watch::start(&root, &cache, &["--for", "2"]);
    watch.expect("initial_scan", Duration::from_secs(60));
    assert!(watch.child.wait().unwrap().success());
    assert_eq!(snapshot(&root), before);
}
