# Library Cleanup

The daily task is off by default. When enabled, it permanently deletes up to 50 eligible episodes per run. It keeps the show monitored and leaves watch history intact.

1. Open **Admin → Maintenance → Library Cleanup**. Copy the IDs of the viewers who must finish each episode.
2. Under **Admin → Modules → Library Cleanup**, enter those IDs separated by commas. Set the retention period (seven days by default) and any TMDB show IDs to keep.
3. Enable deletion when ready. The scheduled task runs at `0 3 * * *` on Kroma's scheduler. Running it manually also deletes eligible files.

Only monitored, numbered episodes with a single video and a matching completed import record qualify. All selected viewers need a watched timestamp after the latest recorded import. A newer resume point, recent progress, an open request, another active download for the show, or an unexpected size or modification time prevents deletion. The task uses saved progress, not a live stream lock.

The module removes the episode's individual monitoring row, deletes its video and matching text subtitles, then requests a library scan. It skips movies, specials, multi-episode files and ambiguous copies. It never opens the download folder. Use the official **Delete after import** setting for torrent data. Other hard links and filesystem snapshots can retain disk space.

After the scan, use **Download again** in the cleanup history to follow that episode again and trigger an automatic search. Keep the show monitored and automatic acquisition enabled. A new download needs an available release. The history stores metadata, not a backup of the file. The page shows the latest 500 entries.
