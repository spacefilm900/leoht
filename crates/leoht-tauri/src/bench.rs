//! The benchmark report (CI only): the web view measures what it saw (first thumbnail, frame
//! times while scrolling) and sends it; the Rust side adds what it measured (how long each
//! thumbnail request waited) and writes one JSON file.

use serde_json::{Value, json};

/// Summary of a list of numbers: count, median, 95th and 99th percentile, largest.
#[must_use]
pub fn summary(mut values: Vec<f64>) -> Value {
    if values.is_empty() {
        return json!({ "count": 0 });
    }
    values.sort_by(f64::total_cmp);
    let at = |q: f64| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "an index into a list far shorter than 2^52"
        )]
        let i = ((values.len() - 1) as f64 * q).round() as usize;
        values[i]
    };
    json!({
        "count": values.len(),
        "p50": at(0.5),
        "p95": at(0.95),
        "p99": at(0.99),
        "max": values[values.len() - 1],
    })
}

/// The web view's report with the Rust side's thumbnail latencies (milliseconds) added.
#[must_use]
pub fn complete(mut report: Value, latencies_us: &[u32]) -> Value {
    let ms = latencies_us
        .iter()
        .map(|&us| f64::from(us) / 1000.0)
        .collect();
    if let Value::Object(map) = &mut report {
        map.insert("thumbnailWaitMs".to_owned(), summary(ms));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_of_a_known_list() {
        let s = summary((1..=100).map(f64::from).collect());
        assert_eq!(s["count"], 100);
        assert_eq!(s["p50"], 51.0);
        assert_eq!(s["p95"], 95.0);
        assert_eq!(s["max"], 100.0);
        assert_eq!(summary(Vec::new())["count"], 0);
    }

    #[test]
    fn the_rust_side_adds_its_latencies() {
        let r = complete(json!({ "frames": 3 }), &[1000, 3000]);
        assert_eq!(r["frames"], 3);
        assert_eq!(r["thumbnailWaitMs"]["count"], 2);
        assert_eq!(r["thumbnailWaitMs"]["max"], 3.0);
    }
}
