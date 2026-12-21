use rusqlite::{params, Connection};
use std::fs;

struct Library {
    db: Connection,
    store: Connection,
    dir: std::path::PathBuf,
}

impl Drop for Library {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Library {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "cleanup-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        let db = Connection::open_in_memory().unwrap();
        let store = Connection::open_in_memory().unwrap();
        store
            .execute_batch(include_str!("../../migrations/0001_history.sql"))
            .unwrap();
        db.execute_batch(include_str!("fixture.sql")).unwrap();
        let file = dir.join("Show.S01E02.mkv");
        fs::write(&file, "video").unwrap();
        let time = fs::metadata(&file)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        db.execute(
            "INSERT INTO files VALUES ('i',?1,5,?2)",
            params![file.to_str(), i64::try_from(time).unwrap()],
        )
        .unwrap();
        db.execute(
            "INSERT INTO downloads VALUES (9, 'episode', 'imported', json_array(?1), 1000)",
            [file.to_str()],
        )
        .unwrap();
        Self { db, store, dir }
    }

    fn clean(&mut self) {
        let settings = super::Settings {
            enabled: true,
            viewers: "a,b".into(),
            days: 7,
            keep: String::new(),
            latest: 0,
            ..Default::default()
        };
        let roots = vec![("shows".into(), self.dir.clone())];
        super::clean(
            &mut self.db,
            &self.store,
            &roots,
            &settings,
            1_800_000_000_000,
        )
        .unwrap();
    }

    fn exists(&self) -> bool {
        self.dir.join("Show.S01E02.mkv").exists()
    }
}

#[test]
fn cleanup_unfollows_only_the_watched_episode_and_preserves_watch_history() {
    let mut lib = Library::new();
    let sub = lib.dir.join("Show.S01E02.en.srt");
    let other = lib.dir.join("Show.S01E03.en.srt");
    fs::write(&sub, "sub").unwrap();
    fs::write(&other, "other").unwrap();

    lib.clean();

    assert!(!lib.exists());
    assert!(!sub.exists());
    assert!(other.exists());
    assert_eq!(
        lib.db
            .query_row("SELECT group_concat(id) FROM wanted", [], |r| r
                .get::<_, String>(0))
            .unwrap(),
        "next"
    );
    assert_eq!(
        lib.db
            .query_row("SELECT count(*) FROM watched", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn a_new_copy_needs_fresh_watches_and_restore_only_queues_once() {
    let mut lib = Library::new();
    lib.clean();
    lib.db
        .execute_batch("UPDATE items SET absent_since=1")
        .unwrap();

    let queued = super::history::requeue(&mut lib.db, &lib.store, 1).unwrap();
    let repeated = super::history::requeue(&mut lib.db, &lib.store, 1).unwrap();
    fs::write(lib.dir.join("Show.S01E02.mkv"), "video").unwrap();
    lib.db.execute_batch("UPDATE items SET absent_since=NULL; UPDATE wanted SET status='available' WHERE id='w';").unwrap();
    lib.clean();

    assert!(queued);
    assert!(!repeated);
    assert!(lib.exists());
}

#[test]
fn newest_episodes_and_the_rolling_limit_survive_manual_runs() {
    let mut lib = Library::new();
    let roots = vec![("shows".into(), lib.dir.clone())];
    let mut config: serde_json::Value =
        serde_json::json!({"enabled":true,"viewers":"a,b","days":7,"latest":1,"limit":1});
    let now = 1_800_000_000_000;
    let mut run = |config: &serde_json::Value, clock| {
        let settings = serde_json::from_value(config.clone()).unwrap();
        super::clean(&mut lib.db, &lib.store, &roots, &settings, clock).unwrap()
    };

    let kept = run(&config, now);
    config["latest"] = 0.into();
    lib.store.execute("INSERT INTO history(item,wanted_id,tmdb_id,title,season,episode,air_date,removed_at,state) VALUES ('old','old',9,'Show',1,1,'2025-01-01',?1,'requested')",[now-1000]).unwrap();
    let limited = run(&config, now);
    let later = run(&config, now + 86_400_000);

    assert_eq!((kept, limited, later), (0, 0, 1));
}

#[test]
fn disabled_cleanup_exclusions_and_unknown_users_protect_the_episode() {
    let mut lib = Library::new();
    let roots = vec![("shows".into(), lib.dir.clone())];
    let now = 1_800_000_000_000;
    let mut settings = super::Settings {
        days: 7,
        viewers: "a,b".into(),
        latest: 0,
        ..Default::default()
    };

    let disabled = super::clean(&mut lib.db, &lib.store, &roots, &settings, now).unwrap();
    settings.enabled = true;
    settings.keep = "9".into();
    let kept = super::clean(&mut lib.db, &lib.store, &roots, &settings, now).unwrap();
    settings.keep.clear();
    settings.viewers = "a,unknown".into();
    let invalid = super::clean(&mut lib.db, &lib.store, &roots, &settings, now);

    assert_eq!((disabled, kept), (0, 0));
    assert!(invalid.is_err());
    assert!(lib.exists());
}

#[test]
fn incomplete_or_recent_watches_and_open_requests_keep_the_file() {
    for change in [
        "DELETE FROM watched WHERE user_id='b'",
        "UPDATE watched SET watched_at=datetime(1799999999,'unixepoch') WHERE user_id='b'",
        "INSERT INTO progress VALUES ('i','a','2027-01-01')",
        "UPDATE wanted SET request_id='r'; INSERT INTO requests VALUES ('r','pending')",
        "UPDATE downloads SET imported_at=1799999999000",
        "UPDATE monitored SET known_episodes='{}'",
        "UPDATE items SET episode_end=3",
        "UPDATE files SET size=6",
        "UPDATE items SET library='movies'",
        "INSERT INTO downloads VALUES (9, 'episode','downloading',NULL,NULL)",
        "DELETE FROM downloads",
        "UPDATE wanted SET status='grabbed'",
        "INSERT INTO files VALUES ('i','other',1,1)",
    ] {
        let mut lib = Library::new();
        lib.db.execute_batch(change).unwrap();

        lib.clean();

        assert!(lib.exists(), "{change}");
    }
}
