use super::{Candidate, Roots};
use kroma::anyhow::{ensure, Result};
use std::{fs, path::Path, time::UNIX_EPOCH};

pub(super) fn library_roots(libraries: Vec<kroma::host::LibraryFolders>) -> Roots {
    if libraries.is_empty() {
        kroma::tracing::warn!("Library Cleanup: Kroma returned no library definitions; check library configuration and host access");
        return Vec::new();
    }
    let count = |kind: &str| libraries.iter().filter(|l| l.kind == kind).count();
    let (shows, mixed, auto, movies) = (count("shows"), count("mixed"), count(""), count("movies"));
    let other = libraries.len() - shows - mixed - auto - movies;
    kroma::tracing::info!("Library Cleanup: libraries shows={shows} mixed={mixed} auto={auto} movies={movies} other={other}");
    let roots: Roots = libraries
        .into_iter()
        .filter(|l| matches!(l.kind.as_str(), "shows" | "mixed" | "movies" | ""))
        .flat_map(|l| l.folders.into_iter().map(move |f| (l.id.clone(), f.into())))
        .collect();
    if roots.is_empty() {
        kroma::tracing::warn!("Library Cleanup: no folders configured for supported libraries");
    }
    roots
}

#[cfg(target_family = "wasm")]
fn canonical(path: &Path) -> Option<std::path::PathBuf> {
    kroma::host::files::canonical(path.to_str()?).map(Into::into)
}

#[cfg(not(target_family = "wasm"))]
fn canonical(path: &Path) -> Option<std::path::PathBuf> {
    path.canonicalize().ok()
}

pub(super) fn check(e: &Candidate, roots: &Roots) -> Result<(), &'static str> {
    let path = Path::new(&e.path);
    if !path.is_absolute() {
        return Err("relative file path");
    }
    let under = roots.iter().any(|(id, root)| {
        id == &e.library && root.parent().is_some() && root.is_absolute() && path.starts_with(root)
    });
    if !under {
        return Err("outside configured library folders");
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if !matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp4" | "mkv" | "avi" | "m4v" | "webm" | "ts"
    ) {
        return Err("unsupported video extension");
    }
    let real = canonical(path).ok_or("file missing or inaccessible")?;
    if real != path {
        return Err("noncanonical file path");
    }
    check_metadata(e, path)
}

fn check_metadata(e: &Candidate, path: &Path) -> Result<(), &'static str> {
    let meta = fs::symlink_metadata(path).map_err(|_| "cannot read file metadata")?;
    if !meta.is_file() {
        return Err("not a regular file");
    }
    if i64::try_from(meta.len()).ok() != Some(e.bytes) {
        return Err("file size changed");
    }
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    if stamp.and_then(|t| i64::try_from(t.as_secs()).ok()) != Some(e.modified) {
        return Err("file modification time changed");
    }
    Ok(())
}

pub(super) fn remove(e: &Candidate, roots: &Roots) -> Result<()> {
    ensure!(check(e, roots).is_ok(), "Library file changed");
    fs::remove_file(&e.path)?;
    Ok(())
}

pub(super) fn remove_subtitles(video: &Path) {
    let (Some(dir), Some(stem)) = (video.parent(), video.file_stem().and_then(|s| s.to_str()))
    else {
        return;
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let files: Vec<_> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    if files.iter().any(|p| {
        p.file_stem() == video.file_stem() && kroma::primitives::video::has_video_extension(p)
    }) {
        return;
    }
    for sub in kroma::primitives::external_subtitles::beside(video, &files) {
        if sub.path != dir.join(sub.named_after(stem))
            || canonical(&sub.path).as_ref() != Some(&sub.path)
        {
            continue;
        }
        if let Err(error) = fs::remove_file(sub.path) {
            kroma::tracing::warn!(%error,"Could not remove subtitle");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kroma::host::LibraryFolders;

    #[test]
    fn each_supported_library_keeps_its_own_folders() {
        let libraries = ["shows", "mixed", "", "movies", "unknown"]
            .into_iter()
            .enumerate()
            .map(|(n, kind)| LibraryFolders {
                id: n.to_string(),
                kind: kind.into(),
                name: String::new(),
                folders: vec![format!("/media/{n}")],
            })
            .collect();

        let roots = library_roots(libraries);

        assert_eq!(
            roots,
            vec![
                ("0".into(), "/media/0".into()),
                ("1".into(), "/media/1".into()),
                ("2".into(), "/media/2".into()),
                ("3".into(), "/media/3".into())
            ]
        );
    }
}
