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

/// True for a line that holds no screen text: a comment, an attribute (whose
/// `reason = "..."` is for programmers, and which rustfmt may move to a line of its own), or
/// a path or other machine text that happens to contain a space, marked `// not screen text`.
fn is_code_note(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("//")
        || t.starts_with("#[")
        || t.starts_with("#![")
        || t.starts_with("reason =")
        || line.trim_end().ends_with("// not screen text")
}

/// The string literals in Rust source with the line each starts on: text between double
/// quotes, skipping `'"'` and escaped quotes. A literal may run over several lines; the scan
/// keeps its place across them. Raw strings are not used in the model.
fn literals(source: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (n, raw) in source.lines().enumerate() {
        if current.is_none() && is_code_note(raw) {
            continue;
        }
        let line = raw.replace("'\"'", "''");
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match (&mut current, c) {
                (Some((_, text)), '\\') => text.extend(chars.next()),
                (Some(_), '"') => out.extend(current.take()),
                (Some((_, text)), c) => text.push(c),
                (None, '"') => current = Some((n, String::new())),
                (None, _) => {}
            }
        }
        if let Some((_, text)) = &mut current {
            text.push('\n');
        }
    }
    out
}

/// True if a literal reads like words for a person.
fn looks_like_visible_text(literal: &str) -> bool {
    literal.contains(char::is_whitespace) && literal.chars().any(char::is_alphabetic)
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
    literals(source)
        .into_iter()
        .filter(|(_, l)| looks_like_visible_text(l))
        .map(|(n, l)| format!("{file}:{}: {l:?}", n + 1))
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
    // A literal may run over several lines; it is still one sentence.
    let multiline = offenders("x.rs", "let caption = \"Open the\nfolder\";\nlet b = 1;");
    assert_eq!(multiline.len(), 1, "{multiline:?}");
    let fine = offenders(
        "x.rs",
        "let a = \"IMG_0001.jpg\";\n// \"a comment with words\"\n#[allow(x, reason = \"some words\")]\nlet p = \"Application Support\"; // not screen text\nlet c = '\"'; let d = \"{count}\";",
    );
    assert!(fine.is_empty(), "{fine:?}");
}
