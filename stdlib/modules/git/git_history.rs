// SPDX-License-Identifier: GPL-3.0-only
//! Bounded Git history queries using the SDK's read-only Git engine.
use super::{open_repository, worker, RvList, TaskFuture};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

include!(concat!(env!("RUSTV_CORE_DIR"), "/git_history.rs"));
pub type HistoryEntry = rustv::rv_HistoryEntry;
pub type GitText = rustv::rv_GitText;
pub type GrepLine = rustv::rv_GrepLine;

#[derive(Clone)]
pub struct HistoryPaths {
    pub p_names: RvList<Option<String>>,
    pub p_truncated: bool,
}
impl From<rustv::rv_HistoryPaths> for HistoryPaths {
    fn from(value: rustv::rv_HistoryPaths) -> Self {
        Self {
            p_names: RvList::from_shared(value.p_names.into_shared()),
            p_truncated: value.p_truncated,
        }
    }
}
#[derive(Clone)]
pub struct HistoryCommits {
    pub p_entries: RvList<HistoryEntry>,
    pub p_truncated: bool,
}
impl From<rustv::rv_HistoryCommits> for HistoryCommits {
    fn from(value: rustv::rv_HistoryCommits) -> Self {
        Self {
            p_entries: RvList::from_shared(value.p_entries.into_shared()),
            p_truncated: value.p_truncated,
        }
    }
}
#[derive(Clone)]
pub struct GrepResult {
    pub p_entries: RvList<GrepLine>,
    pub p_truncated: bool,
}
impl From<rustv::rv_GrepResult> for GrepResult {
    fn from(value: rustv::rv_GrepResult) -> Self {
        Self {
            p_entries: RvList::from_shared(value.p_entries.into_shared()),
            p_truncated: value.p_truncated,
        }
    }
}
#[derive(Clone)]
pub struct VersionRefs {
    pub p_description: Option<String>,
    pub p_tags: RvList<String>,
}
impl From<rustv::rv_VersionRefs> for VersionRefs {
    fn from(value: rustv::rv_VersionRefs) -> Self {
        Self {
            p_tags: RvList::from_shared(value.p_tags.into_shared()),
            p_description: value.p_description,
        }
    }
}

mod host {
    use super::*;
    use std::sync::Arc;

    pub(super) fn rv_query(
        sdk: PathBuf,
        root: PathBuf,
        argv: rustv::RvList<String>,
        literal: bool,
        size: u64,
        delay: u64,
    ) -> Result<(Arc<[u8]>, bool), String> {
        let (data, clipped) = timed(
            &sdk,
            &root,
            argv.as_slice(),
            literal,
            size as usize,
            Duration::from_millis(delay),
        )?;
        Ok((data.into(), clipped))
    }

    pub(super) fn rv_check_commit(root: PathBuf, revision: String) -> Result<(), String> {
        let repo = open_repository(&root).map_err(|e| e.to_string())?;
        if let Ok(object) = repo.revparse_single(&revision) {
            object
                .peel_to_commit()
                .map_err(|_| "revision must refer to a commit")?;
        }
        Ok(())
    }

    pub(super) fn rv_version(sdk: PathBuf) -> Result<(bool, Arc<[u8]>, Arc<[u8]>), String> {
        let engine = sdk.join("engines");
        let lib = engine.join("usr/lib/x86_64-linux-gnu");
        let output = Command::new(lib.join("ld-linux-x86-64.so.2"))
            .env_clear()
            .arg("--library-path")
            .arg(lib)
            .arg(engine.join("usr/bin/git"))
            .arg("--version")
            .output()
            .map_err(|e| e.to_string())?;
        Ok((
            output.status.success(),
            output.stdout.into(),
            output.stderr.into(),
        ))
    }
}

pub async fn rv_literal_file_pattern(path: String) -> String {
    rustv::rv_literal_file_pattern(path)
}

pub async fn rv_is_lfs_pointer(content: std::sync::Arc<[u8]>) -> bool {
    rustv::rv_is_lfs_pointer(content)
}

pub fn rv_version_refs(sdk: PathBuf, root: PathBuf) -> TaskFuture<VersionRefs> {
    Box::pin(worker(move || rustv::rv_version_refs(sdk, root).into()))
}

fn read_bounded(pipe: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    crate::io::read_prefix(pipe, limit.saturating_add(1) as u64, &mut bytes)?;
    Ok(bytes)
}

fn words(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| (*s).to_owned()).collect()
}

