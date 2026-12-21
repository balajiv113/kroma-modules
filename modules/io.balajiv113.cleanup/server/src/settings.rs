use kroma::anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, kroma::Wire)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Settings {
    pub enabled: bool,
    pub movies: bool,
    pub viewers: String,
    pub days: i64,
    pub latest: i64,
    pub limit: i64,
    pub keep: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            movies: false,
            viewers: String::new(),
            days: 7,
            latest: 2,
            limit: 50,
            keep: String::new(),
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

const KEY: &str = "config";

impl Settings {
    pub(super) fn load(store: &Connection) -> Result<Self> {
        let mut stmt = store.prepare("SELECT value FROM settings WHERE key=?1")?;
        let mut rows = stmt.query([KEY])?;
        match rows.next()? {
            Some(row) => {
                let json: String = row.get(0)?;
                serde_json::from_str(&json).context("reading saved cleanup settings")
            }
            None => Ok(Self::default()),
        }
    }

    pub(super) fn save(&self, db: &Connection, store: &Connection) -> Result<()> {
        self.validate()?;
        if self.enabled || self.movies {
            self.viewer_ids(db)?;
        }
        store.execute(
            "INSERT INTO settings (key,value) VALUES (?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![KEY, serde_json::to_string(self)?],
        )?;
        Ok(())
    }

    fn validate(&self) -> Result<()> {
        ensure!((1..=365).contains(&self.days), "Invalid retention");
        ensure!((0..=100).contains(&self.latest), "Invalid episode count");
        ensure!((1..=500).contains(&self.limit), "Invalid daily limit");
        self.keep_ids()?;
        Ok(())
    }

    fn keep_ids(&self) -> Result<Vec<i64>> {
        self.keep
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::parse)
            .collect::<std::result::Result<_, _>>()
            .context("reading protected TMDB IDs")
    }

    fn viewer_ids(&self, db: &Connection) -> Result<Vec<String>> {
        let mut ids: Vec<String> = self
            .viewers
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ensure!(!ids.is_empty(), "Select viewers first");
        for id in &ids {
            db.query_row("SELECT id FROM users WHERE id=?1", [id], |_| Ok(()))
                .context("checking selected viewer: account missing or inaccessible")?;
        }
        Ok(ids)
    }

    pub(super) fn rules(&self, db: &Connection, now: i64) -> Result<Vec<Rules>> {
        if !self.enabled && !self.movies {
            return Ok(Vec::new());
        }
        self.validate()?;
        let viewers = self.viewer_ids(db)?;
        let count = i64::try_from(viewers.len())?;
        let ids = format!(",{},", viewers.join(","));
        let keep = self.keep_ids()?;
        let cutoff = now - self.days * 86_400_000;
        let mut passes = Vec::new();
        if self.enabled {
            passes.push(Rules {
                kind: "episode",
                ids: ids.clone(),
                count,
                cutoff,
                latest: self.latest,
                keep: keep.clone(),
            });
        }
        if self.movies {
            passes.push(Rules {
                kind: "movie",
                ids,
                count,
                cutoff,
                latest: 0,
                keep,
            });
        }
        for pass in &passes {
            kroma::tracing::info!(
                "Library Cleanup: kind={} viewers={count} retention_days={} keep_newest={} protected={}",
                pass.kind,
                self.days,
                pass.latest,
                pass.keep.len()
            );
        }
        Ok(passes)
    }
}
