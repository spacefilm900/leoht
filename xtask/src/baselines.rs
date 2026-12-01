//! `cargo xtask record-baselines`: derives `perf/baselines.json` from the samples in
//! `perf/samples/` (FR-FND-07).
//!
//! One CI run of the `Volume` workflow is a single, noisy measurement: on shared runners the
//! same code has taken 262 to 514 ms for a 1k cold scan (and once 1 001 ms). A baseline taken
//! from one run therefore either fails good code or hides regressions. The recorded baseline
//! is the **median of at least five runs**, kept together with the raw runs it came from, so
//! anyone can check the arithmetic and a later PR can add runs and re-derive.
//!
//! Layout: `perf/samples/<platform>/<run id>.json`, one file per CI run, written by hand from
//! the run's `volume-<platform>` artifact (see `perf/README.md`). Nothing here talks to
//! GitHub. The unit test at the bottom fails when `baselines.json` is not what this code
//! derives from the samples, so the two cannot drift apart.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

/// Fewest runs a baseline may be derived from.
pub const MIN_SAMPLES: usize = 5;

/// Metric name -> value in milliseconds.
type Metrics = BTreeMap<String, f64>;
/// Library size -> metrics.
type BySize = BTreeMap<String, Metrics>;

/// One CI run's measurements.
struct Sample {
    run: String,
    by_size: BySize,
}

/// Rewrites `perf/baselines.json` from `perf/samples/`.
pub fn record(root: &Path) -> Result<()> {
    let document = derive(root)?;
    let path = root.join("perf/baselines.json");
    let mut text = serde_json::to_string_pretty(&document)?;
    text.push('\n');
    fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}

/// The baselines document the samples imply. `rule`, `method` and the source notes are kept
/// from the existing file (they are prose); the numbers and the run list are recomputed.
pub fn derive(root: &Path) -> Result<Value> {
    let path = root.join("perf/baselines.json");
    let existing: Value = serde_json::from_str(
        &fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?,
    )?;
    let mut platforms = Map::new();
    let mut spread = Map::new();
    let mut runs = Map::new();
    let samples_dir = root.join("perf/samples");
    let mut dirs: Vec<_> = fs::read_dir(&samples_dir)
        .with_context(|| format!("reading {}", samples_dir.display()))?
        .collect::<Result<_, _>>()?;
    dirs.sort_by_key(fs::DirEntry::file_name);
    for dir in dirs.into_iter().filter(|d| d.path().is_dir()) {
        let platform = dir.file_name().to_string_lossy().into_owned();
        let samples = read_samples(&dir.path())?;
        if samples.len() < MIN_SAMPLES {
            bail!(
                "{platform}: {} samples, but a baseline needs at least {MIN_SAMPLES}",
                samples.len()
            );
        }
        check_same_shape(&platform, &samples)?;
        let (medians, ranges) = summarise(&samples);
        platforms.insert(platform.clone(), medians);
        spread.insert(platform.clone(), ranges);
        runs.insert(
            platform,
            Value::Array(samples.iter().map(|s| json!(s.run)).collect()),
        );
    }
    let mut source = existing["source"].as_object().cloned().unwrap_or_default();
    source.remove("run");
    source.remove("commit");
    source.insert("runs".into(), Value::Object(runs));
    Ok(json!({
        "rule": existing["rule"],
        "method": existing["method"],
        "platforms": platforms,
        "spread": spread,
        "source": source,
    }))
}

/// Every sample must report the same library sizes and metrics as the first: a run that
/// leaves one out would silently turn a five-run median into a four-run one.
fn check_same_shape(platform: &str, samples: &[Sample]) -> Result<()> {
    let shape = |s: &Sample| -> Vec<(String, Vec<String>)> {
        s.by_size
            .iter()
            .map(|(size, m)| (size.clone(), m.keys().cloned().collect()))
            .collect()
    };
    let first = shape(&samples[0]);
    // Every size needs at least one metric: matching empty tables would otherwise pass the
    // comparison below and write an empty baseline.
    if first.is_empty() || first.iter().any(|(_, metrics)| metrics.is_empty()) {
        bail!("{platform}: {} has a size with no metrics", samples[0].run);
    }
    for sample in &samples[1..] {
        if shape(sample) != first {
            bail!(
                "{platform}: {} does not report the same sizes and metrics as {}",
                sample.run,
                samples[0].run
            );
        }
    }
    Ok(())
}

fn read_samples(dir: &Path) -> Result<Vec<Sample>> {
    let mut files: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    files.sort_by_key(fs::DirEntry::file_name);
    let mut samples = Vec::new();
    for file in files {
        let path = file.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let value: Value = serde_json::from_str(&fs::read_to_string(&path)?)
            .with_context(|| format!("parsing {}", path.display()))?;
        let run = value["run"]
            .as_str()
            .with_context(|| format!("{}: no \"run\" link", path.display()))?
            .to_owned();
        let mut by_size = BySize::new();
        for (size, metrics) in value["metrics_ms"].as_object().into_iter().flatten() {
            let table = by_size.entry(size.clone()).or_default();
            for (name, ms) in metrics.as_object().into_iter().flatten() {
                let ms = ms.as_f64().with_context(|| {
                    format!("{}: {size}/{name} is not a number", path.display())
                })?;
                table.insert(name.clone(), ms);
            }
        }
        samples.push(Sample { run, by_size });
    }
    Ok(samples)
}