fn timed(
    sdk: &Path,
    root: &Path,
    args: &[String],
    literal: bool,
    limit: usize,
    timeout: Duration,
) -> Result<(Vec<u8>, bool), String> {
    let deadline = Instant::now() + timeout;
    let mut overrides = Vec::new();
    if matches!(
        args.first().map(String::as_str),
        Some("status" | "show" | "diff" | "blame" | "grep")
    ) {
        let query = words(&[
            "config",
            "--null",
            "--name-only",
            "--get-regexp",
            r"^filter\..*\.(clean|smudge|process|required)$",
        ]);
        let result = invoke(sdk, root, &query, true, &[], 64 * 1024, deadline);
        match result {
            Ok((_, true)) => return Err("Git filter configuration exceeds the safety limit".into()),
            Ok((names, false)) => {
                for name in names.split(|c| *c == 0).filter(|name| !name.is_empty()) {
                    let name = std::str::from_utf8(name)
                        .map_err(|_| "cannot safely disable a non-UTF-8 Git filter name")?;
                    let value = if name.ends_with(".required") {
                        "false"
                    } else {
                        ""
                    };
                    overrides.push(format!("{name}={value}"));
                }
            }
            Err(e) if e == "no diagnostic output" => {}
            Err(e) => return Err(e),
        }
    }
    invoke(sdk, root, args, literal, &overrides, limit, deadline)
}

fn invoke(
    sdk: &Path,
    root: &Path,
    args: &[String],
    literal: bool,
    overrides: &[String],
    limit: usize,
    deadline: Instant,
) -> Result<(Vec<u8>, bool), String> {
    let repo = open_repository(root).map_err(|e| e.to_string())?;
    // Linked worktrees resolve their private refs relative to the shared Git
    // directory. Preserve that layout inside the read-only engine mount.
    let metadata = repo.path().canonicalize().map_err(|e| e.to_string())?;
    let common = repo.commondir().canonicalize().map_err(|e| e.to_string())?;
    let git_dir = metadata
        .strip_prefix(&common)
        .map(|relative| Path::new("/work/common").join(relative))
        .unwrap_or_else(|_| PathBuf::from("/work/meta"));
    let engine = sdk.join("engines");
    let lib = engine.join("usr/lib/x86_64-linux-gnu");
    let mut command = Command::new(lib.join("ld-linux-x86-64.so.2"));
    command
        .env_clear()
        .arg("--library-path")
        .arg(&lib)
        .arg(engine.join("usr/bin/bwrap"))
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--ro-bind",
        ])
        .arg(&engine)
        .arg("/")
        .args([
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--tmpfs",
            "/tmp",
            "--tmpfs",
            "/work",
            "--ro-bind",
        ])
        .arg(root)
        .arg("/work/tree")
        .arg("--ro-bind")
        .arg(repo.path())
        .arg("/work/meta")
        .arg("--ro-bind")
        .arg(repo.commondir())
        .arg("/work/common")
        .args([
            "--chdir",
            "/work/tree",
            "--setenv",
            "HOME",
            "/tmp",
            "--setenv",
            "LANG",
            "C",
            "--setenv",
            "GIT_OPTIONAL_LOCKS",
            "0",
            "--setenv",
            "GIT_NO_LAZY_FETCH",
            "1",
            "--setenv",
            "GIT_ALLOW_PROTOCOL",
            "",
            "--setenv",
            "GIT_TERMINAL_PROMPT",
            "0",
            "--setenv",
            "GIT_ATTR_NOSYSTEM",
            "1",
            "--setenv",
            "GIT_CONFIG_NOSYSTEM",
            "1",
            "--setenv",
            "GIT_COMMON_DIR",
            "/work/common",
            "/usr/bin/git",
        ])
        .arg(format!("--git-dir={}", git_dir.display()))
        .args(["--work-tree=/work/tree", "--no-pager"])
        .arg(if literal {
            "--literal-pathspecs"
        } else {
            "--no-literal-pathspecs"
        })
        .args([
            "-c",
            "safe.directory=/work/tree",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "protocol.allow=never",
            "-c",
            "log.showSignature=false",
            "-c",
            "color.ui=false",
        ]);
    for setting in overrides {
        command.arg("-c").arg(setting);
    }
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|e| format!("cannot run SDK Git engine: {e}"))?;
    let out = child.stdout.take().expect("piped stdout");
    let err = child.stderr.take().expect("piped stderr");
    let (status, timed_out, mut stdout, stderr) = thread::scope(|scope| -> Result<_, String> {
        let output = scope.spawn(move || read_bounded(out, limit));
        let diagnostic = scope.spawn(move || {
            let mut data = Vec::new();
            let mut pipe = err;
            crate::io::read_prefix(&mut pipe, 16384, &mut data)?;
            crate::io::drain_input(&mut pipe, u64::MAX)?;
            Ok::<_, io::Error>(data)
        });
        let (status, timed_out) = loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                break (status, false);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                break (child.wait().map_err(|e| e.to_string())?, true);
            }
            thread::sleep(Duration::from_millis(10));
        };
        let bytes = output
            .join()
            .map_err(|_| "Git stdout reader failed")?
            .map_err(|e| e.to_string())?;
        let errs = diagnostic
            .join()
            .map_err(|_| "Git stderr reader failed")?
            .map_err(|e| e.to_string())?;
        Ok((status, timed_out, bytes, errs))
    })?;
    if timed_out {
        return Err("git command timed out after 20000 milliseconds".into());
    }
    let truncated = stdout.len() > limit;
    if truncated {
        stdout.truncate(limit);
    }
    if !status.success() && !truncated {
        let raw = if stderr.is_empty() { &stdout } else { &stderr };
        let text = String::from_utf8_lossy(raw).trim().to_owned();
        return Err(if text.is_empty() {
            "no diagnostic output".into()
        } else {
            text
        });
    }
    Ok((stdout, truncated))
}

