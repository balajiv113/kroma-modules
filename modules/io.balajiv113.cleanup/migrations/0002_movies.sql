CREATE TABLE cleanup_history (
    id INTEGER PRIMARY KEY,
    item TEXT NOT NULL,
    wanted_id TEXT NOT NULL,
    tmdb_id INTEGER NOT NULL,
    title TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'episode',
    season INTEGER,
    episode INTEGER,
    air_date TEXT,
    imdb_id TEXT,
    year INTEGER,
    removed_at INTEGER NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending',
    CHECK ((kind='movie' AND season IS NULL AND episode IS NULL) OR
           (kind='episode' AND season IS NOT NULL AND episode IS NOT NULL))
);
INSERT INTO cleanup_history(id,item,wanted_id,tmdb_id,title,season,episode,air_date,imdb_id,year,removed_at,state)
SELECT id,item,wanted_id,tmdb_id,title,season,episode,air_date,imdb_id,year,removed_at,state FROM history;
DROP TABLE history;
ALTER TABLE cleanup_history RENAME TO history;
CREATE INDEX history_unit ON history(kind,tmdb_id,season,episode,removed_at);
