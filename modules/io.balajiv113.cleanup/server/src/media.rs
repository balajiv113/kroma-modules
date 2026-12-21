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

pub(super) fn matches(e: &Episode, roots: &Roots) -> bool {
    let path = Path::new(&e.path);
    if !path.is_absolute() || canonical(path).as_deref() != Some(path) {
        return false;
    }
    let under = roots.iter().any(|(id, root)| {
        id == &e.library && root.parent().is_some() && root.is_absolute() && path.starts_with(root)
    });
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    if !under
        || !matches!(
            ext.to_ascii_lowercase().as_str(),
            "mp4" | "mkv" | "avi" | "m4v" | "webm" | "ts"
        )
    {
        return false;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    meta.is_file()
        && i64::try_from(meta.len()).ok() == Some(e.bytes)
        && stamp.and_then(|t| i64::try_from(t.as_secs()).ok()) == Some(e.modified)
}

pub(super) fn remove(e: &Episode, roots: &Roots) -> Result<()> {
    ensure!(matches(e, roots), "Library file changed");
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
