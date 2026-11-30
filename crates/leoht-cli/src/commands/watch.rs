//! `leoht watch`: scan, then keep the catalog current as the folder changes.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Result;
use camino::Utf8Path;
use leoht_library::{ScanSummary, WatchEvent, WatchOptions};
use serde_json::json;

use crate::exit::{self, Exit};
use crate::output::Output;

/// What the user asked for.
pub struct Settings {
    pub for_secs: Option<u64>,
    pub poll: bool,
    pub interval_secs: u64,
}

pub fn run(
    out: &Output,
    root: &Utf8Path,
    cache: Option<&Utf8Path>,
    settings: &Settings,
) -> Result<Exit> {
    let mut lib = super::open(root, cache)?;
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(secs) = settings.for_secs {
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            stop.store(true, Ordering::Relaxed);
        });
    }
    let options = WatchOptions {
        use_events: !settings.poll,
        reconcile_every: Some(Duration::from_secs(settings.interval_secs)),
        ..WatchOptions::default()
    };
    lib.watch(&options, &stop, |event| report(out, &event))?;
    Ok(exit::OK)
}

fn report(out: &Output, event: &WatchEvent) {
    let (name, summary) = match event {
        WatchEvent::Initial(s) => ("initial_scan", Some(s)),
        WatchEvent::Changed(s) => ("changes", Some(s)),
        WatchEvent::Reconciled(s) => ("reconcile", Some(s)),
        WatchEvent::Problem(_) => ("problem", None),
    };
    let mut body = json!({ "event": name });
    let human = match (event, summary) {
        (WatchEvent::Problem(message), _) => {
            body["message"] = json!(message);
            format!("watcher problem: {message} (rescanning)")
        }
        (_, Some(s)) => {
            body["summary"] = super::scan::summary_json(s);
            describe(event, s)
        }
        _ => String::new(),
    };
    out.line("watch", body, &human);
}

fn describe(event: &WatchEvent, s: &ScanSummary) -> String {
    match event {
        WatchEvent::Initial(_) => format!(
            "watching: {} photos ({} new, {} changed, {} removed); press Ctrl-C to stop",
            s.found, s.added, s.updated, s.removed
        ),
        WatchEvent::Reconciled(_) => format!(
            "rescan: {} new, {} changed, {} removed",
            s.added, s.updated, s.removed
        ),
        _ => format!(
            "change: {} new, {} changed, {} removed",
            s.added, s.updated, s.removed
        ),
    }
}
