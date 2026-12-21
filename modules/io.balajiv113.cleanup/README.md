# Library Cleanup

Deletes watched episodes, and optionally watched movies, and stops monitoring the deleted episodes. Watch history is kept. Off by default.

## Settings

Configure everything on **Admin → Maintenance → Library Cleanup**. The module adds no entries to Module Settings.

- **Delete watched episodes** and **Delete watched movies** turn each kind on. Both are off by default.
- **Viewers**: choose everyone who must finish a title. Nothing is deleted while none is selected.
- **Days to keep**: retention after the last required watch. Applies to episodes and movies.
- **Newest episodes to keep per show**: episodes only. Movies have no sequence.
- **Maximum deletions in 24 hours**: one shared limit across episodes and movies.
- **Titles to keep**: series or movies that are never deleted. Search by title or year.

Settings are saved in the module's own database. Values saved in version 0.1.6 through Module Settings are not carried over, so set them again once.

The schedule is in the same page, and runs at 03:00 by default. You can also run the task from **Admin → Tasks → Clean up watched episodes and movies**.

## History

**Admin → Maintenance → Library Cleanup** lists recently deleted titles. **Download again** monitors the episode or movie again and starts an automatic search. A new download needs an available release. The history stores metadata, not a copy of the file. It shows the latest 500 entries.

## What is deleted

Only monitored items with a single video file qualify. Each selected viewer must have finished the title after it was added to the library and after the file was last modified. Recent or unfinished playback, an open request, a changed file size or modification time, or an ambiguous match prevents deletion. Multi-episode files, specials and items classified as neither episode nor movie are skipped.

Cleanup removes the video and its matching text subtitles, then requests a library scan. It never opens the download folder. Use the official **Delete after import** setting for torrent data. Hard links and filesystem snapshots can keep disk space in use.

## When nothing was deleted

Look for `Library Cleanup:` in the module log after the next run. The log shows the retention settings, the library folders found, the remaining daily allowance, and the number of items skipped for each reason. Each item counts once, under the first rule that blocked it. `checked=0` means nothing was examined. Check the lines before it for a disabled task or a full 24-hour allowance.

Deletion lines identify the title by TMDB ID and give the season and episode. `video_bytes` counts the size of the deleted videos, not the space the filesystem reclaimed. The logs omit viewer IDs and file paths.
