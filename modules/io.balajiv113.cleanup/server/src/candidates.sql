WITH finished AS (
  SELECT item_id, MIN(unixepoch(watched_at)*1000) AS earliest,
         MAX(unixepoch(watched_at)*1000) AS latest, COUNT(DISTINCT user_id) AS viewers
  FROM watched
  WHERE instr(?1, ',' || user_id || ',') > 0 AND unixepoch(watched_at) > 0
    AND (?4 IS NULL OR item_id=?4)
  GROUP BY item_id
), classified AS (
  SELECT i.id AS item,w.id AS wanted,w.tmdb_id,w.title,i.season,i.episode,w.air_date,
         w.imdb_id,w.year,i.library,f.abs_path,f.size,f.mtime,v.earliest,
    CASE
      WHEN v.viewers IS NULL THEN 'not watched'
      WHEN v.viewers<>?2 THEN 'waiting for viewers'
      WHEN v.latest>?3 THEN 'retention not elapsed'
      WHEN COALESCE(i.season,0)<=0 OR COALESCE(i.episode,0)<=0 THEN 'special or unnumbered'
      WHEN COALESCE(i.episode_end,i.episode)<>i.episode THEN 'multi-episode file'
      WHEN c.tmdb_id IS NULL THEN 'show not matched'
      WHEN m.tmdb_id IS NULL THEN 'show not monitored'
      WHEN w.id IS NULL THEN 'episode not monitored'
      WHEN w.status IN ('wanted','grabbed') THEN 'monitoring: ' || w.status
      WHEN w.status IS NOT 'available' THEN 'monitoring: unavailable'
      WHEN date(w.air_date) IS NULL THEN 'missing air date'
      WHEN f.abs_path IS NULL THEN 'no library file'
      WHEN COALESCE(f.size,0)<=0 OR COALESCE(f.mtime,0)<=0 THEN 'missing file metadata'
      WHEN COALESCE(unixepoch(i.added_at),0)<=0 THEN 'invalid library timestamp'
      WHEN v.earliest<=1000*unixepoch(i.added_at) THEN 'watch predates library entry'
      WHEN v.earliest<=1000*f.mtime THEN 'watch predates file modification'
      WHEN NOT json_valid(m.known_episodes) THEN 'invalid season metadata'
      WHEN COALESCE(json_extract(m.known_episodes, '$."' || i.season || '"'),0)<i.episode
        THEN 'unknown season coverage'
      WHEN w.request_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM requests r WHERE r.id=w.request_id
        AND r.status IN ('available','failed','denied')) THEN 'open request'
      WHEN EXISTS (SELECT 1 FROM progress p LEFT JOIN watched seen ON seen.item_id=p.item_id AND seen.user_id=p.user_id
        WHERE p.item_id=i.id AND (unixepoch(p.updated_at) IS NULL OR unixepoch(p.updated_at)*1000>=?3
          OR unixepoch(seen.watched_at) IS NULL OR julianday(p.updated_at)>julianday(seen.watched_at)))
        THEN 'recent or unfinished playback'
      WHEN EXISTS (SELECT 1 FROM files other WHERE other.item_id=i.id AND other.abs_path<>f.abs_path)
        THEN 'multiple files'
      WHEN EXISTS (SELECT 1 FROM wanted other WHERE other.kind='episode' AND other.tmdb_id=w.tmdb_id
        AND other.season=i.season AND other.episode=i.episode AND other.id<>w.id) THEN 'duplicate monitoring rows'
      WHEN EXISTS (SELECT 1 FROM metadata_core other WHERE other.subject_kind='show'
        AND other.tmdb_id=c.tmdb_id AND other.subject_id<>i.show_id) THEN 'duplicate show match'
      WHEN EXISTS (SELECT 1 FROM items other WHERE other.show_id=i.show_id AND other.season=i.season AND other.absent_since IS NULL
        AND other.id<>i.id AND i.episode BETWEEN other.episode AND COALESCE(other.episode_end,other.episode)) THEN 'overlapping episodes'
      WHEN ?5>0 AND (SELECT COUNT(DISTINCT printf('%d:%d',newer.season,newer.episode))
        FROM items newer WHERE newer.show_id=i.show_id AND newer.kind='episode'
        AND newer.absent_since IS NULL AND newer.season>0 AND newer.episode>0
        AND (newer.season,newer.episode)>(i.season,i.episode))<?5 THEN 'protected newest episodes'
    END AS reason
  FROM items i
  LEFT JOIN finished v ON v.item_id=i.id
  LEFT JOIN files f ON f.item_id=i.id
  LEFT JOIN metadata_core c ON c.subject_id=i.show_id AND c.subject_kind='show'
  LEFT JOIN monitored m ON m.tmdb_id=c.tmdb_id AND m.kind='show'
  LEFT JOIN wanted w ON w.tmdb_id=c.tmdb_id AND w.kind='episode' AND w.season=i.season AND w.episode=i.episode
  WHERE i.kind='episode' AND i.absent_since IS NULL AND (?4 IS NULL OR i.id=?4)
  GROUP BY i.id
)
SELECT *, 1 AS total FROM classified WHERE reason IS NULL
UNION ALL
SELECT NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,reason,COUNT(*)
FROM classified WHERE reason IS NOT NULL GROUP BY reason
ORDER BY earliest,item
