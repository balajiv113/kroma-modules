CREATE TABLE IF NOT EXISTS history (
    id INTEGER PRIMARY KEY,
    item TEXT NOT NULL,
    wanted_id TEXT NOT NULL,
    tmdb_id INTEGER NOT NULL,
    title TEXT NOT NULL,
    season INTEGER NOT NULL,
    episode INTEGER NOT NULL,
    air_date TEXT NOT NULL,
    imdb_id TEXT,
    year INTEGER,
    removed_at INTEGER NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending'
);
CREATE INDEX IF NOT EXISTS history_unit ON history(tmdb_id, season, episode, removed_at);
