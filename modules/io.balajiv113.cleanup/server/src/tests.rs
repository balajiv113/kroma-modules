use rusqlite::{params, Connection};
use std::fs;

mod library_kind;
mod movies;
mod saved_settings;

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
        store
            .execute_batch(include_str!("../../migrations/0003_settings.sql"))
            .unwrap();
        store
            .execute_batch(include_str!("../../migrations/0002_movies.sql"))
            .unwrap();
        db.execute_batch(include_str!("fixture.sql")).unwrap();
        let file = dir.join("Show.S01E02.mkv");
        write_copy(&file, 1_766_188_800);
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
        Self { db, store, dir }
    }

    fn clean(&mut self) -> super::Summary {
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
        .unwrap()
    }

    fn exists(&self) -> bool {
        self.dir.join("Show.S01E02.mkv").exists()
    }
}

fn write_copy(file: &std::path::Path, seconds: u64) {
    fs::write(file, "video").unwrap();
    let stamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(stamp)
        .unwrap();
}

#[test]
fn cleanup_without_downloads_unfollows_only_the_watched_episode_and_preserves_watch_history() {
    let mut lib = Library::new();
    let sub = lib.dir.join("Show.S01E02.en.srt");
    let other = lib.dir.join("Show.S01E03.en.srt");
    fs::write(&sub, "sub").unwrap();
    fs::write(&other, "other").unwrap();

    let summary = lib.clean();

    assert_eq!((summary.removed, summary.bytes), (1, 5));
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
    write_copy(&lib.dir.join("Show.S01E02.mkv"), 1_766_188_800);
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

    assert_eq!((kept.removed, limited.removed, later.removed), (0, 0, 1));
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

    assert_eq!((disabled.removed, kept.removed), (0, 0));
    assert!(invalid.is_err());
    assert!(lib.exists());
}

#[test]
fn a_mixed_run_counts_unwatched_episodes_without_hiding_a_deletion() {
    let mut lib = Library::new();
    lib.db
        .execute_batch(
            "INSERT INTO items VALUES
        ('j','episode','shows','s',1,3,NULL,NULL,'2025-12-20'),
        ('k','episode','shows','s',1,4,NULL,NULL,'2025-12-20')",
        )
        .unwrap();

    let summary = lib.clean();

    assert_eq!(summary.skipped.get("not watched"), Some(&2));
    assert_eq!(summary.removed, 1);
    assert!(!lib.exists());
}

#[test]
fn a_zero_deletion_run_accounts_for_each_blocked_episode_once() {
    for (change, reason) in [
        ("DELETE FROM watched", "not watched"),
        (
            "DELETE FROM watched WHERE user_id='a'",
            "waiting for viewers",
        ),
        (
            "UPDATE watched SET watched_at=datetime(1799999999,'unixepoch') WHERE user_id='a'",
            "retention not elapsed",
        ),
        (
            "INSERT INTO progress VALUES ('i','a','2027-01-01')",
            "recent or unfinished playback",
        ),
        ("DELETE FROM wanted", "episode not monitored"),
        (
            "UPDATE monitored SET known_episodes='bad'",
            "invalid season metadata",
        ),
        ("UPDATE wanted SET status='wanted'", "monitoring: wanted"),
        (
            "UPDATE monitored SET known_episodes='{}'",
            "unknown season coverage",
        ),
        (
            "UPDATE items SET added_at='2026-01-02'",
            "watch predates library entry",
        ),
        ("UPDATE files SET size=6", "file size changed"),
        (
            "UPDATE items SET library='other'",
            "outside configured library folders",
        ),
        (
            "INSERT INTO files VALUES ('i','other',1,1)",
            "multiple files",
        ),
    ] {
        let mut lib = Library::new();
        lib.db.execute_batch(change).unwrap();

        let summary = lib.clean();

        assert_eq!(
            summary.skipped.get(reason),
            Some(&1),
            "{change}: {:?}",
            summary.skipped
        );
        assert_eq!(summary.skipped.len(), 1);
        assert!(lib.exists());
    }
}

#[test]
fn incomplete_or_recent_watches_and_open_requests_keep_the_file() {
    for change in [
        "DELETE FROM watched WHERE user_id='b'",
        "UPDATE watched SET watched_at=datetime(1799999999,'unixepoch') WHERE user_id='b'",
        "INSERT INTO progress VALUES ('i','a','2027-01-01')",
        "UPDATE wanted SET request_id='r'; INSERT INTO requests VALUES ('r','pending')",
        "UPDATE items SET added_at='2026-01-01T12:00:00Z'",
        "UPDATE items SET added_at='unknown'",
        "UPDATE monitored SET known_episodes='{}'",
        "UPDATE items SET episode_end=3",
        "UPDATE files SET size=6",
        "UPDATE items SET library='movies'",
        "UPDATE wanted SET status='grabbed'",
        "INSERT INTO files VALUES ('i','other',1,1)",
    ] {
        let mut lib = Library::new();
        lib.db.execute_batch(change).unwrap();

        lib.clean();

        assert!(lib.exists(), "{change}");
    }
}

#[test]
fn a_replacement_needs_every_selected_viewer_to_finish_the_new_file() {
    let mut lib = Library::new();
    let path = lib.dir.join("Show.S01E02.mkv");
    write_copy(&path, 1_767_268_800);
    lib.db
        .execute("UPDATE files SET mtime=1767268800", [])
        .unwrap();

    lib.clean();
    let protected = lib.exists();
    lib.db
        .execute(
            "UPDATE watched SET watched_at='2026-01-03' WHERE user_id='a'",
            [],
        )
        .unwrap();
    lib.clean();

    assert!(protected);
    assert!(!lib.exists());
}
