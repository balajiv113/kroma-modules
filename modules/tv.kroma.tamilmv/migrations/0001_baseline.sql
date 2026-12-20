-- Releases TamilMV has posted, read by the hourly refresh and matched to TMDB.
-- `release` is the release as the engine returns it, NULL for a topic that
-- carries no magnet, so the refresh does not read that topic again.
CREATE TABLE IF NOT EXISTS releases (
    guid      TEXT PRIMARY KEY,
    title     TEXT NOT NULL,
    tmdb_id   INTEGER,
    release   TEXT,
    seen_at   INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS releases_seen ON releases (seen_at);
