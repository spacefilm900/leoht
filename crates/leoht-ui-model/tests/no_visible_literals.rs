//! FR-FND-12: all user-visible text lives in the string table. This test reads the model's own
//! source and fails on a string literal that looks like text a person would read (letters and a
//! space) anywhere outside `strings.rs` and the test files. The same scan covers the front
//! end (`leoht-ui`), except its Phase 2.0 spike scenes and the command-line messages.
//!
//! It is a heuristic, on purpose simple: a sentence in a literal is flagged, a one-word
//! identifier or a format code is not. A false alarm is fixed by moving the text into the table.

// A test reads files and may stop on any failure to do so.
#![allow(clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};

/// The string literals in one line of Rust: text between double quotes, skipping `'"'` and
/// escaped quotes. Raw strings are not used in the model.
fn literals(line: &str) -> Vec<String> {
    let line = line.replace("'\"'", "''");
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match (&mut current, c) {
            (Some(text), '\\') => {
                text.push(chars.next().unwrap_or(' '));
            }
            (Some(_), '"') => out.extend(current.take()),
            (Some(text), c) => text.push(c),
            (None, '"') => current = Some(String::new()),
            (None, _) => {}
        }
    }
    out
}

/// True if a literal reads like words for a person.
fn looks_like_visible_text(literal: &str) -> bool {
    literal.contains(' ') && literal.chars().any(char::is_alphabetic)
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("source folder is readable") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Offending `file:line: literal` entries in `source`.
fn offenders(file: &str, source: &str) -> Vec<String> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            let t = line.trim_start();
            // Comments and attributes (whose `reason = "..."` is for programmers, and which
            // rustfmt may move to a line of its own) are not screen text.
            !t.starts_with("//")
                && !t.starts_with("#[")
                && !t.starts_with("#![")
                && !t.starts_with("reason =")
                // A path or other machine text that happens to contain a space, marked as such.
                && !line.trim_end().ends_with("// not screen text")
        })
        .flat_map(|(n, line)| {
            literals(line)
                .into_iter()
                .filter(|l| looks_like_visible_text(l))
                .map(move |l| format!("{file}:{}: {l:?}", n + 1))
        })
        .collect()
}

#[test]
fn the_model_has_no_visible_text_outside_the_string_table() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(files.len() > 5, "the scan found the source files");
    let mut found = Vec::new();
    for file in files {
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name == "strings.rs" || name.ends_with("_tests.rs") {
            continue;
        }
        let text = fs::read_to_string(&file).expect("source file is readable");
        found.extend(offenders(name, &text));
    }
    assert!(
        found.is_empty(),
        "visible text outside strings.rs: {found:#?}"
    );
}

#[test]
fn the_front_end_has_no_visible_text_outside_the_string_table() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../leoht-ui/src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(files.len() > 5, "the scan found the front end's files");
    // Spike scenes (demo, window test) are not the app's screens; main.rs prints to a terminal.
    let skipped = ["demo.rs", "window_test.rs", "main.rs"];
    let mut found = Vec::new();
    for file in files {
        let name = file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if skipped.contains(&name) || name.ends_with("_tests.rs") {
            continue;
        }
        let text = fs::read_to_string(&file).expect("source file is readable");
        found.extend(offenders(name, &text));
    }
    assert!(
        found.is_empty(),
        "visible text outside strings.rs: {found:#?}"
    );
}

#[test]
fn the_scan_itself_flags_sentences_and_ignores_code_like_literals() {
    let flagged = offenders(
        "x.rs",
        "let a = \"Open the folder\";\nlet b = Button::new(\"Save as…\");",
    );
    assert_eq!(flagged.len(), 2, "{flagged:?}");
    let fine = offenders(
        "x.rs",
        "let a = \"IMG_0001.jpg\";\n// \"a comment with words\"\n#[allow(x, reason = \"some words\")]\nlet p = \"Application Support\"; // not screen text\nlet c = '\"'; let d = \"{count}\";",
    );
    assert!(fine.is_empty(), "{fine:?}");
}
