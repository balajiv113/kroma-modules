use super::{Episode, Roots};
use kroma::anyhow::{ensure, Result};
use std::{fs, path::Path, time::UNIX_EPOCH};

#[cfg(target_family = "wasm")]
fn canonical(path: &Path) -> Option<std::path::PathBuf> {
    kroma::host::files::canonical(path.to_str()?).map(Into::into)
}

#[cfg(not(target_family = "wasm"))]
fn canonical(path: &Path) -> Option<std::path::PathBuf> {
    path.canonicalize().ok()
}

pub(super) fn check(e: &Episode, roots: &Roots) -> Result<(), &'static str> {
    let path = Path::new(&e.path);
    if !path.is_absolute() {
        return Err("relative file path");
    }
    let under = roots.iter().any(|(id, root)| {
        id == &e.library && root.parent().is_some() && root.is_absolute() && path.starts_with(root)
    });
    if !under {
        return Err("outside configured show folders");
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

fn check_metadata(e: &Episode, path: &Path) -> Result<(), &'static str> {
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

pub(super) fn remove(e: &Episode, roots: &Roots) -> Result<()> {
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
