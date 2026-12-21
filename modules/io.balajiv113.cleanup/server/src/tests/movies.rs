use super::{write_copy, Library};
use crate::{clean, history, Summary};
use serde_json::{json, Value};

fn library() -> Library {
    let lib = Library::new();
    let file = lib.dir.join("Film.mkv");
    write_copy(&file, 1_766_188_800);
    lib.db.execute_batch("INSERT INTO items VALUES ('film','movie','shows',NULL,NULL,NULL,NULL,NULL,'2025-12-20');
        INSERT INTO watched VALUES ('a','film','2026-01-01'),('b','film','2026-01-02');
        INSERT INTO metadata_core VALUES ('item','film',9);
        INSERT INTO monitored VALUES ('movie',9,'{}');
        INSERT INTO wanted VALUES ('movie',NULL,'movie',9,'tt123','Film',2025,NULL,NULL,NULL,'available',NULL,1);").unwrap();
    lib.db
        .execute(
            "INSERT INTO files VALUES ('film',?1,5,1766188800)",
            [file.to_str()],
        )
        .unwrap();
    lib
}

fn run(lib: &mut Library, options: Value) -> Summary {
    let roots = vec![("shows".into(), lib.dir.clone())];
    let mut settings = json!({"viewers":"a,b","latest":0});
    for (key, value) in options.as_object().unwrap() {
        settings[key] = value.clone();
    }
    clean(
        &mut lib.db,
        &lib.store,
        &roots,
        &serde_json::from_value(settings).unwrap(),
        1_780_000_000_000,
    )
    .unwrap()
}

#[test]
fn movies_are_opt_in_and_use_their_own_protection_and_retention() {
    let mut lib = library();

    let episodes = run(&mut lib, json!({"enabled":true}));
    let kept = run(&mut lib, json!({"movies":true,"keepMovies":"9"}));
    let recent = run(&mut lib, json!({"movies":true,"movieDays":365}));

    assert_eq!((episodes.removed, kept.removed, recent.removed), (1, 0, 0));
    assert!(lib.dir.join("Film.mkv").exists());
}

#[test]
fn movie_only_cleanup_and_restore_leave_the_same_numbered_show_alone() {
    let mut lib = library();

    let summary = run(&mut lib, json!({"movies":true,"keep":"9"}));
    lib.db
        .execute("UPDATE items SET absent_since=1 WHERE id='film'", [])
        .unwrap();
    let queued = history::requeue(&mut lib.db, &lib.store, 1).unwrap();

    assert_eq!(summary.removed, 1);
    assert!(!lib.dir.join("Film.mkv").exists());
    assert!(lib.exists());
    assert!(queued);
    assert!(lib.db.query_row("SELECT status='wanted' AND kind='movie' AND season IS NULL AND episode IS NULL AND air_date IS NULL FROM wanted WHERE id='movie'",[],|r|r.get::<_,bool>(0)).unwrap());
}

#[test]
fn the_daily_budget_is_shared_and_episodes_go_first() {
    let mut lib = library();

    let summary = run(&mut lib, json!({"enabled":true,"movies":true,"limit":1}));
    let next = run(&mut lib, json!({"movies":true,"limit":1}));

    assert_eq!((summary.removed, next.removed), (1, 0));
    assert!(!lib.exists());
    assert!(lib.dir.join("Film.mkv").exists());
}

#[test]
fn upgrading_keeps_existing_episode_history_restorable() {
    let store = rusqlite::Connection::open_in_memory().unwrap();
    store
        .execute_batch(include_str!("../../../migrations/0001_history.sql"))
        .unwrap();
    store.execute("INSERT INTO history(item,wanted_id,tmdb_id,title,season,episode,air_date,removed_at,state) VALUES ('old','old',9,'Show',1,1,'2025-01-01',1000,'removed')",[]).unwrap();
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../fixture.sql")).unwrap();

    store
        .execute_batch(include_str!("../../../migrations/0002_movies.sql"))
        .unwrap();
    let restored = history::requeue(&mut db, &store, 1).unwrap();

    assert!(restored);
    assert!(db
        .query_row(
            "SELECT kind='episode' AND season=1 AND episode=1 FROM wanted WHERE id='old'",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap());
}

#[test]
fn a_movie_needs_a_single_copy_and_completed_watches_for_all_viewers() {
    for sql in [
        "DELETE FROM watched WHERE user_id='b'",
        "INSERT INTO files VALUES ('film','other',5,1)",
        "UPDATE wanted SET status='grabbed'",
        "UPDATE watched SET watched_at=datetime(1799999999,'unixepoch')",
        "INSERT INTO progress VALUES('film','a','2026-05-01')",
        "DELETE FROM monitored WHERE kind='movie'",
        "UPDATE items SET kind='video' WHERE id='film'",
    ] {
        let mut lib = library();
        lib.db.execute_batch(sql).unwrap();

        let summary = run(&mut lib, json!({"movies":true}));

        assert_eq!(summary.removed, 0, "{sql}");
        assert!(lib.dir.join("Film.mkv").exists());
    }
}
