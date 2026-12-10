//! Bounded Git history queries using the SDK's read-only Git engine.
use super::{RvList, TaskFuture, open_repository, worker};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct HistoryPaths {
    pub p_names: RvList<Option<String>>,
    pub p_truncated: bool,
}

#[derive(Clone)]
pub struct HistoryEntry {
    pub p_hash: String,
    pub p_date: String,
    pub p_author: String,
    pub p_subject: String,
}

#[derive(Clone)]
pub struct HistoryCommits {
    pub p_entries: RvList<HistoryEntry>,
    pub p_truncated: bool,
}

fn exact(path: &str) -> String {
    let basename = path.rfind('/').map_or(0, |i| i + 1);
    let mut pattern = ":(top,glob)".to_owned();
    for (offset, ch) in path.char_indices() {
        if offset == basename || matches!(ch, '\\' | '*' | '?' | '[' | ']') {
            pattern.push('\\');
        }
        pattern.push(ch);
    }
    pattern
}
pub async fn rv_literal_file_pattern(path: String) -> String {
    exact(&path)
}

fn read_bounded(pipe: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    pipe.take(limit.saturating_add(1) as u64)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn validate_revision(revision: &str) -> Result<(), String> {
    if revision.is_empty() || revision.starts_with('-') || revision.chars().any(char::is_control) {
        return Err("invalid Git revision".into());
    }
    Ok(())
}

const LIMIT: usize = 96 * 1024;

fn run(sdk: &Path, root: &Path, args: &[String], literal: bool) -> Result<(Vec<u8>, bool), String> {
    run_limited(sdk, root, args, literal, LIMIT)
}

fn run_limited(sdk: &Path, root: &Path, args: &[String], literal: bool, limit: usize) -> Result<(Vec<u8>, bool), String> {
    timed(sdk,root,args,literal,limit,Duration::from_secs(20))
}

fn timed(sdk:&Path, root:&Path, args:&[String], literal:bool, limit:usize, timeout:Duration) -> Result<(Vec<u8>,bool),String> {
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

pub(super) fn invoke(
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
    let git_dir = metadata.strip_prefix(&common)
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
        .args([
            "--work-tree=/work/tree",
            "--no-pager",
        ])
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
            pipe.by_ref().take(16384).read_to_end(&mut data)?;
            io::copy(&mut pipe, &mut io::sink())?;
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
        if revision != "--all" {
            validate_revision(&revision)?;
        }
        let mut args = vec![
            "log".into(),
            "--format=".to_owned(),
            "--name-only".into(),
            "--no-renames".into(),
            "-z".into(),
            revision.clone(),
            "--".into(),
        ];
        args.extend(path);
        return path_listing(run(&sdk, &root, &args, true)?);
    }))
}

fn path_listing((mut out, truncated): (Vec<u8>, bool)) -> Result<HistoryPaths, String> {
    if truncated && out.last() != Some(&0) {
        out.truncate(out.iter().rposition(|c| *c == 0).map_or(0, |i| i + 1));
    }
    let names = out
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|raw| std::str::from_utf8(raw).ok().map(str::to_owned))
        .collect();
    Ok(HistoryPaths {
        p_names: RvList::new(names),
        p_truncated: truncated,
    })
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
        validate_revision(&revision)?;
        let mut args = vec![
            "log".into(),
            "--no-decorate".into(),
            "--no-ext-diff".into(),
            "--no-textconv".into(),
            "--date=iso-strict".to_owned(),
            "--format=%H%x09%aI%x09%an%x09%s".into(),
            format!("--max-count={limit}"),
        ];
        if let Some(query) = query {
            args.extend([
                "--fixed-strings".into(),
                "--regexp-ignore-case".into(),
                format!("--grep={query}"),
            ]);
        }
        args.extend([revision.clone(), "--".into()]);
        args.extend(paths.elements().map(|p| exact(&p)));
        let (bytes, truncated) = run(&sdk, &root, &args, false)?;
        let text = String::from_utf8_lossy(&bytes);
        let entries = text
            .trim_end()
            .lines()
            .filter_map(|line| {
                let mut cols = line.splitn(4, '\t');
                Some(HistoryEntry {
                    p_hash: cols.next()?.to_owned(),
                    p_date: cols.next()?.to_owned(),
                    p_author: cols.next()?.to_owned(),
                    p_subject: cols.next()?.to_owned(),
                })
            })
            .collect();
        Ok(HistoryCommits {
            p_entries: RvList::new(entries),
            p_truncated: truncated,
        })
    }))
}

