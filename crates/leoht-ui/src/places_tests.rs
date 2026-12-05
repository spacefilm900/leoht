use std::path::{Path, PathBuf};

use super::{Clues, Places, beside_app};

const EXE: &str = "/Users/k/Downloads/leoht-trial/Leoht.app/Contents/MacOS/leoht-ui";

#[test]
fn the_folder_beside_the_app_is_found_from_inside_the_bundle() {
    assert_eq!(
        beside_app(Path::new(EXE)),
        Some(PathBuf::from("/Users/k/Downloads/leoht-trial"))
    );
    assert_eq!(beside_app(Path::new("/usr/local/bin/leoht-ui")), None);
}

#[test]
fn the_trial_keeps_everything_beside_the_app() {
    let places = Places::find(&Clues {
        exe: Some(EXE.into()),
        home: Some("/Users/k".into()),
        trial: true,
        ..Clues::default()
    });
    let trial = Path::new("/Users/k/Downloads/leoht-trial");
    assert_eq!(
        places.data_dir.as_deref(),
        Some(trial.join("data").as_path())
    );
    assert_eq!(
        places.cache_dir.as_deref(),
        Some(trial.join("data/cache").as_path())
    );
    assert_eq!(
        places.samples_dir.as_deref(),
        Some(trial.join("samples").as_path())
    );
    assert_eq!(
        places.prefs_file(),
        Some(trial.join("data/preferences.json"))
    );
}

#[test]
fn a_normal_build_uses_the_usual_mac_place_and_has_no_samples() {
    let places = Places::find(&Clues {
        exe: Some(EXE.into()),
        home: Some("/Users/k".into()),
        trial: false,
        ..Clues::default()
    });
    assert_eq!(
        places.data_dir,
        Some(PathBuf::from("/Users/k/Library/Application Support/Leoht"))
    );
    assert_eq!(places.cache_dir, None);
    assert_eq!(places.samples_dir, None);
}

#[test]
fn environment_variables_win() {
    let places = Places::find(&Clues {
        data_env: Some("/d".into()),
        cache_env: Some("/c".into()),
        samples_env: Some("/s".into()),
        exe: Some(EXE.into()),
        trial: true,
        ..Clues::default()
    });
    assert_eq!(places.data_dir, Some("/d".into()));
    assert_eq!(places.cache_dir, Some("/c".into()));
    assert_eq!(places.samples_dir, Some("/s".into()));
}
