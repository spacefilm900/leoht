#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use camino::Utf8PathBuf;
use leoht_ui_model::Str;

use super::{Baseline, Details, Facts, report};
use crate::folder_check;
use crate::session::Scan;

fn utf8(dir: &tempfile::TempDir) -> Utf8PathBuf {
    Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).unwrap()
}

fn facts(data: &Utf8PathBuf, root: &Utf8PathBuf, baseline: Option<Arc<Baseline>>) -> Facts {
    Facts {
        data_dir: Some(data.clone().into_std_path_buf()),
        root: Some(root.clone()),
        baseline,
        folder_name: "Trip".to_owned(),
        scan: Some(Scan::Done {
            photos: 1,
            damaged: 0,
        }),
        scale: 1.0,
    }
}

#[test]
fn a_report_without_a_folder_says_it_was_not_checked() {
    let text = report(&Facts {
        data_dir: None,
        root: None,
        baseline: None,
        folder_name: String::new(),
        scan: None,
        scale: 2.0,
    });
    assert!(text.contains(Str::TrialCheckNotYet.text()), "{text}");
    assert!(text.starts_with(Str::TrialLineHeading.text()));
}

#[test]
fn a_report_on_an_untouched_folder_says_unchanged() {
    let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (photos, data) = (utf8(&p), utf8(&d));
    std::fs::write(photos.join("a.jpg"), b"a").unwrap();
    folder_check::keep_first(&data, &photos).unwrap();
    let text = report(&facts(&data, &photos, None));
    assert!(text.contains(Str::TrialCheckUnchanged.text()), "{text}");
}

#[test]
fn a_report_asked_for_early_waits_for_the_first_record() {
    let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (photos, data) = (utf8(&p), utf8(&d));
    std::fs::write(photos.join("a.jpg"), b"a").unwrap();
    let baseline = Arc::new(Baseline::default());
    let worker = Arc::clone(&baseline);
    let (wd, wp) = (data.clone(), photos.clone());
    let late = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        worker.finish(folder_check::keep_first(&wd, &wp).is_ok());
    });
    let text = report(&facts(&data, &photos, Some(baseline)));
    late.join().unwrap();
    assert!(text.contains(Str::TrialCheckUnchanged.text()), "{text}");
}

#[test]
fn a_first_record_that_failed_is_reported_as_a_failed_check() {
    let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let baseline = Arc::new(Baseline::default());
    baseline.finish(false);
    let text = report(&facts(&utf8(&d), &utf8(&p), Some(baseline)));
    assert!(text.contains(Str::TrialCheckFailed.text()), "{text}");
    assert!(!text.contains(Str::TrialCheckNotYet.text()), "{text}");
}

#[test]
fn a_report_that_can_no_longer_come_shows_a_failure() {
    let (done, waiting) = channel::<(String, bool)>();
    let mut details = Details {
        waiting: Some(waiting),
        open: true,
        ..Details::default()
    };
    details.poll();
    assert!(
        details.waiting.is_some(),
        "an empty, connected channel is still working"
    );
    assert!(!details.failed);
    drop(done);
    details.poll();
    assert!(details.waiting.is_none());
    assert!(details.failed);
    assert!(details.text.is_none());
}

#[test]
fn an_open_folder_without_a_working_folder_is_a_failed_check() {
    let p = tempfile::tempdir().unwrap();
    let mut f = facts(&utf8(&p), &utf8(&p), None);
    f.data_dir = None;
    let text = report(&f);
    assert!(text.contains(Str::TrialCheckFailed.text()), "{text}");
}

#[test]
fn a_folder_holding_the_working_folder_says_why_it_was_not_checked() {
    let t = tempfile::tempdir().unwrap();
    let trial = utf8(&t);
    let data = trial.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let baseline = Arc::new(Baseline::default());
    baseline.finish(false);
    let text = report(&facts(&data, &trial, Some(baseline)));
    assert!(text.contains(Str::TrialCheckOverlaps.text()), "{text}");
}

#[test]
fn a_clean_scan_has_no_damage_line_and_one_photo_is_singular() {
    let mut f = Facts {
        data_dir: None,
        root: None,
        baseline: None,
        folder_name: String::new(),
        scan: Some(Scan::Done {
            photos: 1,
            damaged: 0,
        }),
        scale: 1.0,
    };
    let text = report(&f);
    assert!(!text.contains(Str::ScanDamagedStatus.text()), "{text}");
    assert!(text.contains(Str::ScanDoneOneStatus.text()), "{text}");
    f.scan = Some(Scan::Done {
        photos: 3,
        damaged: 2,
    });
    assert!(report(&f).contains(Str::ScanDamagedStatus.text()));
    f.scan = Some(Scan::Running { found: 1 });
    assert!(report(&f).contains(Str::ScanRunningOneStatus.text()));
}