#[derive(Clone)]
pub struct GitText {
    pub p_content: String,
    pub p_truncated: bool,
}

fn words(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| (*s).to_owned()).collect()
}

fn text_output((bytes, truncated): (Vec<u8>, bool)) -> GitText {
    GitText {
        p_content: String::from_utf8_lossy(&bytes).trim_end().to_owned(),
        p_truncated: truncated,
    }
}

pub fn rv_changed_paths(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        validate_revision(&revision)?;
        let args = words(&[
            "diff-tree",
            "--root",
            "--no-commit-id",
            "--name-only",
            "--no-renames",
            "-m",
            "-z",
            "-r",
            &revision,
            "--",
        ]);
        path_listing(run(&sdk, &root, &args, true)?)
    }))
}

pub fn rv_show_commit(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    paths: RvList<String>,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        validate_revision(&revision)?;
        let repo = open_repository(&root).map_err(|e| e.to_string())?;
        if let Ok(object) = repo.revparse_single(&revision) {
            object
                .peel_to_commit()
                .map_err(|_| "revision must refer to a commit")?;
        }
        let mut args = words(&[
            "show",
            "--no-ext-diff",
            "--no-textconv",
            "--no-notes",
            "--no-renames",
            "--format=fuller",
        ]);
        if paths.elements().next().is_none() {
            args.push("--no-patch".into());
        }
        args.push(revision);
        args.push("--".into());
        args.extend(paths.elements().map(|p| exact(&p)));
        Ok(text_output(run(&sdk, &root, &args, false)?))
    }))
}

pub fn rv_show_file(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    path: String,
) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        validate_revision(&revision)?;
        let args = words(&["cat-file", "blob", &format!("{revision}:{path}")]);
        Ok(text_output(run(&sdk, &root, &args, true)?))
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
        validate_revision(&revision)?;
        let args = words(&[
            "blame",
            "--no-textconv",
            "--line-porcelain",
            &format!("-L{start},{end}"),
            &revision,
            "--",
            &path,
        ]);
        Ok(text_output(run(&sdk, &root, &args, true)?))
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
        if revision != "--all" {
            validate_revision(&revision)?;
        }
        let mut args = words(&[
            "log",
            "--no-decorate",
            "--no-ext-diff",
            "--no-textconv",
            "--date=iso-strict",
            "--format=%H%x09%aI%x09%an%x09%s",
            &format!("--max-count={limit}"),
            &format!("-S{query}"),
            &revision,
            "--",
        ]);
        args.extend(paths.elements().map(|p| exact(&p)));
        Ok(text_output(run(&sdk, &root, &args, false)?))
    }))
}

