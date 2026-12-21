WITH finished AS (
  SELECT item_id, MIN(unixepoch(watched_at)*1000) AS earliest
  FROM watched
  WHERE instr(?1, ',' || user_id || ',') > 0 AND unixepoch(watched_at) > 0
    AND (?4 IS NULL OR item_id=?4)
  GROUP BY item_id
  HAVING COUNT(DISTINCT user_id)=?2 AND MAX(unixepoch(watched_at)*1000)<=?3
)
SELECT i.id,w.id,w.tmdb_id,w.title,i.season,i.episode,w.air_date,w.imdb_id,w.year,
       i.library,f.abs_path,f.size,f.mtime,v.earliest
FROM finished v JOIN items i ON i.id=v.item_id
JOIN files f ON f.item_id=i.id
JOIN metadata_core c ON c.subject_id=i.show_id AND c.subject_kind='show'
JOIN monitored m ON m.tmdb_id=c.tmdb_id AND m.kind='show'
JOIN wanted w ON w.tmdb_id=c.tmdb_id AND w.kind='episode' AND w.season=i.season AND w.episode=i.episode
WHERE i.kind='episode' AND i.absent_since IS NULL AND i.episode>0 AND i.season>0
  AND COALESCE(i.episode_end,i.episode)=i.episode
  AND (?5=0 OR (SELECT COUNT(DISTINCT printf('%d:%d',newer.season,newer.episode))
    FROM items newer WHERE newer.show_id=i.show_id AND newer.kind='episode'
    AND newer.absent_since IS NULL AND newer.season>0 AND newer.episode>0
    AND (newer.season,newer.episode)>(i.season,i.episode))>=?5)
  AND f.size>0 AND f.mtime>0 AND w.status='available' AND date(w.air_date) IS NOT NULL
  AND json_extract(m.known_episodes, '$."' || i.season || '"')>=i.episode
  AND (w.request_id IS NULL OR w.request_id IN (SELECT id FROM requests WHERE status IN ('available','failed','denied')))
  AND NOT EXISTS (SELECT 1 FROM progress p LEFT JOIN watched seen ON seen.item_id=p.item_id AND seen.user_id=p.user_id
    WHERE p.item_id=i.id AND (unixepoch(p.updated_at) IS NULL OR unixepoch(p.updated_at)*1000>=?3
      OR unixepoch(seen.watched_at) IS NULL OR julianday(p.updated_at)>julianday(seen.watched_at)))
  AND NOT EXISTS (SELECT 1 FROM downloads d WHERE d.tmdb_id=w.tmdb_id AND d.kind IN ('episode','season') AND d.status NOT IN ('imported','failed','removed'))
  AND NOT EXISTS (SELECT 1 FROM files other WHERE other.item_id=i.id AND other.abs_path<>f.abs_path)
  AND NOT EXISTS (SELECT 1 FROM wanted other WHERE other.kind='episode' AND other.tmdb_id=w.tmdb_id
    AND other.season=i.season AND other.episode=i.episode AND other.id<>w.id)
  AND NOT EXISTS (SELECT 1 FROM metadata_core other WHERE other.subject_kind='show'
    AND other.tmdb_id=c.tmdb_id AND other.subject_id<>i.show_id)
  AND NOT EXISTS (SELECT 1 FROM items other WHERE other.show_id=i.show_id AND other.season=i.season AND other.absent_since IS NULL
    AND other.id<>i.id AND i.episode BETWEEN other.episode AND COALESCE(other.episode_end,other.episode))
ORDER BY v.earliest,i.id
