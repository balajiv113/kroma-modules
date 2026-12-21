# Library Cleanup

The daily task is off by default. When enabled, it permanently deletes eligible episodes. It keeps the show monitored and leaves watch history intact.

1. In **Admin → Maintenance → Library Cleanup**, select everyone who must finish each episode. You can select just yourself.
2. Choose how long to keep watched episodes (seven days by default), how many of the newest episodes to protect per show (two by default, zero to disable), and the maximum deletions in a rolling 24 hours (50 by default). Manual runs count toward the same limit.
3. Search your library by title or year and choose **Keep** to protect an entire show. The picker lists shows matched to TMDB. Existing viewer and show selections carry over from 0.1.0.
4. Enable deletion when ready and choose **Save cleanup settings**. To change the default 03:00 schedule, choose an hour and minute and select **Save daily schedule**. This replaces any custom schedule. A paused job must be resumed in **Admin → Tasks**.

Only monitored, numbered episodes marked available with a single video qualify. This includes manually added library files. Cleanup and requeueing do not read download history or queue status. All selected viewers must have watched after the episode was added to the library, the file was last modified and any previous cleanup of that episode. A newer resume point, recent progress, an open request, or an unexpected size or modification time prevents deletion. The task uses saved progress, not a live stream lock.

The module removes the episode's individual monitoring row, deletes its video and matching text subtitles, then requests a library scan. It skips movies, specials, multi-episode files and ambiguous copies. It never opens the download folder. Use the official **Delete after import** setting for torrent data. Other hard links and filesystem snapshots can retain disk space.

After the scan, use **Download again** in the cleanup history to follow that episode again and trigger an automatic search. Keep the show monitored and automatic acquisition enabled. A new download needs an available release. The history stores metadata, not a backup of the file. The page shows the latest 500 entries.

## When nothing was deleted

The `libraries` line counts the library definitions Kroma returned by type. Cleanup checks items Kroma classifies as episodes, including those in a Movies library. Items classified as movies are excluded. Each file must be inside a configured folder belonging to its own library. If Kroma returns no definitions at all, check the library configuration and module access before running cleanup again.

Look for `Library Cleanup:` in the module log after the next scheduled run. The task logs its retention settings, viewer count, configured library folders and remaining allowance. Each present episode counts once under the first rule that blocked it. For example, `skipped=12 reason=monitoring: wanted` means Kroma still considers those 12 episodes missing. `checked=0` means the task didn't examine any episodes. Check the preceding lines for a disabled task or a full 24-hour allowance.

Deletion lines identify the show by TMDB ID and give the season and episode. `video_bytes` counts the size of deleted videos, not the space the filesystem actually reclaimed. The logs omit viewer IDs and file paths.
