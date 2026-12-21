INSERT INTO wanted(id,kind,tmdb_id,imdb_id,title,year,season,episode,air_date,status,updated_at)
SELECT ?1,?11,?2,?3,?4,?5,?6,?7,?8,'wanted',?10
WHERE EXISTS (SELECT 1 FROM monitored WHERE kind=CASE ?11 WHEN 'movie' THEN 'movie' ELSE 'show' END AND tmdb_id=?2)
  AND NOT EXISTS (SELECT 1 FROM items WHERE id=?9 AND absent_since IS NULL)
  AND NOT EXISTS (SELECT 1 FROM wanted WHERE id=?1 OR (kind=?11 AND tmdb_id=?2 AND season IS ?6 AND episode IS ?7))
  AND NOT EXISTS (SELECT 1 FROM items i JOIN metadata_core m ON m.subject_id=i.id AND m.subject_kind='item'
    WHERE ?11='movie' AND m.tmdb_id=?2 AND i.kind IN ('movie','video') AND i.absent_since IS NULL)
  AND NOT EXISTS (SELECT 1 FROM items i JOIN metadata_core m ON m.subject_id=i.show_id AND m.subject_kind='show'
    WHERE m.tmdb_id=?2 AND i.absent_since IS NULL AND i.season=?6 AND ?7 BETWEEN i.episode AND COALESCE(i.episode_end,i.episode))