fn diff_args(
    scope: &str,
    base: &Option<String>,
    head: &Option<String>,
) -> Result<Vec<String>, String> {
    let mut args = words(&[
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--no-color",
        "--src-prefix=a/",
        "--dst-prefix=b/",
    ]);
    match scope {
        "working" => {}
        "staged" => args.push("--cached".into()),
        "commit" => {
            let base = base
                .as_deref()
                .ok_or("commit diff requires a base revision")?;
            let head = head.as_deref().unwrap_or("HEAD");
            validate_revision(base)?;
            validate_revision(head)?;
            args.extend(words(&[base, head]));
        }
        _ => return Err("invalid diff scope".into()),
    }
    Ok(args)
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
        let mut args = diff_args(&scope, &base, &head)?;
        args.extend(words(&["--name-only", "-z", "--"]));
        args.extend(path);
        path_listing(run(&sdk, &root, &args, true)?)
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
        let mut args = diff_args(&scope, &base, &head)?;
        if paths.elements().next().is_none() {
            return Err("diff requires at least one file".into());
        }
        args.extend(words(&[&format!("--unified={context}"), "--"]));
        args.extend(paths.elements().map(|p| exact(&p)));
        Ok(text_output(run(&sdk, &root, &args, false)?))
    }))
}

pub fn rv_tree_paths(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    path: Option<String>,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        validate_revision(&revision)?;
        let mut args = words(&["ls-tree", "-r", "--name-only", "-z", &revision, "--"]);
        args.extend(path);
        path_listing(run(&sdk, &root, &args, true)?)
    }))
}

#[derive(Clone)]
pub struct GrepLine {
    pub p_path: String,
    pub p_line: u64,
    pub p_content: String,
}

#[derive(Clone)]
pub struct GrepResult {
    pub p_entries: RvList<GrepLine>,
    pub p_truncated: bool,
}

pub fn rv_grep_tree(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    query: String,
    paths: RvList<String>,
) -> TaskFuture<Result<GrepResult, String>> {
    Box::pin(worker(move || {
        validate_revision(&revision)?;
        let mut args = words(&[
            "grep", "-z", "-n", "-I", "-i", "--full-name", "--fixed-strings", "-e", &query, &revision, "--",
        ]);
        if paths.elements().next().is_none() {
            return Err("grep requires at least one file".into());
        }
        args.extend(paths.elements());
        let (out, truncated) = match run(&sdk, &root, &args, true) {
            Err(e) if e == "no diagnostic output" => (Vec::new(), false),
            other => other?,
        };
        let prefix = format!("{revision}:");
        let lines = out.split(|c| *c == b'\n').filter_map(|record| {
            let mut fields = record.splitn(3, |c| *c == 0);
            let path = std::str::from_utf8(fields.next()?).ok()?;
            Some(GrepLine {
                p_path: path.strip_prefix(&prefix).unwrap_or(path).to_owned(),
                p_line: std::str::from_utf8(fields.next()?).ok()?.parse().ok()?,
                p_content: String::from_utf8_lossy(fields.next()?).into_owned(),
            })
        }).collect();
        Ok(GrepResult { p_entries: RvList::new(lines), p_truncated: truncated })
    }))
}

pub fn rv_engine_version(sdk: PathBuf) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let engine = sdk.join("engines");
        let lib = engine.join("usr/lib/x86_64-linux-gnu");
        let output = Command::new(lib.join("ld-linux-x86-64.so.2"))
            .env_clear().arg("--library-path").arg(lib)
            .arg(engine.join("usr/bin/git")).arg("--version")
            .output().map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }))
}


pub fn rv_status_v2(sdk: PathBuf, root: PathBuf, timeout_ms:u64) -> TaskFuture<Result<String,String>> {
    Box::pin(worker(move || {
        let args = words(&["status","--porcelain=v2","--branch","-z","--untracked-files=all"]);
        let (data, _) = timed(&sdk, &root, &args, false, 64 * 1024 * 1024, Duration::from_millis(timeout_ms.min(20000)))?;
        Ok(String::from_utf8_lossy(&data).trim_end().to_owned())
    }))
}

