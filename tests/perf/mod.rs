//! Budgets, baselines and reporting for the volume tests (FR-FND-07).

use std::fmt::Write as _;

use std::time::Duration;

use serde_json::{Value, json};

/// Regressions smaller than this many milliseconds are noise, whatever the ratio.
pub const NOISE_FLOOR_MS: f64 = 100.0;
/// A metric more than this fraction slower than its baseline fails (FR-FND-07), unless it is
/// no slower than the slowest of the runs the baseline was taken from (see [`check`]).
pub const MAX_REGRESSION: f64 = 0.25;

/// Repetitions for the quick measurements; the slowest is reported (a p95 stand-in).
pub const REPEATS: usize = 5;

/// Milliseconds as a float.
pub fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1_000.0
}

/// Raw timings from one library size (warm start and rescan: slowest of [`REPEATS`]).
pub struct Measured {
    pub cold: Duration,
    pub first: Option<Duration>,
    pub warm: f64,
    pub rescan: f64,
    pub ten: Duration,
    pub rebuild: Duration,
    pub thumbs: Duration,
}

impl Measured {
    pub fn metrics(&self, count: usize) -> Vec<Metric> {
        let b = budgets(count).map_or([None; 6], |b| b.map(Some));
        let m = |key, label, ms, budget_ms, enforced| Metric {
            key,
            label,
            ms,
            budget_ms,
            enforced,
        };
        vec![
            m(
                "cold_scan",
                "Cold scan (walk, stat, EXIF)",
                ms(self.cold),
                b[0],
                true,
            ),
            m(
                "first_500_visible",
                "First 500 photos visible to another reader",
                self.first.map_or(f64::INFINITY, ms),
                b[4],
                true,
            ),
            m(
                "warm_start",
                "Warm start: open + full listing",
                self.warm,
                b[1],
                true,
            ),
            m(
                "rescan_no_change",
                "Rescan, no changes",
                self.rescan,
                b[2],
                true,
            ),
            m(
                "rescan_10_changed",
                "Rescan after 10 changed files",
                ms(self.ten),
                None,
                false,
            ),
            m(
                "rebuild",
                "Rebuild (delete catalog + full scan)",
                ms(self.rebuild),
                b[3],
                true,
            ),
            m(
                "thumbnails",
                "Thumbnails, whole library (256 px)",
                ms(self.thumbs),
                b[5],
                false,
            ),
        ]
    }
}

/// One measured number.
#[derive(Debug, Clone)]
pub struct Metric {
    /// Stable key, used in baselines.
    pub key: &'static str,
    /// What it measures, for the report.
    pub label: &'static str,
    /// Measured milliseconds (for repeated measurements: the slowest run).
    pub ms: f64,
    /// FR-FND-07 budget in milliseconds, if one applies at this size.
    pub budget_ms: Option<f64>,
    /// Whether exceeding the budget fails the test (false = informational).
    pub enforced: bool,
}

/// FR-FND-07 budgets (milliseconds) for `count` photos: cold scan, warm start,
/// no-change rescan, rebuild (1.2x cold scan, FR-FND-02), first 500 listable
/// (FR-LIB-09, stated for 10k; the same 2 s is applied at 1k), thumbnails
/// (informational).
pub fn budgets(count: usize) -> Option<[f64; 6]> {
    match count {
        1_000 => Some([5_000.0, 1_000.0, 1_000.0, 6_000.0, 2_000.0, 60_000.0]),
        10_000 => Some([50_000.0, 1_500.0, 5_000.0, 60_000.0, 2_000.0, 600_000.0]),
        _ => None,
    }
}