pub fn rv_history_paths(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    path: Option<String>,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        rustv::rv_history_paths(sdk, root, revision, path).map(Into::into)
    }))
}

pub fn rv_history_commits(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    paths: RvList<String>,
    query: Option<String>,
    limit: u64,
) -> TaskFuture<Result<HistoryCommits, String>> {
    Box::pin(worker(move || {
        rustv::rv_history_commits(
            sdk,
            root,
            revision,
            rustv::RvList::from_shared(paths.into_shared()),
            query,
            limit,
        )
        .map(Into::into)
    }))
}

pub fn rv_changed_paths(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        rustv::rv_changed_paths(sdk, root, revision).map(Into::into)
    }))
}

pub fn rv_show_commit(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    paths: RvList<String>,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        rustv::rv_show_commit(
            sdk,
            root,
            revision,
            rustv::RvList::from_shared(paths.into_shared()),
        )
    }))
}

pub fn rv_show_file(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    path: String,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        rustv::rv_show_file(sdk, root, revision, path)
    }))
}

pub fn rv_blame_file(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    path: String,
    start: u64,
    end: u64,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        rustv::rv_blame_file(sdk, root, revision, path, start, end)
    }))
}

pub fn rv_pickaxe(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    query: String,
    limit: u64,
    paths: RvList<String>,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        rustv::rv_pickaxe(
            sdk,
            root,
            revision,
            query,
            limit,
            rustv::RvList::from_shared(paths.into_shared()),
        )
    }))
}

pub fn rv_diff_paths(
    sdk: PathBuf,
    root: PathBuf,
    scope: String,
    base: Option<String>,
    head: Option<String>,
    path: Option<String>,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        rustv::rv_diff_paths(sdk, root, scope, base, head, path).map(Into::into)
    }))
}

pub fn rv_diff_patch(
    sdk: PathBuf,
    root: PathBuf,
    scope: String,
    base: Option<String>,
    head: Option<String>,
    context: u64,
    paths: RvList<String>,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        rustv::rv_diff_patch(
            sdk,
            root,
            scope,
            base,
            head,
            context,
            rustv::RvList::from_shared(paths.into_shared()),
        )
    }))
}

pub fn rv_tree_paths(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    path: Option<String>,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        rustv::rv_tree_paths(sdk, root, revision, path).map(Into::into)
    }))
}

pub fn rv_grep_tree(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    query: String,
    paths: RvList<String>,
) -> TaskFuture<Result<GrepResult, String>> {
    Box::pin(worker(move || {
        rustv::rv_grep_tree(
            sdk,
            root,
            revision,
            query,
            rustv::RvList::from_shared(paths.into_shared()),
        )
        .map(Into::into)
    }))
}

pub fn rv_engine_version(sdk: PathBuf) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || rustv::rv_engine_version(sdk)))
}

pub fn rv_status_v2(
    sdk: PathBuf,
    root: PathBuf,
    timeout_ms: u64,
) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || rustv::rv_status_v2(sdk, root, timeout_ms)))
}

pub fn rv_numstat_history(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    paths: RvList<String>,
    limit: u64,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        rustv::rv_numstat_history(
            sdk,
            root,
            revision,
            rustv::RvList::from_shared(paths.into_shared()),
            limit,
        )
        .map(Into::into)
    }))
}

pub fn rv_path_commits(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    path: String,
    limit: u64,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        rustv::rv_path_commits(sdk, root, revision, path, limit)
    }))
}

pub fn rv_commit_files(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || rustv::rv_commit_files(sdk, root, revision)))
}

pub fn rv_files_between(
    sdk: PathBuf,
    root: PathBuf,
    base: String,
    head: String,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        rustv::rv_files_between(sdk, root, base, head)
    }))
}

pub fn rv_tracked_paths(
    sdk: PathBuf,
    root: PathBuf,
    timeout_ms: u64,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        rustv::rv_tracked_paths(sdk, root, timeout_ms).map(Into::into)
    }))
}

pub fn rv_grep_worktree(
    sdk: PathBuf,
    root: PathBuf,
    terms: RvList<String>,
    paths: RvList<String>,
    timeout_ms: u64,
) -> TaskFuture<Result<GrepResult, String>> {
    Box::pin(worker(move || {
        rustv::rv_grep_worktree(
            sdk,
            root,
            rustv::RvList::from_shared(terms.into_shared()),
            rustv::RvList::from_shared(paths.into_shared()),
            timeout_ms,
        )
        .map(Into::into)
    }))
}
