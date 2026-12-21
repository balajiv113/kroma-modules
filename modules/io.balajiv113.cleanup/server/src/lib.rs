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
mod settings;
use scan::{candidates, Summary};
use settings::{Rules, Settings};

type Roots = Vec<(String, PathBuf)>;
const SCHEMA: kroma::db::Migrations = kroma::migrations!();
pub struct Cleanup;

impl Module for Cleanup {
    fn routes(&self) -> Routes {
        routes![
            history::history,
            history::restore,
            viewers,
            titles,
            current_settings,
            save_settings
        ]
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
struct Title {
    id: i64,
    kind: String,
    title: String,
    year: Option<i64>,
}

#[kroma::get("/titles", requires = "settings.manage")]
async fn titles(ctx: Ctx) -> kroma::Result<Vec<Title>> {
    ctx.db()
        .all(
            "SELECT c.tmdb_id AS id, 'show' AS kind, MIN(s.title) AS title, MIN(s.year) AS year
             FROM shows s JOIN metadata_core c ON c.subject_kind='show' AND c.subject_id=s.id
             WHERE c.tmdb_id>0 GROUP BY c.tmdb_id
             UNION ALL
             SELECT m.tmdb_id, 'movie', m.title, m.year FROM monitored m
             WHERE m.kind='movie' AND m.tmdb_id>0
             ORDER BY title COLLATE NOCASE, year",
            (),
        )
        .await
}

#[kroma::get("/settings", requires = "settings.manage")]
async fn current_settings(ctx: Ctx) -> kroma::Result<Settings> {
    kroma::blocking(move || {
        let store = ctx.store().get()?;
        Ok(Settings::load(&store)?)
    })
    .await
}

#[kroma::put("/settings", requires = "settings.manage")]
async fn save_settings(ctx: Ctx, body: Settings) -> kroma::Result<Settings> {
    kroma::blocking(move || {
        let store = ctx.store().get()?;
        let db = ctx.db().get()?;
        body.save(&db, &store)?;
        Ok(body)
    })
    .await
}

async fn run(ctx: Ctx) -> kroma::Result {
    kroma::blocking(move || {
        kroma::tracing::info!("Library Cleanup: starting cleanup");
        if let Err(error) = run_task(&ctx) {
            kroma::tracing::error!("Library Cleanup: failed: {error:#}");
            return Err(error.into());
        }
        Ok(())
    })
    .await
}

fn run_task(ctx: &Ctx) -> Result<()> {
    let store = ctx.store().get().context("opening cleanup history")?;
    let settings = Settings::load(&store).context("reading cleanup settings")?;
    if !settings.enabled && !settings.movies {
        kroma::tracing::info!("Library Cleanup: disabled, deleted=0");
        return Ok(());
    }
    let roots = media::library_roots(ctx.library_folders());
    let mut db = ctx.db().get().context("opening library database")?;
    let result = clean(&mut db, &store, &roots, &settings, now_ms());
    if !matches!(&result, Ok(summary) if summary.removed == 0) {
        ctx.trigger_job("library.scan", "cleanup");
    }
    result?.log();
    Ok(())
}

#[derive(PartialEq)]
struct Candidate {
    kind: &'static str,
    item: String,
    wanted: String,
    tmdb_id: i64,
    title: String,
    season: Option<i64>,
    episode: Option<i64>,
    air: Option<String>,
    imdb: Option<String>,
    year: Option<i64>,
    library: String,
    path: String,
    bytes: i64,
    modified: i64,
    watched: i64,
}

impl Candidate {
    fn label(&self) -> String {
        match (self.season, self.episode) {
            (Some(s), Some(e)) => format!("show={} S{s:02}E{e:02}", self.tmdb_id),
            _ => format!("movie={}", self.tmdb_id),
        }
    }
}

fn clean(
    db: &mut Connection,
    store: &Connection,
    roots: &Roots,
    settings: &Settings,
    now: i64,
) -> Result<Summary> {
    if !settings.enabled && !settings.movies {
        return Ok(Summary::default());
    }
    let passes = settings.rules(db, now)?;
    let used: i64 = store.query_row(
        "SELECT COUNT(*) FROM history WHERE state!='pending' AND removed_at>?1",
        [now - 86_400_000],
        |row| row.get(0),
    )?;
    let remaining = usize::try_from((settings.limit - used).max(0))?;
    kroma::tracing::info!(
        "Library Cleanup: library_folders={} daily_limit={} used={used} remaining={remaining}",
        roots.len(),
        settings.limit
    );
    if remaining == 0 {
        kroma::tracing::info!("Library Cleanup: rolling 24-hour deletion limit reached");
        return Ok(Summary::default());
    }
    let mut total = Summary::default();
    for rules in passes {
        if remaining == total.removed {
            break;
        }
        let summary = Pass {
            db,
            store,
            roots,
            rules,
            now,
        }
        .process(remaining - total.removed)?;
        total.merge(summary);
    }
    Ok(total)
}

struct Pass<'a> {
    db: &'a mut Connection,
    store: &'a Connection,
    roots: &'a Roots,
    rules: Rules,
    now: i64,
}

impl Pass<'_> {
    fn process(&mut self, remaining: usize) -> Result<Summary> {
        let (items, mut summary) =
            candidates(self.db, &self.rules, None).context("checking library eligibility")?;
        for e in items {
            if summary.removed == remaining {
                summary.skip("rolling deletion limit");
                continue;
            }
            if self.rules.keep.contains(&e.tmdb_id) {
                summary.skip(if e.kind == "movie" {
                    "protected movie"
                } else {
                    "protected show"
                });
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
                    return Err(error.context(e.label()));
                }
            }
        }
        Ok(summary)
    }

    fn remove(&mut self, e: &Candidate) -> Result<Option<&'static str>> {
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
                "DELETE FROM wanted WHERE id=?1 AND kind=?2 AND status='available'",
                [e.wanted.as_str(), e.kind],
            )
            .context("unfollowing title")?;
        ensure!(changed == 1, "Monitoring changed");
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
