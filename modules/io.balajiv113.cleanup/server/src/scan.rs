use super::{Candidate, Rules};
use kroma::anyhow::Result;
use rusqlite::{params, Connection};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Summary {
    pub(super) removed: usize,
    pub(super) skipped: BTreeMap<String, usize>,
    pub(super) bytes: i64,
}

impl Summary {
    pub(super) fn skip(&mut self, reason: &str) {
        *self.skipped.entry(reason.to_owned()).or_default() += 1;
    }

    pub(super) fn merge(&mut self, other: Self) {
        self.removed += other.removed;
        self.bytes = self.bytes.saturating_add(other.bytes);
        for (reason, count) in other.skipped {
            *self.skipped.entry(reason).or_default() += count;
        }
    }

    pub(super) fn deleted(&mut self, e: &Candidate) {
        self.removed += 1;
        self.bytes = self.bytes.saturating_add(e.bytes);
        kroma::tracing::info!(
            "Library Cleanup: deleted {} video_bytes={}",
            e.label(),
            e.bytes
        );
    }

    pub(super) fn log(&self) {
        let skipped: usize = self.skipped.values().sum();
        for (reason, count) in &self.skipped {
            kroma::tracing::info!("Library Cleanup: skipped={count} reason={reason}");
        }
        kroma::tracing::info!(
            "Library Cleanup: checked={} skipped={skipped} deleted={} video_bytes={}",
            skipped + self.removed,
            self.removed,
            self.bytes
        );
    }
}

pub(super) fn candidates(
    db: &Connection,
    rules: &Rules,
    item: Option<&str>,
) -> Result<(Vec<Candidate>, Summary)> {
    let mut stmt = db.prepare(include_str!("candidates.sql"))?;
    let mut rows = stmt.query(params![
        rules.ids,
        rules.count,
        rules.cutoff,
        item,
        rules.latest,
        rules.kind
    ])?;
    let mut summary = Summary::default();
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        if let Some(reason) = row.get::<_, Option<String>>(14)? {
            summary
                .skipped
                .insert(reason, usize::try_from(row.get::<_, i64>(15)?)?);
        } else {
            items.push(candidate(row, rules.kind)?);
        }
    }
    Ok((items, summary))
}

fn candidate(r: &rusqlite::Row<'_>, kind: &'static str) -> rusqlite::Result<Candidate> {
    Ok(Candidate {
        kind,
        item: r.get(0)?,
        wanted: r.get(1)?,
        tmdb_id: r.get(2)?,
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
}
