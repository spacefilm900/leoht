//! `leoht trial feedback` (only in the trial build, feature `trial`): prints the
//! version and environment details a trial note needs, and one link that opens a
//! pre-filled feedback issue (requirement T7 in `docs/process/phase-gates.md`).
//!
//! Nothing is sent: Leoht never uses the network. The link is only printed; the
//! person opens it (or pastes the details) themselves.

use std::fmt::Write as _;
use std::process::Command;

use camino::Utf8Path;
use serde_json::json;

use crate::exit::{self, Exit};
use crate::output::Output;

/// Where trial feedback goes (a new issue with the trial template).
const ISSUE_URL: &str = "https://github.com/spacefilm900/leoht/issues/new";

pub fn feedback(out: &Output, cache_dir: Option<&Utf8Path>) -> Exit {
    let details = details(cache_dir);
    let title = "Trial feedback: Gt-LIB command-line trial";
    let body = format!(
        "**Verdict:** <!-- accepted / changes requested -->\n\n\
         **What I tried and what happened:**\n\n\n\
         **Anything slow, confusing, ugly or missing?**\n\n\n\
         **Environment (filled in by `leoht trial feedback`):**\n```\n{details}```\n"
    );
    let link = format!(
        "{ISSUE_URL}?template=trial.md&labels=trial&title={}&body={}",
        encode(title),
        encode(&body)
    );
    out.result(
        "trial-feedback",
        json!({ "details": details, "link": link }),
        || {
            format!(
                "Environment details (included in the link below):\n\n{details}\n\
                 Give feedback (one step): open this link in your browser\n\n{link}\n"
            )
        },
    );
    exit::OK
}

/// Version, build, platform and cache location as plain `key: value` lines.
fn details(cache_dir: Option<&Utf8Path>) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "leoht: {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(
        text,
        "build: {}",
        option_env!("LEOHT_BUILD_ID").unwrap_or("local build")
    );
    let _ = writeln!(
        text,
        "platform: {}-{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    if let Some(version) = macos_version() {
        let _ = writeln!(text, "macOS: {version}");
    }
    let cache = leoht_library::cache::cache_root(cache_dir);
    let _ = writeln!(
        text,
        "cache folder: {}",
        cache.as_ref().map_or("(none)", |c| c.as_str())
    );
    let _ = writeln!(text, "network: none (Leoht makes no network connections)");
    text
}

/// The macOS version from `sw_vers` (a local system tool), `None` elsewhere.
fn macos_version() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let output = Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()?;
    let version = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (!version.is_empty()).then_some(version)
}

/// Percent-encodes `text` for a URL query value (RFC 3986 unreserved kept).
fn encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn encodes_reserved_characters_and_non_ascii() {
        assert_eq!(encode("a b&c=d\n"), "a%20b%26c%3Dd%0A");
        assert_eq!(encode("é"), "%C3%A9");
        assert_eq!(encode("safe-._~09AZaz"), "safe-._~09AZaz");
    }
}