/// Compares `metrics` with the recorded baseline for `platform` and `count`.
/// Returns the failures (budget or regression) as messages.
///
/// A metric regresses when it is more than [`MAX_REGRESSION`] and more than
/// [`NOISE_FLOOR_MS`] slower than the baseline (the median of several CI runs), **and** slower
/// than the slowest of those runs (`spread`, from `perf/baselines.json`). The last condition
/// exists because shared runners are noisy: the same code has taken 262 to 1 001 ms for a 1k
/// cold scan on macOS, so a median alone fails about every second good run.
pub fn check(metrics: &[Metric], baseline: Option<&Value>, spread: Option<&Value>) -> Vec<String> {
    let mut failures = Vec::new();
    for m in metrics {
        if let (true, Some(budget)) = (m.enforced, m.budget_ms)
            && m.ms > budget
        {
            failures.push(format!(
                "{}: {:.0} ms is over the {:.0} ms budget",
                m.key, m.ms, budget
            ));
        }
        let Some(base) = baseline.and_then(|b| b.get(m.key)).and_then(Value::as_f64) else {
            continue;
        };
        let slowest_seen = spread
            .and_then(|s| s.get(m.key))
            .and_then(|s| s.get("max"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        if m.ms > base * (1.0 + MAX_REGRESSION)
            && m.ms - base > NOISE_FLOOR_MS
            && m.ms > slowest_seen
        {
            failures.push(format!(
                "{}: {:.0} ms is more than {:.0}% slower than the baseline {:.0} ms \
                 (and slower than the slowest recorded run, {slowest_seen:.0} ms)",
                m.key,
                m.ms,
                MAX_REGRESSION * 100.0,
                base
            ));
        }
    }
    failures
}

/// The baseline for `platform` and `count` from `perf/baselines.json`, if any.
pub fn baseline(file: &Value, platform: &str, count: usize) -> Option<Value> {
    file.get("platforms")?
        .get(platform)?
        .get(count.to_string())
        .cloned()
}

/// The min/max of the runs behind the baseline for `platform` and `count`, if recorded.
pub fn spread(file: &Value, platform: &str, count: usize) -> Option<Value> {
    file.get("spread")?
        .get(platform)?
        .get(count.to_string())
        .cloned()
}

/// A Markdown table of the metrics (for logs and the CI job summary).
pub fn table(title: &str, metrics: &[Metric]) -> String {
    let mut out =
        format!("### {title}\n\n| Metric | Measured | Budget | Enforced |\n|---|---:|---:|---|\n");
    for m in metrics {
        let budget = m
            .budget_ms
            .map_or_else(|| "-".to_owned(), |b| format!("{b:.0} ms"));
        let enforced = if m.enforced { "yes" } else { "informational" };
        let _ = writeln!(
            out,
            "| {} | {:.0} ms | {budget} | {enforced} |",
            m.label, m.ms
        );
    }
    out
}

/// The machine-readable result document.
pub fn result_json(count: usize, extra: &Value, metrics: &[Metric]) -> Value {
    let values: serde_json::Map<String, Value> = metrics
        .iter()
        .map(|m| (m.key.to_owned(), json!((m.ms * 10.0).round() / 10.0)))
        .collect();
    json!({
        "count": count,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "cpus": std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
        "environment": extra,
        "metrics_ms": values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metric(ms: f64) -> Metric {
        Metric {
            key: "k",
            label: "k",
            ms,
            budget_ms: Some(1_000.0),
            enforced: true,
        }
    }

    #[test]
    fn regression_rule_has_a_noise_floor() {
        let base = json!({ "k": 100.0 });
        assert!(
            check(&[metric(190.0)], Some(&base), None).is_empty(),
            "90% slower but only 90 ms"
        );
        assert_eq!(check(&[metric(260.0)], Some(&base), None).len(), 1);
        assert_eq!(
            check(&[metric(1_500.0)], None, None).len(),
            1,
            "over budget"
        );
    }

    /// A metric with no budget, so only the regression rule applies.
    fn unbudgeted(ms: f64) -> Metric {
        Metric {
            budget_ms: None,
            ..metric(ms)
        }
    }

    /// The recorded baseline is 340 ms (median), the slowest run behind it 1 001 ms.
    fn recorded() -> (Value, Value) {
        (
            json!({"k": 340.0}),
            json!({"k": {"min": 155.0, "max": 1001.0, "samples": 7}}),
        )
    }

    #[test]
    fn a_run_inside_the_recorded_spread_is_not_a_regression() {
        let (base, spread) = recorded();
        // 2.8x the median and over both the 25% and the 100 ms limits, but no slower than a
        // run the baseline was built from.
        assert_eq!(
            check(&[unbudgeted(950.0)], Some(&base), Some(&spread)),
            Vec::<String>::new()
        );
        // Without the spread (an old-style baseline) the same run is flagged.
        assert_eq!(check(&[unbudgeted(950.0)], Some(&base), None).len(), 1);
    }

    #[test]
    fn a_run_slower_than_anything_recorded_is_a_regression() {
        let (base, spread) = recorded();
        let failures = check(&[unbudgeted(1_200.0)], Some(&base), Some(&spread));
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(failures[0].contains("slowest recorded run"));
    }

    #[test]
    fn small_differences_stay_noise_with_a_spread() {
        let (base, spread) = recorded();
        assert_eq!(
            check(&[unbudgeted(430.0)], Some(&base), Some(&spread)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn spread_is_looked_up_by_platform_and_size() {
        let file = json!({"spread": {"macos-15": {"1000": {"k": {"max": 5.0}}}}});
        assert!(spread(&file, "macos-15", 1000).is_some());
        assert!(spread(&file, "macos-15", 10_000).is_none());
        assert!(spread(&file, "ubuntu", 1000).is_none());
    }
}
