#[cfg(target_family = "wasm")]
extern crate kroma_sqlite_guest as rusqlite;

use kroma::anyhow::{ensure, Context, Result};
use kroma::host::HostCtx as _;
use kroma::prelude::{routes, Ctx, Jobs, Module, Routes};
use kroma::primitives::now_ms;
use rusqlite::Connection;
use std::path::PathBuf;

mod history;
mod media;
mod scan;
use scan::{candidates, Summary};

type Roots = Vec<(String, PathBuf)>;
const SCHEMA: kroma::db::Migrations = kroma::migrations!();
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
        kroma::tracing::info!("Library Cleanup: starting episode cleanup");
        if let Err(error) = run_task(&ctx) {
            kroma::tracing::error!("Library Cleanup: failed: {error:#}");
            return Err(error.into());
        }
        Ok(())
    })
    .await
}

fn run_task(ctx: &Ctx) -> Result<()> {
    let settings: Settings = kroma::host::config::read().context("reading cleanup settings")?;
    if !settings.enabled {
        kroma::tracing::info!("Library Cleanup: disabled, deleted=0");
        return Ok(());
    }
    let roots: Roots = ctx
        .library_folders()
        .into_iter()
        .filter(|l| l.kind == "shows")
        .flat_map(|l| {
            l.folders
                .into_iter()
                .map(move |f| (l.id.clone(), PathBuf::from(f)))
        })
        .collect();
    if roots.is_empty() {
        kroma::tracing::warn!("Library Cleanup: no show folders visible to this module");
    }
    let mut db = ctx.db().get().context("opening library database")?;
    let store = ctx.store().get().context("opening cleanup history")?;
    let result = clean(&mut db, &store, &roots, &settings, now_ms());
    if !matches!(&result, Ok(summary) if summary.removed == 0) {
        ctx.trigger_job("library.scan", "cleanup");
    }
    result?.log();
    Ok(())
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
            db.query_row("SELECT id FROM users WHERE id=?1", [*id], |_| Ok(()))
                .context("checking selected viewer: account missing or inaccessible")?;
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
) -> Result<Summary> {
    if !settings.enabled {
        return Ok(Summary::default());
    }
    let (ids, count) = settings.selected(db)?;
    let keep: Vec<i64> = settings
        .keep
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::parse)
        .collect::<std::result::Result<_, _>>()
        .context("reading protected show IDs")?;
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
    kroma::tracing::info!("Library Cleanup: viewers={count} retention_days={} keep_newest={} protected_shows={} show_folders={} daily_limit={} used={used} remaining={remaining}",settings.days,settings.latest,keep.len(),roots.len(),settings.limit);
    if remaining == 0 {
        kroma::tracing::info!("Library Cleanup: rolling 24-hour deletion limit reached");
        return Ok(Summary::default());
    }
    Pass {
        db,
        store,
        roots,
        rules,
        now,
    }
    .process(&keep, remaining)
}

struct Rules {
    ids: String,
    count: i64,
    cutoff: i64,
    latest: i64,
}

struct Pass<'a> {
    db: &'a mut Connection,
    store: &'a Connection,
    roots: &'a Roots,
    rules: Rules,
    now: i64,
}

impl Pass<'_> {
    fn process(&mut self, keep: &[i64], remaining: usize) -> Result<Summary> {
        let (episodes, mut summary) =
            candidates(self.db, &self.rules, None).context("checking library eligibility")?;
        for e in episodes {
            if summary.removed == remaining {
                summary.skip("rolling deletion limit");
                continue;
            }
            if keep.contains(&e.show) {
                summary.skip("protected show");
                continue;
            }
            if let Err(reason) = media::check(&e, self.roots) {
                summary.skip(reason);
                continue;
            }
            match self.remove(&e) {
                Ok(Some(reason)) => summary.skip(reason),
                Ok(None) => summary.deleted(&e),
                Err(error) => {
                    summary.log();
                    return Err(
                        error.context(format!("show={} S{:02}E{:02}", e.show, e.season, e.episode))
                    );
                }
            }
        }
        Ok(summary)
    }

    fn remove(&mut self, e: &Episode) -> Result<Option<&'static str>> {
        let tx = self.db.transaction()?;
        let (current, _) = candidates(&tx, &self.rules, Some(&e.item))?;
        if current.first() != Some(e) {
            return Ok(Some("eligibility changed during cleanup"));
        }
        if !history::ready(self.store, e)? {
            return Ok(Some("needs a fresh watch after cleanup"));
        }
        let log = self.store.unchecked_transaction()?;
        let record = history::save(&log, e, self.now)?;
        let changed = tx
            .execute(
                "DELETE FROM wanted WHERE id=?1 AND status='available'",
                [&e.wanted],
            )
            .context("unfollowing episode")?;
        ensure!(changed == 1, "Episode monitoring changed");
        media::remove(e, self.roots).context("removing video file")?;
        tx.commit()?;
        log.execute("UPDATE history SET state='removed' WHERE id=?1", [record])?;
        log.commit()?;
        media::remove_subtitles(std::path::Path::new(&e.path));
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
