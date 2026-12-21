use super::Library;
use crate::Settings;

fn saved(lib: &Library, settings: &Settings) -> kroma::anyhow::Result<()> {
    settings.save(&lib.db, &lib.store)
}

#[test]
fn saved_settings_come_back_unchanged() {
    let lib = Library::new();
    let settings = Settings {
        enabled: true,
        movies: true,
        viewers: "a,b".into(),
        days: 14,
        latest: 3,
        limit: 20,
        keep: "9,12".into(),
    };

    saved(&lib, &settings).unwrap();

    assert_eq!(Settings::load(&lib.store).unwrap(), settings);
}

#[test]
fn nothing_saved_reads_as_cleanup_off() {
    let lib = Library::new();

    let loaded = Settings::load(&lib.store).unwrap();

    assert!(!loaded.enabled && !loaded.movies);
    assert_eq!((loaded.days, loaded.limit), (7, 50));
}

#[test]
fn an_enabled_cleanup_needs_a_known_viewer() {
    let lib = Library::new();
    let settings = Settings {
        enabled: true,
        viewers: "a,unknown".into(),
        ..Default::default()
    };

    assert!(saved(&lib, &settings).is_err());
    assert!(Settings::load(&lib.store).unwrap() == Settings::default());
}

#[test]
fn cleanup_off_may_be_saved_without_viewers() {
    let lib = Library::new();

    assert!(saved(&lib, &Settings::default()).is_ok());
}

#[test]
fn out_of_range_values_and_bad_keep_ids_are_refused() {
    let lib = Library::new();
    for settings in [
        Settings { days: 0, ..Default::default() },
        Settings { limit: 501, ..Default::default() },
        Settings { latest: 101, ..Default::default() },
        Settings { keep: "9,x".into(), ..Default::default() },
    ] {
        assert!(saved(&lib, &settings).is_err(), "{settings:?}");
    }
}
