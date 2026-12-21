#[cfg(target_family = "wasm")]
extern crate kroma_sqlite_guest as rusqlite;

use kroma::anyhow::{ensure, Result};
use kroma::host::HostCtx as _;
use kroma::prelude::{routes, Ctx, Jobs, Module, Routes};
use kroma::primitives::now_ms;
use rusqlite::{params, Connection};
use std::path::PathBuf;

mod history;
mod media;

type Roots = Vec<(String, PathBuf)>;
const SCHEMA: kroma::db::Migrations = kroma::migrations!();
const CANDIDATES: &str = include_str!("candidates.sql");
pub struct Cleanup;

impl Module for Cleanup {
    fn routes(&self) -> Routes {
        routes![history::history, history::restore, viewers, shows]
    }
    fn jobs(&self) -> Jobs {
        Jobs::new().cron("cleanup.episodes", "0 3 * * *", run)
    }
    fn migrations(&self) -> &'static str {
        SCHEMA.baseline
    }
    fn steps(&self) -> &'static [kroma::db::Step] {
        SCHEMA.steps
    }
}

#[kroma::dto]
struct Viewer {
    id: String,
    username: String,
}

#[kroma::get("/viewers", requires = "settings.manage")]
async fn viewers(ctx: Ctx) -> kroma::Result<Vec<Viewer>> {
    ctx.db()
        .all("SELECT id, username FROM users ORDER BY username", ())
        .await
}

#[kroma::dto]
struct Show {
    id: i64,
    title: String,
    year: Option<i64>,
}

#[kroma::get("/shows", requires = "settings.manage")]
async fn shows(ctx: Ctx) -> kroma::Result<Vec<Show>> {
    ctx.db()
        .all(
            "SELECT c.tmdb_id AS id, MIN(s.title) AS title, MIN(s.year) AS year
         FROM shows s JOIN metadata_core c ON c.subject_kind='show' AND c.subject_id=s.id
         WHERE c.tmdb_id>0 GROUP BY c.tmdb_id ORDER BY title COLLATE NOCASE, year",
            (),
        )
        .await
}

async fn run(ctx: Ctx) -> kroma::Result {
    kroma::blocking(move || {
        let settings: Settings = kroma::host::config::read()?;
        if !settings.enabled {
            return Ok(());
        }
        let roots = ctx
            .library_folders()
            .into_iter()
            .filter(|l| l.kind == "shows")
            .flat_map(|l| {
                l.folders
                    .into_iter()
                    .map(move |f| (l.id.clone(), PathBuf::from(f)))
            })
            .collect();
        let mut db = ctx.db().get()?;
        let store = ctx.store().get()?;
        let result = clean(&mut db, &store, &roots, &settings, now_ms());
        if !matches!(result, Ok(0)) {
            ctx.trigger_job("library.scan", "cleanup");
        }
        result?;
        Ok(())
    })
    .await
}

#[derive(serde::Deserialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    viewers: String,
    days: i64,
    keep: String,
    latest: i64,
    limit: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            viewers: String::new(),
            days: 7,
            keep: String::new(),
            latest: 2,
            limit: 50,
        }
    }
}

#[derive(PartialEq)]
struct Episode {
    item: String,
    wanted: String,
    show: i64,
    title: String,
    season: i64,
    episode: i64,
    air: String,
    imdb: Option<String>,
    year: Option<i64>,
    library: String,
    path: String,
    bytes: i64,
    modified: i64,
    watched: i64,
}

impl Settings {
    fn selected(&self, db: &Connection) -> Result<(String, i64)> {
        ensure!((1..=365).contains(&self.days), "Invalid retention");
        ensure!((0..=100).contains(&self.latest), "Invalid episode count");
        ensure!((1..=500).contains(&self.limit), "Invalid daily limit");
        let mut ids: Vec<_> = self.viewers.split(',').map(str::trim).collect();
        ids.sort_unstable();
        ids.dedup();
        ensure!(!ids.contains(&""), "Select viewers first");
        for id in &ids {
            db.query_row("SELECT id FROM users WHERE id=?1", [*id], |_| Ok(()))?;
        }
        Ok((format!(",{},", ids.join(",")), i64::try_from(ids.len())?))
    }
}

fn clean(
    db: &mut Connection,
    store: &Connection,
    roots: &Roots,
    settings: &Settings,
    now: i64,
) -> Result<usize> {
    if !settings.enabled {
        return Ok(0);
    }
    let (ids, count) = settings.selected(db)?;
    let keep: Vec<i64> = settings
        .keep
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()?;
    let rules = Rules {
        ids,
        count,
        cutoff: now - settings.days * 86_400_000,
        latest: settings.latest,
    };
    let used: i64 = store.query_row(
        "SELECT COUNT(*) FROM history WHERE state!='pending' AND removed_at>?1",
        [now - 86_400_000],
        |row| row.get(0),
    )?;
    let remaining = usize::try_from((settings.limit - used).max(0))?;
    if remaining == 0 {
        return Ok(0);
    }
    let mut removed = 0;
    for e in candidates(db, &rules, None)? {
        if keep.contains(&e.show) || !media::matches(&e, roots) {
            continue;
        }
        let tx = db.transaction()?;
        let Some(current) = candidates(&tx, &rules, Some(&e.item))?.into_iter().next() else {
            continue;
        };
        if current != e || !history::ready(store, &e)? || !imported_before_watch(&tx, &e)? {
            continue;
        }
        let log = store.unchecked_transaction()?;
        let record = history::save(&log, &e, now)?;
        let changed = tx.execute(
            "DELETE FROM wanted WHERE id=?1 AND status='available'",
            [&e.wanted],
        )?;
        ensure!(changed == 1, "Episode monitoring changed");
        media::remove(&e, roots)?;
        tx.commit()?;
        log.execute("UPDATE history SET state='removed' WHERE id=?1", [record])?;
        log.commit()?;
        media::remove_subtitles(std::path::Path::new(&e.path));
        removed += 1;
        if removed == remaining {
            break;
        }
    }
    Ok(removed)
}

struct Rules {
    ids: String,
    count: i64,
    cutoff: i64,
    latest: i64,
}

fn candidates(db: &Connection, rules: &Rules, item: Option<&str>) -> Result<Vec<Episode>> {
    let mut stmt = db.prepare(CANDIDATES)?;
    let rows = stmt.query_map(
        params![rules.ids, rules.count, rules.cutoff, item, rules.latest],
        |r| {
            Ok(Episode {
                item: r.get(0)?,
                wanted: r.get(1)?,
                show: r.get(2)?,
                title: r.get(3)?,
                season: r.get(4)?,
                episode: r.get(5)?,
                air: r.get(6)?,
                imdb: r.get(7)?,
                year: r.get(8)?,
                library: r.get(9)?,
                path: r.get(10)?,
                bytes: r.get(11)?,
                modified: r.get(12)?,
                watched: r.get(13)?,
            })
        },
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn imported_before_watch(db: &Connection, e: &Episode) -> Result<bool> {
    let mut stmt = db.prepare("SELECT imported_paths, imported_at FROM downloads WHERE kind IN ('episode','season') AND tmdb_id=?1 AND status='imported' AND imported_at IS NOT NULL AND imported_paths IS NOT NULL ORDER BY imported_at DESC")?;
    let mut rows = stmt.query([e.show])?;
    while let Some(row) = rows.next()? {
        let paths: Vec<String> = serde_json::from_str(&row.get::<_, String>(0)?)?;
        if paths.contains(&e.path) {
            return Ok(row.get::<_, i64>(1)? < e.watched);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests;
