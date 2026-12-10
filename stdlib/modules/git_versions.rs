//! Bounded version information from the installed SDK's Git command.
use super::{history_query::invoke, RvList, TaskFuture, worker};
use std::{path::PathBuf, time::{Duration, Instant}};

#[derive(Clone)]
pub struct VersionRefs {
    pub p_description: Option<String>,
    pub p_tags: RvList<String>,
}

pub fn rv_version_refs(sdk: PathBuf, root: PathBuf) -> TaskFuture<VersionRefs> {
    Box::pin(worker(move || {
        let read = |args: &[&str], limit| {
            let args = args.iter().map(|s| s.to_string()).collect::<Vec<_>>();
            let deadline = Instant::now() + Duration::from_secs(20);
            invoke(&sdk, &root, &args, true, &[], limit, deadline)
                .ok().map(|(bytes, _)| String::from_utf8_lossy(&bytes).into_owned())
        };
        let description = read(&["describe", "--tags", "--always"], 4096)
            .map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let tags = read(&["tag", "--points-at", "HEAD"], 16 * 1024).unwrap_or_default()
            .lines().take(100).map(str::to_owned).collect();
        VersionRefs { p_description: description, p_tags: RvList::new(tags) }
    }))
}

/// Read an indexed blob or the blob at a committed revision, up to the caller's bound.
pub fn rv_snapshot_text(root: PathBuf, revision: Option<String>, path: String, limit: u64) -> TaskFuture<Option<String>> {
    Box::pin(worker(move || {
        use std::path::{Component, Path};
        let path = Path::new(&path);
        if path.as_os_str().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
            return None;
        }
        let repo = super::open_repository(&root).ok()?;
        let id = match revision {
            Some(revision) => repo.revparse_single(&revision).ok()?.peel_to_tree().ok()?.get_path(path).ok()?.id(),
            None => repo.index().ok()?.get_path(path, 0)?.id,
        };
        let (size, _) = repo.odb().ok()?.read_header(id).ok()?;
        if size as u64 > limit { return None; }
        let blob = repo.find_blob(id).ok()?;
        Some(String::from_utf8_lossy(blob.content()).into_owned())
    }))
}
