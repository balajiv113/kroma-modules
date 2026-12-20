-- The searchable names of each release: its TMDB title and its TamilMV title,
-- both sanitized, so a query matches whole words in either spelling.
ALTER TABLE releases ADD COLUMN names TEXT NOT NULL DEFAULT '';
