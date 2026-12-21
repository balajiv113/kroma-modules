use super::{write_copy, Library};
use crate::{clean, media, Settings};
use kroma::host::LibraryFolders;

#[test]
fn a_movies_library_loses_only_the_eligible_episode() {
    let mut lib = Library::new();
    let movie = lib.dir.join("Film.mkv");
    write_copy(&movie, 1_766_188_800);
    lib.db
        .execute_batch(
            "UPDATE items SET library='shared';
        INSERT INTO items VALUES ('film','movie','shared',NULL,NULL,NULL,NULL,NULL,'2025-12-20');
        INSERT INTO watched VALUES ('a','film','2026-01-01');",
        )
        .unwrap();
    lib.db
        .execute(
            "INSERT INTO files VALUES ('film',?1,5,1766188800)",
            [movie.to_str()],
        )
        .unwrap();
    let roots = media::library_roots(vec![LibraryFolders {
        id: "shared".into(),
        kind: "movies".into(),
        name: "Movies".into(),
        folders: vec![lib.dir.to_string_lossy().into_owned()],
    }]);
    let settings = Settings {
        enabled: true,
        viewers: "a".into(),
        days: 1,
        latest: 0,
        ..Default::default()
    };

    let summary = clean(
        &mut lib.db,
        &lib.store,
        &roots,
        &settings,
        1_800_000_000_000,
    )
    .unwrap();

    assert_eq!(summary.removed, 1, "{:?}", summary.skipped);
    assert!(!lib.exists());
    assert!(movie.exists());
}
