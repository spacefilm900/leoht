//! What the app was asked to do at start: a folder to open, a folder in it to select, and the
//! benchmark mode used by CI. Read once from the command line and environment, as plain data.

use camino::Utf8PathBuf;
use serde::Serialize;

/// The start-up request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartOptions {
    /// A folder to open straight away (`leoht-tauri <folder>` or `LEOHT_OPEN`).
    pub open: Option<String>,
    /// The folder inside it to select first (`LEOHT_SELECT`, library-relative).
    pub select: Option<String>,
    /// Where working files go (`LEOHT_CACHE_DIR`); `None` lets the backend choose.
    pub cache_dir: Option<String>,
    /// Benchmark mode: write the report here and quit (`LEOHT_BENCH_OUT`).
    pub bench_out: Option<Utf8PathBuf>,
    /// Benchmark: seconds of scrolling (`LEOHT_BENCH_SCROLL_SECONDS`, default 20).
    pub bench_scroll_seconds: u32,
    /// Colour check: the folder of test pictures to show as they are (`LEOHT_COLOUR_DIR`).
    pub colour_dir: Option<Utf8PathBuf>,
    /// Colour check: where the web view's pixel readings are written (`LEOHT_COLOUR_OUT`).
    pub colour_out: Option<Utf8PathBuf>,
    /// Process start, milliseconds since the Unix epoch.
    pub started_ms: u64,
}

/// What the web view is told when it is ready.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartInfo {
    /// True in benchmark mode: the web view runs the scripted scroll and reports.
    pub bench: bool,
    /// Benchmark: seconds of scrolling.
    pub bench_scroll_seconds: u32,
    /// Process start, milliseconds since the Unix epoch (the web view's clock is the same).
    pub started_ms: u64,
    /// `macos`, `windows` or `linux`.
    pub platform: &'static str,
    /// Colour check: the test pictures to show (empty when off).
    pub colour: Vec<String>,
    /// Words from the model's string table.
    pub strings: std::collections::BTreeMap<&'static str, &'static str>,
}

impl StartOptions {
    /// Reads the options from `args` (without the program name) and `env`.
    #[must_use]
    pub fn from(
        args: impl IntoIterator<Item = String>,
        env: impl Fn(&str) -> Option<String>,
        started_ms: u64,
    ) -> Self {
        let env = |name: &str| env(name).filter(|v| !v.is_empty());
        let open = args
            .into_iter()
            .find(|a| !a.starts_with('-'))
            .or_else(|| env("LEOHT_OPEN"));
        Self {
            open,
            select: env("LEOHT_SELECT"),
            cache_dir: env("LEOHT_CACHE_DIR"),
            bench_out: env("LEOHT_BENCH_OUT").map(Utf8PathBuf::from),
            bench_scroll_seconds: env("LEOHT_BENCH_SCROLL_SECONDS")
                .and_then(|s| s.parse().ok())
                .unwrap_or(20),
            colour_dir: env("LEOHT_COLOUR_DIR").map(Utf8PathBuf::from),
            colour_out: env("LEOHT_COLOUR_OUT").map(Utf8PathBuf::from),
            started_ms,
        }
    }

    /// What the web view is told.
    #[must_use]
    pub fn info(&self) -> StartInfo {
        StartInfo {
            bench: self.bench_out.is_some(),
            bench_scroll_seconds: self.bench_scroll_seconds,
            started_ms: self.started_ms,
            platform: platform(),
            colour: self
                .colour_dir
                .as_deref()
                .map(crate::colour::pictures)
                .unwrap_or_default(),
            strings: crate::dto::strings(),
        }
    }
}

const fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "linux"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_on_the_command_line_wins_over_the_environment() {
        let o = StartOptions::from(
            ["--x".to_owned(), "/photos".to_owned()],
            |n| (n == "LEOHT_OPEN").then(|| "/other".to_owned()),
            5,
        );
        assert_eq!(o.open.as_deref(), Some("/photos"));
        assert_eq!(o.started_ms, 5);
        assert!(!o.info().bench);
    }

    #[test]
    fn the_benchmark_is_switched_on_by_its_output_file() {
        let o = StartOptions::from(
            [],
            |n| match n {
                "LEOHT_BENCH_OUT" => Some("/tmp/out.json".to_owned()),
                "LEOHT_BENCH_SCROLL_SECONDS" => Some("7".to_owned()),
                "LEOHT_SELECT" => Some(String::new()),
                _ => None,
            },
            0,
        );
        assert!(o.info().bench);
        assert_eq!(o.bench_scroll_seconds, 7);
        assert_eq!(o.select, None, "an empty value counts as unset");
    }
}
