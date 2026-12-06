//! The colour check (CI and manual): with `LEOHT_COLOUR_DIR` set, the window also shows the
//! test pictures in that folder as they are, at `leoht://localhost/~colour/<name>`, so the web
//! engine's colour management can be compared with Preview's (gate 3). Only plain file names in
//! that one folder are served.

use camino::Utf8Path;

use crate::thumbs::{Reply, mime_of};

/// The address prefix of the colour check's pictures.
pub const PREFIX: &str = "/~colour/";

/// True for a name that can be served: a plain file name in the one folder, not hidden.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\']) && !name.starts_with('.')
}

/// The pictures in `dir` (PNG and JPEG) that `serve` will serve, by name, sorted.
#[must_use]
pub fn pictures(dir: &Utf8Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| {
                    plain(n)
                        && Utf8Path::new(n).extension().is_some_and(|e| {
                            ["png", "jpg", "jpeg"]
                                .iter()
                                .any(|ok| e.eq_ignore_ascii_case(ok))
                        })
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// The answer for `name` (percent-decoded) in `dir`.
#[must_use]
pub fn serve(dir: &Utf8Path, name: &str) -> Reply {
    if !plain(name) {
        return Reply::Bad;
    }
    std::fs::read(dir.join(name)).map_or(Reply::Bad, |bytes| Reply::Image {
        bytes,
        mime: mime_of(name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_in_the_folder_are_served() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("p3.png"), b"png").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"x").unwrap();
        std::fs::write(dir.path().join(".p3.png"), b"png").unwrap();
        let dir = Utf8Path::from_path(dir.path()).unwrap();
        assert_eq!(
            pictures(dir),
            ["p3.png"],
            "no hidden names, which serve refuses"
        );
        assert!(matches!(
            serve(dir, "p3.png"),
            Reply::Image {
                mime: "image/png",
                ..
            }
        ));
        assert_eq!(serve(dir, "../p3.png"), Reply::Bad);
        assert_eq!(serve(dir, ".hidden"), Reply::Bad);
        assert_eq!(serve(dir, "missing.png"), Reply::Bad);
    }
}