/// Human-readable NUL-separated commit and numstat records for exact files.
pub fn rv_numstat_history(
    sdk: PathBuf,
    root: PathBuf,
    revision: String,
    paths: RvList<String>,
    limit: u64,
) -> TaskFuture<Result<HistoryPaths, String>> {
    Box::pin(worker(move || {
        validate_revision(&revision)?;
        if paths.elements().next().is_none() { return Err("numstat requires at least one file".into()); }
        let mut args = words(&["log", "--no-merges", "--no-ext-diff", "--no-textconv", "--no-renames",
            "--format=commit%x09%H%x09%an%x00", "--numstat", "-z", &format!("--max-count={limit}"),
            &revision, "--"]);
        args.extend(paths.elements().map(|p| exact(&p)));
        path_listing(run_limited(&sdk, &root, &args, false, 8 * LIMIT)?)
    }))
}
pub fn rv_path_commits(sdk: PathBuf, root: PathBuf, revision: String, path: String, limit: u64) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        validate_revision(&revision)?;
        let args = words(&["log", "--format=%H", &format!("--max-count={limit}"), &revision, "--", &path]);
        Ok(text_output(run_limited(&sdk, &root, &args, true, 16 * 1024)?))
    }))
}
pub fn rv_commit_files(sdk: PathBuf, root: PathBuf, revision: String) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        validate_revision(&revision)?;
        let args = words(&["show", "--no-ext-diff", "--no-textconv", "--format=", "--name-only", "--no-renames", &revision, "--"]);
        Ok(text_output(run(&sdk, &root, &args, true)?))
    }))
}
pub fn rv_files_between(sdk: PathBuf, root: PathBuf, base: String, head: String) -> TaskFuture<Result<GitText, String>> {
    Box::pin(worker(move || {
        validate_revision(&base)?;
        validate_revision(&head)?;
        let args = words(&["diff", "--no-ext-diff", "--no-textconv", "--name-only", &base, &head, "--"]);
        Ok(text_output(run(&sdk, &root, &args, true)?))
    }))
}

pub fn rv_tracked_paths(sdk:PathBuf,root:PathBuf,timeout_ms:u64) -> TaskFuture<Result<HistoryPaths,String>> {
    Box::pin(worker(move || {
        let args=words(&["ls-files","--cached","-z","--"]);
        let (data,truncated)=timed(&sdk,&root,&args,true,LIMIT,Duration::from_millis(timeout_ms.min(20000)))?;
        let mut names=Vec::new();
        for part in data.split_inclusive(|b|*b==0) {
            if let Some(raw)=part.strip_suffix(&[0]) {
                names.push(std::str::from_utf8(raw).ok().map(str::to_owned));
            }
        }
        Ok(HistoryPaths{p_names:RvList::new(names),p_truncated:truncated})
    }))
}
pub fn rv_grep_worktree(sdk:PathBuf, root:PathBuf, terms:RvList<String>, paths:RvList<String>, timeout_ms:u64) -> TaskFuture<Result<GrepResult,String>> {
    Box::pin(worker(move || {
        let mut args=words(&["grep","-z","-n","-I","-i","-F"]);
        if terms.len()==0 || paths.len()==0 {return Ok(GrepResult{p_entries:RvList::new(Vec::new()),p_truncated:false});}
        for term in terms.elements() {args.push("-e".into());args.push(term);}
        args.push("--".into());args.extend(paths.elements());
        let (out,truncated)=match timed(&sdk,&root,&args,true,LIMIT,Duration::from_millis(timeout_ms.min(20000))) {
            Err(e) if e=="no diagnostic output" => (Vec::new(),false),
            other=>other?,
        };
        let entries=out.split(|b|*b==b'\n').filter_map(|record|{
            let mut fields=record.splitn(3,|b|*b==0);
            let path=std::str::from_utf8(fields.next()?).ok()?.to_owned();
            let line=std::str::from_utf8(fields.next()?).ok()?.parse().ok()?;
            Some(GrepLine{p_path:path,p_line:line,p_content:String::from_utf8_lossy(fields.next()?).into_owned()})
        }).collect();
        Ok(GrepResult{p_entries:RvList::new(entries),p_truncated:truncated})
    }))
}
