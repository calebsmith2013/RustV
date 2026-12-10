//! Read the index and worktree through libgit2, with a caller-selected output bound.
use super::{open_repository, worker, RvList, TaskFuture};
use git2::{Repository, Status};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone)]
pub struct StatusPath {
    pub p_code: String,
    pub p_path: Option<String>,
    pub p_previous: Option<String>,
}

#[derive(Clone)]
pub struct StatusReport {
    pub p_branch: String,
    pub p_changes: RvList<StatusPath>,
    pub p_truncated: bool,
}

fn branch_line(repo: &Repository) -> Result<String, git2::Error> {
    let head = match repo.head() {
        Ok(head) => head,
        Err(error) if error.code() == git2::ErrorCode::UnbornBranch => {
            let symbolic = repo.find_reference("HEAD")?;
            let name = symbolic.symbolic_target()?.unwrap_or("HEAD");
            return Ok(format!(
                "No commits yet on {}",
                name.strip_prefix("refs/heads/").unwrap_or(name)
            ));
        }
        Err(error) => return Err(error),
    };
    if !head.is_branch() {
        return Ok("HEAD (no branch)".into());
    }
    let mut line = head.shorthand()?.to_owned();
    let Ok(upstream) = repo.branch_upstream_name(head.name()?) else {
        return Ok(line);
    };
    let Ok(full_name) = upstream.as_str() else {
        return Ok("unknown branch".into());
    };
    let short = full_name
        .strip_prefix("refs/remotes/")
        .or_else(|| full_name.strip_prefix("refs/heads/"))
        .unwrap_or(full_name);
    line.push_str("...");
    line.push_str(short);
    match repo.find_reference(full_name) {
        Ok(target) => {
            let (ahead, behind) = repo
                .graph_ahead_behind(head.peel_to_commit()?.id(), target.peel_to_commit()?.id())?;
            let mut counts = Vec::new();
            if ahead != 0 {
                counts.push(format!("ahead {ahead}"));
            }
            if behind != 0 {
                counts.push(format!("behind {behind}"));
            }
            if !counts.is_empty() {
                line.push_str(&format!(" [{}]", counts.join(", ")));
            }
        }
        Err(error) if error.code() == git2::ErrorCode::NotFound => line.push_str(" [gone]"),
        Err(error) => return Err(error),
    }
    Ok(line)
}

fn conflict_codes(repo: &Repository) -> Result<BTreeMap<Vec<u8>, u8>, git2::Error> {
    let mut stages = BTreeMap::<Vec<u8>, u8>::new();
    for group in repo.index()?.conflicts()? {
        let group = group?;
        for (bit, entry) in [(1, group.ancestor), (2, group.our), (4, group.their)] {
            if let Some(entry) = entry {
                *stages.entry(entry.path).or_default() |= bit;
            }
        }
    }
    Ok(stages)
}

fn worktree_report(repo: &Repository, limit: usize) -> Result<StatusReport, git2::Error> {
    let branch = branch_line(repo)?;
    let mut options = git2::StatusOptions::new();
    let config = repo.config()?;
    let rename = config
        .get_string("status.renames")
        .or_else(|_| config.get_string("diff.renames"))
        .map_or(true, |v| {
            !matches!(
                v.to_ascii_lowercase().as_str(),
                "false" | "no" | "off" | "0"
            )
        });
    options
        .include_untracked(true)
        .recurse_untracked_dirs(false)
        .include_ignored(false)
        .renames_head_to_index(rename)
        .no_refresh(true);
    let status = repo.statuses(Some(&mut options))?;
    let conflicts = if status.iter().any(|entry| entry.status().is_conflicted()) {
        conflict_codes(repo)?
    } else {
        BTreeMap::new()
    };
    let mut rows = Vec::new();
    for entry in status.iter() {
        let flags = entry.status();
        let mut destination = entry.path_bytes();
        let mut source = None;
        let untracked = flags == Status::WT_NEW;
        let code = if untracked {
            "??".to_owned()
        } else if flags.is_conflicted() {
            match conflicts.get(destination).copied() {
                Some(1) => "DD",
                Some(2) => "AU",
                Some(3) => "UD",
                Some(4) => "UA",
                Some(5) => "DU",
                Some(6) => "AA",
                _ => "UU",
            }
            .to_owned()
        } else {
            let index = if flags.is_index_renamed() {
                'R'
            } else if flags.is_index_new() {
                'A'
            } else if flags.is_index_deleted() {
                'D'
            } else if flags.is_index_typechange() {
                'T'
            } else if flags.is_index_modified() {
                'M'
            } else {
                ' '
            };
            let worktree = if flags.is_wt_deleted() {
                'D'
            } else if flags.is_wt_typechange() {
                'T'
            } else if flags.is_wt_modified() {
                'M'
            } else {
                ' '
            };
            if index == 'R' {
                if let Some(delta) = entry.head_to_index() {
                    destination = delta.new_file().path_bytes().unwrap_or(destination);
                    source = delta.old_file().path_bytes();
                }
            }
            format!("{index}{worktree}")
        };
        rows.push((
            untracked,
            destination.to_owned(),
            source.map(<[u8]>::to_vec),
            code,
        ));
    }
    rows.sort_unstable_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let mut used = 3 + branch.len() + 1;
    let mut truncated = used > limit;
    let mut changes = Vec::new();
    for (_, path, source, code) in rows {
        used = used.saturating_add(3 + path.len() + 1);
        if let Some(old) = &source {
            used = used.saturating_add(old.len() + 1);
        }
        if used > limit {
            truncated = true;
            break;
        }
        changes.push(StatusPath {
            p_code: code,
            p_path: std::str::from_utf8(&path).ok().map(str::to_owned),
            p_previous: source
                .as_deref()
                .and_then(|s| std::str::from_utf8(s).ok())
                .map(str::to_owned),
        });
    }
    Ok(StatusReport {
        p_branch: branch,
        p_changes: RvList::new(changes),
        p_truncated: truncated,
    })
}

pub fn rv_status_report(root: PathBuf, limit: u64) -> TaskFuture<Result<StatusReport, String>> {
    Box::pin(worker(move || {
        let repo = open_repository(&root).map_err(|e| e.to_string())?;
        worktree_report(&repo, usize::try_from(limit).unwrap_or(usize::MAX))
            .map_err(|e| e.to_string())
    }))
}