/// Median and min/max/count per size and metric over `samples`.
fn summarise(samples: &[Sample]) -> (Value, Value) {
    let mut medians = Map::new();
    let mut ranges = Map::new();
    let sizes: Vec<&String> = samples[0].by_size.keys().collect();
    for size in sizes {
        let mut m = Map::new();
        let mut r = Map::new();
        for name in samples[0].by_size[size].keys() {
            let mut values: Vec<f64> = samples
                .iter()
                .filter_map(|s| s.by_size.get(size)?.get(name).copied())
                .collect();
            values.sort_by(f64::total_cmp);
            m.insert(name.clone(), json!(round1(median(&values))));
            r.insert(
                name.clone(),
                json!({
                    "min": round1(values[0]),
                    "max": round1(values[values.len() - 1]),
                    "samples": values.len(),
                }),
            );
        }
        medians.insert(size.clone(), Value::Object(m));
        ranges.insert(size.clone(), Value::Object(r));
    }
    (Value::Object(medians), Value::Object(ranges))
}

/// Median of sorted, non-empty values (the mean of the middle two when the count is even).
fn median(sorted: &[f64]) -> f64 {
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        f64::midpoint(sorted[mid - 1], sorted[mid])
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_odd_and_even_counts() {
        assert!((median(&[3.0]) - 3.0).abs() < f64::EPSILON);
        assert!((median(&[1.0, 5.0, 9.0]) - 5.0).abs() < f64::EPSILON);
        assert!((median(&[1.0, 2.0, 10.0, 20.0]) - 6.0).abs() < f64::EPSILON);
    }

    #[test]
    fn one_slow_run_does_not_move_the_median() {
        // Five runs, one of them 3x slower (the 1 001 ms cold scan seen on CI).
        let sample = |ms: f64| Sample {
            run: "r".into(),
            by_size: BySize::from([("1000".into(), Metrics::from([("cold_scan".into(), ms)]))]),
        };
        let samples: Vec<_> = [270.0, 262.0, 1001.0, 299.0, 342.0]
            .into_iter()
            .map(sample)
            .collect();
        let (medians, ranges) = summarise(&samples);
        assert_eq!(medians["1000"]["cold_scan"], json!(299.0));
        assert_eq!(ranges["1000"]["cold_scan"]["max"], json!(1001.0));
        assert_eq!(ranges["1000"]["cold_scan"]["samples"], json!(5));
    }

    #[test]
    fn fewer_than_five_samples_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("perf/samples/test-os")).unwrap();
        fs::write(
            root.join("perf/baselines.json"),
            r#"{"rule":"r","method":"m","source":{}}"#,
        )
        .unwrap();
        for i in 0..4 {
            let sample = r#"{"run":"x","metrics_ms":{"1000":{"cold_scan":1.0}}}"#;
            fs::write(root.join(format!("perf/samples/test-os/{i}.json")), sample).unwrap();
        }
        let err = derive(root).unwrap_err().to_string();
        assert!(err.contains("at least 5"), "{err}");
    }

    /// Runs `derive` over five samples of one fake platform whose `1000` metric table is
    /// `metrics(i)`, returning the error text (the derivation must fail).
    fn derive_from(metrics: impl Fn(usize) -> &'static str) -> String {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("perf/samples/test-os")).unwrap();
        fs::write(
            root.join("perf/baselines.json"),
            r#"{"rule":"r","method":"m","source":{}}"#,
        )
        .unwrap();
        for i in 0..5 {
            let sample = format!(
                r#"{{"run":"run-{i}","metrics_ms":{{"1000":{}}}}}"#,
                metrics(i)
            );
            fs::write(root.join(format!("perf/samples/test-os/{i}.json")), sample).unwrap();
        }
        derive(root).unwrap_err().to_string()
    }

    #[test]
    fn matching_empty_metric_tables_are_refused() {
        for empty in ["{}", "[]", "null"] {
            let err = derive_from(|_| empty);
            assert!(err.contains("no metrics"), "{empty}: {err}");
        }
    }

    #[test]
    fn a_sample_that_leaves_a_metric_out_is_refused() {
        // The last run forgot the cold scan.
        let err = derive_from(|i| {
            if i == 4 {
                r#"{"warm_start":1.0}"#
            } else {
                r#"{"cold_scan":1.0,"warm_start":1.0}"#
            }
        });
        assert!(
            err.contains("run-4") && err.contains("same sizes and metrics"),
            "{err}"
        );
    }

    /// The committed baselines are exactly what the committed samples give. Add a run to
    /// `perf/samples/`, run `cargo xtask record-baselines`, commit both.
    #[test]
    fn committed_baselines_are_derived_from_the_committed_samples() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let committed: Value =
            serde_json::from_str(&fs::read_to_string(root.join("perf/baselines.json")).unwrap())
                .unwrap();
        assert_eq!(
            derive(root).unwrap(),
            committed,
            "perf/baselines.json is out of date: run `cargo xtask record-baselines`"
        );
    }
}
