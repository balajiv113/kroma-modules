use kroma::anyhow::{ensure, Context, Result};
use rusqlite::Connection;

#[derive(serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Settings {
    pub enabled: bool,
    pub movies: bool,
    pub viewers: String,
    pub days: i64,
    pub movie_days: i64,
    pub keep: String,
    pub keep_movies: String,
    pub latest: i64,
    pub limit: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            movies: false,
            viewers: String::new(),
            days: 7,
            movie_days: 30,
            keep: String::new(),
            keep_movies: String::new(),
            latest: 2,
            limit: 50,
        }
    }
}

pub(super) struct Rules {
    pub kind: &'static str,
    pub ids: String,
    pub count: i64,
    pub cutoff: i64,
    pub latest: i64,
    pub keep: Vec<i64>,
}

impl Settings {
    fn selected(&self, db: &Connection) -> Result<Vec<&str>> {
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
        Ok(ids)
    }

    pub(super) fn rules(&self, db: &Connection, now: i64) -> Result<Vec<Rules>> {
        let viewers = self.selected(db)?;
        let count = i64::try_from(viewers.len())?;
        let mut passes = Vec::new();
        for (enabled, kind, days, protected, latest) in [
            (self.enabled, "episode", self.days, &self.keep, self.latest),
            (self.movies, "movie", self.movie_days, &self.keep_movies, 0),
        ] {
            if !enabled {
                continue;
            }
            ensure!((1..=365).contains(&days), "Invalid {kind} retention");
            let keep = protected
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::parse)
                .collect::<std::result::Result<Vec<i64>, _>>()
                .context("reading protected title IDs")?;
            kroma::tracing::info!("Library Cleanup: kind={kind} viewers={count} retention_days={days} keep_newest={latest} protected={}",keep.len());
            passes.push(Rules {
                kind,
                ids: format!(",{},", viewers.join(",")),
                count,
                cutoff: now - days * 86_400_000,
                latest,
                keep,
            });
        }
        Ok(passes)
    }
}
