use super::Candidate;
use kroma::prelude::*;
use kroma::primitives::now_ms;
use rusqlite::{params, Connection};

pub(super) fn ready(store: &Connection, e: &Candidate) -> kroma::anyhow::Result<bool> {
    Ok(store.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM history WHERE tmdb_id=?1 AND season IS ?2
         AND episode IS ?3 AND removed_at>=?4 AND state!='pending' AND kind=?5)",
        params![e.tmdb_id, e.season, e.episode, e.watched, e.kind],
        |r| r.get(0),
    )?)
}

pub(super) fn save(store: &Connection, e: &Candidate, now: i64) -> kroma::anyhow::Result<i64> {
    store.execute(
        "INSERT INTO history(item,wanted_id,tmdb_id,title,season,episode,air_date,imdb_id,year,removed_at,kind)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![e.item,e.wanted,e.tmdb_id,e.title,e.season,e.episode,e.air,e.imdb,e.year,now,e.kind])?;
    Ok(store.last_insert_rowid())
}

#[kroma::dto]
pub(crate) struct Entry {
    id: i64,
    title: String,
    kind: String,
    year: Option<i64>,
    season: Option<i64>,
    episode: Option<i64>,
    removed_at: i64,
    state: String,
}

#[kroma::get("/history", requires = "settings.manage")]
pub(crate) async fn history(ctx: Ctx) -> Result<Vec<Entry>> {
    ctx.store()
        .all(
            "SELECT id,title,kind,year,season,episode,removed_at,state FROM history
         WHERE state!='pending' ORDER BY id DESC LIMIT 500",
            (),
        )
        .await
}

#[kroma::post("/history/{id}/restore", requires = "settings.manage")]
pub(crate) async fn restore(ctx: Ctx, id: i64) -> Result<bool> {
    kroma::blocking(move || {
        let mut db = ctx.db().get()?;
        let store = ctx.store().get()?;
        let queued = requeue(&mut db, &store, id)?;
        if !queued {
            return Err(Error::bad_request("cleanup.busy"));
        }
        ctx.trigger_job("acquisition.search", "cleanup-restore");
        Ok(queued)
    })
    .await
}

pub(super) fn requeue(
    db: &mut Connection,
    store: &Connection,
    id: i64,
) -> kroma::anyhow::Result<bool> {
    let mut stmt = store.prepare(
        "SELECT wanted_id,tmdb_id,imdb_id,title,year,season,episode,air_date,item,kind
         FROM history WHERE id=?1 AND state='removed' AND id=(SELECT MAX(h.id)
         FROM history h WHERE h.wanted_id=history.wanted_id AND h.state!='pending')",
    )?;
    let mut rows = stmt.query([id])?;
    let Some(row) = rows.next()? else {
        return Ok(false);
    };
    let tx = db.transaction()?;
    let inserted = tx.execute(
        include_str!("restore.sql"),
        params![
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<i64>>(4)?,
            row.get::<_, Option<i64>>(5)?,
            row.get::<_, Option<i64>>(6)?,
            row.get::<_, Option<String>>(7)?,
            row.get::<_, String>(8)?,
            now_ms(),
            row.get::<_, String>(9)?
        ],
    )?;
    tx.commit()?;
    if inserted == 1 {
        store.execute("UPDATE history SET state='requested' WHERE id=?1", [id])?;
    }
    Ok(inserted == 1)
}
