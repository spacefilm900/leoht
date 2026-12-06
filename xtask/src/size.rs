//! Source-file size policy (ADR-0003): small, focused files. Rust files, and the TypeScript of
//! the React front end (`.ts` and `.tsx`, LM-9), under the same limits; installed packages and
//! build output are skipped.

use std::fs;
use std::path::Path;

use anyhow::{Result, bail};

/// Above this many lines a file gets a warning: consider splitting it.
const SOFT_LIMIT: usize = 300;
/// Above this many lines the check fails: split the file.
const HARD_LIMIT: usize = 500;

/// File kinds checked.
const CHECKED: [&str; 3] = ["rs", "ts", "tsx"];
/// Folders never looked into: installed packages and build output.
const SKIPPED: [&str; 3] = ["node_modules", "dist", "target"];

/// Checks every source file of the kinds above under the workspace source roots.
pub fn check(workspace_root: &Path) -> Result<()> {
    let mut over_hard = Vec::new();
    for root in ["crates", "xtask", "tests"] {
        visit(&workspace_root.join(root), &mut over_hard)?;
    }
    if over_hard.is_empty() {
        println!("file sizes OK (soft limit {SOFT_LIMIT}, hard limit {HARD_LIMIT} lines)");
        Ok(())
    } else {
        bail!(
            "files over the {HARD_LIMIT}-line hard limit: {}",
            over_hard.join(", ")
        )
    }
}

fn visit(dir: &Path, over_hard: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if !path
                .file_name()
                .is_some_and(|n| SKIPPED.iter().any(|s| n == *s))
            {
                visit(&path, over_hard)?;
            }
        } else if path
            .extension()
            .is_some_and(|e| CHECKED.iter().any(|c| e == *c))
        {
            let lines = fs::read_to_string(&path)?.lines().count();
            if lines > HARD_LIMIT {
                over_hard.push(format!("{} ({lines})", path.display()));
            } else if lines > SOFT_LIMIT {
                eprintln!(
                    "warning: {} has {lines} lines (soft limit {SOFT_LIMIT})",
                    path.display()
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A workspace-shaped scratch folder with the three source roots.
    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for root in ["crates", "xtask", "tests"] {
            fs::create_dir_all(dir.path().join(root)).unwrap();
        }
        dir
    }

    fn write(dir: &tempfile::TempDir, rel: &str, lines: usize) {
        let path = dir.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x\n".repeat(lines)).unwrap();
    }

    #[test]
    fn five_hundred_lines_pass_and_five_hundred_and_one_fail_in_each_checked_kind() {
        for ext in ["rs", "ts", "tsx"] {
            let ok = workspace();
            write(&ok, &format!("crates/a/src/f.{ext}"), HARD_LIMIT);
            assert!(check(ok.path()).is_ok(), "{ext}: {HARD_LIMIT} lines");
            let bad = workspace();
            write(&bad, &format!("crates/a/src/f.{ext}"), HARD_LIMIT + 1);
            let err = check(bad.path()).unwrap_err().to_string();
            assert!(err.contains(&format!("f.{ext}")), "{ext}: {err}");
        }
    }

    #[test]
    fn other_kinds_of_file_are_not_counted() {
        let dir = workspace();
        write(&dir, "crates/a/web/styles.css", HARD_LIMIT + 100);
        write(&dir, "crates/a/web/data.json", HARD_LIMIT + 100);
        assert!(check(dir.path()).is_ok());
    }

    #[test]
    fn installed_packages_and_build_output_are_skipped_at_any_depth() {
        let dir = workspace();
        for skipped in SKIPPED {
            write(
                &dir,
                &format!("crates/a/web/{skipped}/pkg/big.ts"),
                HARD_LIMIT + 1,
            );
            write(&dir, &format!("crates/a/{skipped}/big.rs"), HARD_LIMIT + 1);
        }
        assert!(check(dir.path()).is_ok());
        write(&dir, "crates/a/web/src/real.tsx", HARD_LIMIT + 1);
        assert!(
            check(dir.path()).is_err(),
            "a real source file next to them still counts"
        );
    }
}
