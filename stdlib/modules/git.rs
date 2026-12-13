//! Read committed objects directly, including objects in packed and bare repositories.
#[path = "git_public.rs"]
mod public_transport;
use public_transport::ExternalTransport;
pub use public_transport::rv_sha256_checkout;
use git2::{ObjectType, Oid};
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub type Repository = Arc<Mutex<git2::Repository>>;

pub async fn rv_is_lfs_pointer(content: Arc<[u8]>) -> bool {
    content.starts_with(b"version https://git-lfs.github.com/spec/v1\n")
        && content
            .windows(b"oid sha256:".len())
            .any(|s| s == b"oid sha256:")
}

#[derive(Clone)]
pub struct Entry {
    pub p_path: String,
    pub p_valid: bool,
    pub p_oid: String,
    pub p_mode: u64,
}
#[derive(Clone)]
pub struct Snapshot {
    pub p_commit: String,
    pub p_entries: RvList<Entry>,
}

pub fn open_repository(path: &std::path::Path) -> Result<git2::Repository, git2::Error> {
    git2::Repository::open(path)
}

pub fn rv_open(path: PathBuf) -> TaskFuture<Result<Repository, String>> {
    Box::pin(worker(move || {
        open_repository(&path)
            .map(|repo| Arc::new(Mutex::new(repo)))
            .map_err(|e| format!("cannot open repository {}: {e}", path.display()))
    }))
}
pub fn rv_head(repo: Repository) -> TaskFuture<Result<Snapshot, String>> {
    snapshot(repo, None)
}

#[derive(Clone)]
pub struct TreeLimits {
    entries: u64,
    depth: usize,
    path: usize,
    paths: usize,
    tree: usize,
    trees: usize,
}
pub async fn rv_limits(
    entries: u64,
    depth: u64,
    path: u64,
    paths: u64,
    tree: u64,
    trees: u64,
) -> TreeLimits {
    let size = |v| usize::try_from(v).unwrap_or(usize::MAX);
    TreeLimits {
        entries,
        depth: size(depth),
        path: size(path),
        paths: size(paths),
        tree: size(tree),
        trees: size(trees),
    }
}
pub fn rv_bounded_head(
    repo: Repository,
    limits: TreeLimits,
) -> TaskFuture<Result<Snapshot, String>> {
    snapshot(repo, Some(limits))
}
fn snapshot(repo: Repository, limits: Option<TreeLimits>) -> TaskFuture<Result<Snapshot, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        let commit = repo
            .head()
            .and_then(|r| r.peel_to_commit())
            .map_err(|e| e.to_string())?;
        let odb = repo.odb().map_err(|e| e.to_string())?;
        let mut stack = vec![(Some(String::new()), commit.tree_id(), 0)];
        let mut entries = Vec::new();
        let (mut count, mut path_bytes, mut tree_bytes) = (0u64, 0usize, 0usize);
        while let Some((base, oid, depth)) = stack.pop() {
            if let Some(limit) = &limits {
                let (size, kind) = odb.read_header(oid).map_err(|e| e.to_string())?;
                tree_bytes = tree_bytes.saturating_add(size);
                if kind != ObjectType::Tree
                    || size > limit.tree
                    || tree_bytes > limit.trees
                    || depth > limit.depth
                {
                    return Err("Git tree exceeds configured traversal limits".into());
                }
            }
            let tree = repo.find_tree(oid).map_err(|e| e.to_string())?;
            for entry in &tree {
                count += 1;
                let name = entry.name().ok().filter(|s| {
                    !s.is_empty() && !s.contains(['/', '\\', '\0']) && *s != "." && *s != ".."
                });
                let path = base.as_ref().zip(name).map(|(base, name)| {
                    if base.is_empty() {
                        name.to_string()
                    } else {
                        format!("{base}/{name}")
                    }
                });
                if let Some(limit) = &limits {
                    let bytes = path.as_ref().map_or(0, String::len);
                    path_bytes = path_bytes.saturating_add(bytes);
                    if count > limit.entries || bytes > limit.path || path_bytes > limit.paths {
                        return Err("Git tree exceeds configured entry or path limits".into());
                    }
                } else if path.is_none()
                    || name.is_some_and(|s| {
                        s.as_bytes().get(1) == Some(&b':') && s.as_bytes()[0].is_ascii_alphabetic()
                    })
                {
                    return Err(format!("invalid path component in Git tree {oid}"));
                }
                if entry.kind() == Some(ObjectType::Tree) {
                    stack.push((path, entry.id(), depth + 1));
                } else {
                    entries.push(Entry {
                        p_valid: path.is_some(),
                        p_path: path.unwrap_or_default(),
                        p_oid: entry.id().to_string(),
                        p_mode: entry.filemode() as u64,
                    });
                }
            }
        }
        entries.sort_by(|a, b| a.p_path.cmp(&b.p_path));
        Ok(Snapshot {
            p_commit: commit.id().to_string(),
            p_entries: RvList::new(entries),
        })
    }))
}
pub fn rv_blob(repo: Repository, oid: String) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        let id = Oid::from_str(&oid).map_err(|e| e.to_string())?;
        let blob = repo.find_blob(id).map_err(|e| e.to_string())?;
        Ok(Arc::from(blob.content()))
    }))
}

pub fn rv_blob_size(repo: Repository, oid: String) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        let id = Oid::from_str(&oid).map_err(|e| e.to_string())?;
        let odb = repo.odb().map_err(|e| e.to_string())?;
        let (size, kind) = odb.read_header(id).map_err(|e| e.to_string())?;
        if kind != ObjectType::Blob {
            return Err("expected Git blob".into());
        }
        Ok(size as u64)
    }))
}

/// An explicitly granted HTTPS origin. Credentials are never embedded in the remote URL.
#[derive(Clone)]
pub struct HttpsCredentials {
    pub(crate) origin: url::Url,
    username: String,
    password: String,
}
impl HttpsCredentials {
    pub(crate) fn permits(&self, address: &str) -> bool {
        public_http(address)
            && url::Url::parse(address).is_ok_and(|u| u.origin() == self.origin.origin())
    }
    pub(crate) fn store_record(&self) -> Result<String, String> {
        let mut record = self.origin.clone();
        record
            .set_username(&self.username)
            .map_err(|_| "invalid credential origin")?;
        record
            .set_password(Some(&self.password))
            .map_err(|_| "invalid credential origin")?;
        Ok(format!("{record}\n"))
    }
}
pub async fn rv_https_credentials(
    origin: String,
    username: String,
    password: String,
) -> Result<HttpsCredentials, String> {
    let parsed = url::Url::parse(&origin).map_err(|_| "invalid Git credential origin")?;
    if !public_http(&origin)
        || parsed.scheme() != "https"
        || parsed.path() != "/"
        || username.is_empty()
        || password.is_empty()
        || username
            .chars()
            .chain(password.chars())
            .any(char::is_control)
    {
        return Err("expected an HTTPS origin and nonempty Git credentials".into());
    }
    Ok(HttpsCredentials {
        origin: parsed,
        username,
        password,
    })
}
#[derive(Clone)]
enum TransportAuth {
    Agent,
    Anonymous,
    Https(HttpsCredentials),
}
fn credentials(auth: TransportAuth) -> git2::RemoteCallbacks<'static> {
    let mut callbacks = git2::RemoteCallbacks::new();
    let mut tried = false;
    callbacks.credentials(move |address, user, allowed| match &auth {
        TransportAuth::Agent if !tried && allowed.contains(git2::CredentialType::SSH_KEY) => {
            tried = true;
            let user = user.unwrap_or("git");
            if let Some(path) = selected_ssh_identity().map_err(|e| git2::Error::from_str(&e))? {
                git2::Cred::ssh_key(user, None, &path, None)
            } else {
                git2::Cred::ssh_key_from_agent(user)
            }
        }
        TransportAuth::Https(pair)
            if pair.permits(address)
                && !tried
                && allowed.contains(git2::CredentialType::USER_PASS_PLAINTEXT) =>
        {
            tried = true;
            git2::Cred::userpass_plaintext(&pair.username, &pair.password)
        }
        _ => Err(git2::Error::from_str("remote authentication unavailable")),
    });
    callbacks
}

pub(crate) fn selected_ssh_identity() -> Result<Option<PathBuf>, String> {
    let Some(file) = std::env::var_os("RUSTV_SSH_IDENTITY_FILE") else {return Ok(None)};
    let path = std::fs::canonicalize(file).map_err(|e| format!("cannot open selected SSH identity: {e}"))?;
    let metadata = path.metadata().map_err(|e| e.to_string())?;
    #[cfg(unix)]
    let private = {
        use std::os::unix::fs::MetadataExt;
        metadata.uid() == rustix::process::geteuid().as_raw() && metadata.mode() & 0o077 == 0
    };
    #[cfg(windows)]
    let private = super::windows_private::owner_only(&path).map_err(|e| e.to_string())?;
    #[cfg(not(any(unix, windows)))]
    let private = false;
    if !metadata.is_file() || !private {
        return Err("the selected SSH identity must be an owner-only regular file".into());
    }
    Ok(Some(path))
}
fn fetch_options(auth: TransportAuth) -> git2::FetchOptions<'static> {
    let mut fetch = git2::FetchOptions::new();
    if !matches!(auth, TransportAuth::Agent) {
        fetch.follow_redirects(git2::RemoteRedirect::None);
    }
    fetch.remote_callbacks(credentials(auth));
    fetch
}
pub fn rv_clone(address: String, destination: PathBuf) -> TaskFuture<Result<(), String>> {
    clone_repository(address, destination, TransportAuth::Agent, None)
}
pub fn rv_clone_public(address: String, destination: PathBuf) -> TaskFuture<Result<(), String>> {
    clone_repository(address, destination, TransportAuth::Anonymous, None)
}
pub fn rv_clone_external(sdk: PathBuf, address: String, destination: PathBuf, exporting: bool, quiet: bool) -> TaskFuture<Result<(), String>> {
    clone_repository(address, destination, TransportAuth::Anonymous, Some(ExternalTransport { sdk, exporting, quiet }))
}
pub fn rv_clone_https(
    address: String,
    destination: PathBuf,
    credentials: HttpsCredentials,
) -> TaskFuture<Result<(), String>> {
    clone_repository(address, destination, TransportAuth::Https(credentials), None)
}
fn public_http(address: &str) -> bool {
    url::Url::parse(address).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
            && u.fragment().is_none()
            && u.query().is_none()
    })
}

// A selector outside the Unix mode bits, recognized by the SDK's libgit2 patch.
// Git asks the kernel for 0666 or 0777 according to each blob's executable bit.
// A standalone Cargo build of this crate can use stock libgit2. A zero
// override selects its ordinary per-entry defaults in that configuration.
const WORKTREE_CREATE_MODE: i32 = if option_env!("RUSTV_LIBGIT2_WORKTREE_MODES").is_some() {
    1 << 16
} else {
    0
};

fn clone_repository(
    address: String,
    destination: PathBuf,
    auth: TransportAuth,
    external: Option<ExternalTransport>,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        if let TransportAuth::Https(pair) = &auth {
            if !pair.permits(&address) {
                return Err("remote differs from the authorized Git credential origin".into());
            }
        }
        if matches!(auth, TransportAuth::Anonymous) && !public_http(&address) {
            return Err("expected an anonymous HTTP(S) remote".into());
        }
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let stage = tempfile::Builder::new()
            .prefix(".gitbox-clone-")
            .suffix(".partial")
            .tempdir_in(parent)
            .map_err(|e| e.to_string())?;
        let checkout = stage.path().join("checkout");
        let builtin = || {
            // Each attempt owns a fresh directory. A failed libgit2 operation can
            // leave refs or partially checked out files behind.
            let attempt = tempfile::Builder::new().prefix("attempt-").tempdir_in(stage.path())
                .map_err(|e| git2::Error::from_str(&e.to_string()))?;
            let mut options = git2::build::CheckoutBuilder::new();
            let public_https = matches!(auth, TransportAuth::Anonymous)
                && address.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"));
            if !public_https { options.file_perm(WORKTREE_CREATE_MODE).dir_perm(0o777); }
            let tree = attempt.path().join("checkout");
            std::fs::create_dir(&tree).map_err(|e| git2::Error::from_str(&e.to_string()))?;
            git2::build::RepoBuilder::new().fetch_options(fetch_options(auth.clone()))
                .with_checkout(options).clone(&address, &tree)?;
            std::fs::rename(tree, &checkout).map_err(|e| git2::Error::from_str(&e.to_string()))
        };
        if let Some(transport) = external {
            std::fs::create_dir(&checkout).map_err(|e|e.to_string())?;
            transport.transfer("clone", &address, &checkout, builtin)?;
        } else {
            builtin().map_err(|e|e.to_string())?;
        }
        #[cfg(any(target_os="linux", target_os="macos"))]
        rustix::fs::renameat_with(
            rustix::fs::CWD,
            &checkout,
            rustix::fs::CWD,
            &destination,
            rustix::fs::RenameFlags::NOREPLACE,
        )
        .map_err(|e| e.to_string())?;
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
            let from:Vec<_>=checkout.as_os_str().encode_wide().chain([0]).collect();
            let to:Vec<_>=destination.as_os_str().encode_wide().chain([0]).collect();
            // No REPLACE_EXISTING flag: a concurrent publisher retains its checkout.
            if unsafe {MoveFileExW(from.as_ptr(),to.as_ptr(),MOVEFILE_WRITE_THROUGH)}==0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
        #[cfg(not(any(target_os="linux",target_os="macos",windows)))]
        return Err("atomic checkout publication is unavailable on this target".into());
        Ok(())
    }))
}

fn update_preflight(
    repo: &git2::Repository,
    expected: Option<&str>,
) -> Result<Option<&'static str>, git2::Error> {
    if let Some(address) = expected {
        if repo.find_remote("origin")?.url()? != address {
            return Ok(Some("origin_mismatch"));
        }
    }
    let mut status = git2::StatusOptions::new();
    status.include_untracked(true).recurse_untracked_dirs(true);
    if repo.state() != git2::RepositoryState::Clean || !repo.statuses(Some(&mut status))?.is_empty()
    {
        return Ok(Some("dirty"));
    }
    if repo.head_detached()? {
        return Ok(Some("detached"));
    }
    Ok(None)
}

pub fn rv_update_status(repo: Repository, expected: String) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        update_preflight(&repo, (!expected.is_empty()).then_some(expected.as_str()))
            .map(|status| status.unwrap_or("ready").to_owned())
            .map_err(|e| e.to_string())
    }))
}
/// The fetched commit and checkout that were inspected before reporting a fast-forward.
#[derive(Clone)]
pub struct FetchedUpdate {
    pub p_status: String,
    plan: Option<FastForward>,
}

#[derive(Clone)]
struct FastForward {
    repo: Repository,
    branch: String,
    local: Oid,
    tracking: String,
    target: Oid,
    expected: Option<String>,
}

impl FetchedUpdate {
    fn unchanged(status: &str) -> Self {
        Self {
            p_status: status.into(),
            plan: None,
        }
    }
}

pub fn rv_fetch_update(repo: Repository) -> TaskFuture<Result<FetchedUpdate, String>> {
    fetch_update(repo, None, TransportAuth::Agent, None)
}

pub fn rv_fetch_update_at(repo: Repository, address: String) -> TaskFuture<Result<FetchedUpdate, String>> {
    fetch_update(repo, Some(address), TransportAuth::Agent, None)
}

pub fn rv_fetch_update_public(
    repo: Repository,
    address: String,
) -> TaskFuture<Result<FetchedUpdate, String>> {
    if !public_http(&address) {
        return Box::pin(async { Err("expected an anonymous HTTP(S) remote".into()) });
    }
    fetch_update(repo, Some(address), TransportAuth::Anonymous, None)
}

pub fn rv_fetch_external(sdk: PathBuf, repo: Repository, address: String, exporting: bool, quiet: bool) -> TaskFuture<Result<FetchedUpdate, String>> {
    if !public_http(&address) { return Box::pin(async {Err("expected an anonymous HTTP(S) remote".into())}); }
    fetch_update(repo, Some(address), TransportAuth::Anonymous, Some(ExternalTransport { sdk, exporting, quiet }))
}
pub fn rv_fetch_update_https(
    repo: Repository,
    address: String,
    pair: HttpsCredentials,
) -> TaskFuture<Result<FetchedUpdate, String>> {
    if !pair.permits(&address) {
        return Box::pin(async {
            Err("remote differs from the authorized Git credential origin".into())
        });
    }
    fetch_update(repo, Some(address), TransportAuth::Https(pair), None)
}

fn fetch_update(
    handle: Repository,
    expected: Option<String>,
    auth: TransportAuth,
    external: Option<ExternalTransport>,
) -> TaskFuture<Result<FetchedUpdate, String>> {
    Box::pin(worker(move || {
        let repo = handle.lock().map_err(|_| "repository unavailable")?;
        inspect_fetch(handle.clone(), &repo, expected, auth, external).map_err(|e| e.to_string())
    }))
}

fn inspect_fetch(
    handle: Repository,
    repo: &git2::Repository,
    expected: Option<String>,
    auth: TransportAuth,
    external: Option<ExternalTransport>,
) -> Result<FetchedUpdate, git2::Error> {
    if let Some(status) = update_preflight(repo, expected.as_deref())? {
        return Ok(FetchedUpdate::unchanged(status));
    }
    let head = repo.head()?;
    if !head.is_branch() {
        return Ok(FetchedUpdate::unchanged("detached"));
    }
    let branch = git2::Branch::wrap(head);
    let local = branch.get().peel_to_commit()?.id();
    let branch_ref = branch.get().name()?.to_owned();
    let configured = match repo.branch_upstream_remote(&branch_ref) {
        Ok(name) => Some(name),
        Err(err) if err.code() == git2::ErrorCode::NotFound => None,
        Err(err) => return Err(err),
    };
    let remote_name = match &configured {
        Some(name) => name.as_str()?,
        None => "origin",
    };
    let mut remote = repo.find_remote(remote_name)?;
    if let Some(address) = expected.as_deref() {
        if remote_name != "origin" || remote.url()? != address {
            return Ok(FetchedUpdate::unchanged("origin_mismatch"));
        }
    }
    let mut fetch = || {
        let mut options = fetch_options(auth.clone());
        options.prune(git2::FetchPrune::On);
        remote.fetch(&[] as &[&str], Some(&mut options), None)
    };
    if let (Some(transport), Some(address)) = (external, expected.as_deref()) {
        let path = repo.workdir().ok_or_else(|| git2::Error::from_str("expected a working tree"))?;
        transport.transfer("fetch", address, path, fetch).map_err(|e|git2::Error::from_str(&e))?;
    } else { fetch()?; }
    let upstream = match branch.upstream() {
        Ok(branch) => branch,
        Err(err) if err.code() == git2::ErrorCode::NotFound => {
            return Ok(FetchedUpdate::unchanged(&format!(
                "no_upstream {}",
                branch.get().shorthand()?
            )));
        }
        Err(err) => return Err(err),
    };
    let target = upstream.get().peel_to_commit()?.id();
    let (ahead, behind) = repo.graph_ahead_behind(local, target)?;
    if ahead != 0 {
        let state = if behind != 0 { "diverged" } else { "ahead" };
        return Ok(FetchedUpdate::unchanged(&format!(
            "{state} {}",
            upstream.get().shorthand()?
        )));
    }
    if behind == 0 {
        return Ok(FetchedUpdate::unchanged("up_to_date"));
    }
    Ok(FetchedUpdate {
        p_status: "behind".into(),
        plan: Some(FastForward {
            repo: handle,
            branch: branch_ref,
            local,
            tracking: upstream.get().name()?.into(),
            target,
            expected,
        }),
    })
}

fn apply_fetched(plan: &FastForward, repo: &git2::Repository) -> Result<String, git2::Error> {
    let mut transaction = repo.transaction()?;
    transaction.lock_ref("HEAD")?;
    transaction.lock_ref(&plan.branch)?;
    transaction.lock_ref(&plan.tracking)?;
    let current = repo.head()?;
    if current.name()? != plan.branch || current.target() != Some(plan.local) {
        return Err(git2::Error::from_str("branch changed during fetch"));
    }
    let upstream = git2::Branch::wrap(current).upstream()?;
    if upstream.get().name()? != plan.tracking || upstream.get().target() != Some(plan.target) {
        return Err(git2::Error::from_str("upstream changed during fetch"));
    }
    if let Some(status) = update_preflight(repo, plan.expected.as_deref())? {
        return Ok(status.into());
    }
    let target = repo.find_commit(plan.target)?;
    let mut options = git2::build::CheckoutBuilder::new();
    options
        .safe()
        .file_perm(WORKTREE_CREATE_MODE)
        .dir_perm(0o777);
    repo.checkout_tree(target.as_object(), Some(&mut options))?;
    transaction.set_target(&plan.branch, plan.target, None, "RustV fast-forward")?;
    transaction.commit()?;
    Ok("pulled".into())
}

pub fn rv_apply_update(update: FetchedUpdate) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let Some(plan) = update.plan else {
            return Ok(update.p_status);
        };
        let repo = plan.repo.lock().map_err(|_| "repository unavailable")?;
        apply_fetched(&plan, &repo).map_err(|e| e.to_string())
    }))
}

fn finish_update(
    fetched: TaskFuture<Result<FetchedUpdate, String>>,
) -> TaskFuture<Result<String, String>> {
    Box::pin(async move {
        let fetched = fetched.await?;
        // Combined API predates the detailed branch name in inspection results.
        if let Some((status, branch)) = fetched.p_status.split_once(' ') {
            return match status {
                "ahead" | "diverged" => Ok(status.into()),
                "no_upstream" => Err(format!("{branch} has no upstream")),
                _ => Err("unexpected fetch status".into()),
            };
        }
        rv_apply_update(fetched).await
    })
}

pub fn rv_update(repo: Repository) -> TaskFuture<Result<String, String>> {
    finish_update(rv_fetch_update(repo))
}
pub fn rv_update_public(repo: Repository, address: String) -> TaskFuture<Result<String, String>> {
    finish_update(rv_fetch_update_public(repo, address))
}
pub fn rv_update_https(
    repo: Repository,
    address: String,
    pair: HttpsCredentials,
) -> TaskFuture<Result<String, String>> {
    finish_update(rv_fetch_update_https(repo, address, pair))
}

pub fn rv_commit(repo: Repository) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        let commit = repo
            .head()
            .and_then(|r| r.peel_to_commit())
            .map_err(|e| e.to_string())?;
        Ok(commit.id().to_string())
    }))
}

/// Mirror all refs, including removals, to an explicitly selected backup.
pub fn rv_mirror(repo: Repository, destination: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        mirror_refs(&repo, &destination).map_err(|e| e.to_string())
    }))
}

fn mirror_refs(repo: &git2::Repository, destination: &str) -> Result<(), git2::Error> {
    use std::collections::BTreeSet;
    let mut local = BTreeSet::new();
    for reference in repo.references()? {
        let reference = reference?;
        let name = reference.name()?;
        if name.starts_with("refs/") {
            reference.resolve()?;
            local.insert(name.to_owned());
        }
    }
    let mut specs: Vec<String> = local.iter().map(|name| format!("+{name}:{name}")).collect();
    let mut remote = repo.remote_anonymous(destination)?;
    {
        let connection = remote.connect_auth(
            git2::Direction::Push,
            Some(credentials(TransportAuth::Agent)),
            None,
        )?;
        for reference in connection.list()? {
            let name = reference.name();
            if name.starts_with("refs/") && !name.ends_with("^{}") && !local.contains(name) {
                specs.push(format!(":{name}"));
            }
        }
    }
    if specs.is_empty() {
        return Ok(());
    }
    let mut callbacks = credentials(TransportAuth::Agent);
    callbacks.push_update_reference(|name, message| match message {
        Some(reason) => Err(git2::Error::from_str(&format!(
            "backup rejected {name}: {reason}"
        ))),
        None => Ok(()),
    });
    let mut options = git2::PushOptions::new();
    options.remote_callbacks(callbacks);
    remote.push(&specs, Some(&mut options))
}

/// Registered worktrees of one repository, including its primary checkout.
#[derive(Clone)]
pub struct WorktreeInfo {
    pub p_root: PathBuf,
    pub p_label: String,
    pub p_branch: Option<String>,
}
pub fn rv_worktrees(root: PathBuf) -> TaskFuture<Result<RvList<WorktreeInfo>, String>> {
    Box::pin(worker(move || {
        let seed = open_repository(&root).map_err(|e| e.to_string())?;
        let main = open_repository(seed.commondir()).map_err(|e| e.to_string())?;
        let mut roots = Vec::new();
        if let Some(path) = main.workdir() { roots.push(path.to_owned()); }
        let names = main.worktrees().map_err(|e| e.to_string())?;
        for name in names.iter().flatten().flatten() {
            if let Ok(tree) = main.find_worktree(name) { roots.push(tree.path().to_owned()); }
        }
        let mut entries = Vec::new();
        for worktree in roots {
            let Ok(worktree) = worktree.canonicalize() else { continue };
            let Ok(repo) = open_repository(&worktree) else { continue };
            let head = repo.head().ok();
            let branch = head.as_ref().and_then(|r| {
                if r.is_branch() { r.shorthand().ok().map(str::to_owned) }
                else { r.target().map(|oid| oid.to_string()[..12].to_owned()) }
            }).or_else(|| repo.find_reference("HEAD").ok()?.symbolic_target().ok()??
                .strip_prefix("refs/heads/").map(str::to_owned));
            let label = branch.clone().unwrap_or_else(|| worktree.file_name()
                .and_then(|s| s.to_str()).unwrap_or("detached").to_owned());
            entries.push(WorktreeInfo { p_root: worktree, p_label: label, p_branch: branch });
        }
        Ok(RvList::new(entries))
    }))
}

/// Workspace files visible to Git: index entries plus nonignored, untracked files.
pub fn rv_working_files(root: PathBuf) -> TaskFuture<Result<RvList<String>, String>> {
    Box::pin(worker(move || {
        use std::collections::BTreeSet;
        let repo = open_repository(&root).map_err(|e| e.to_string())?;
        let index = repo.index().map_err(|e| e.to_string())?;
        let mut paths = BTreeSet::new();
        for entry in index.iter() {
            if let Ok(name) = std::str::from_utf8(&entry.path) {
                paths.insert(name.to_owned());
            }
        }
        let mut options = git2::StatusOptions::new();
        options.include_untracked(true).recurse_untracked_dirs(true)
            .include_ignored(false).exclude_submodules(true);
        let status = repo.statuses(Some(&mut options)).map_err(|e| e.to_string())?;
        for entry in status.iter().filter(|e| e.status().contains(git2::Status::WT_NEW)) {
            if let Ok(path) = entry.path() {
                paths.insert(path.to_owned());
            }
        }
        Ok(RvList::new(paths.into_iter().collect()))
    }))
}

#[path = "git_status.rs"]
mod worktree_status;
pub use worktree_status::{rv_status_report, StatusPath, StatusReport};

#[path = "git_history.rs"]
mod history_query;
pub use history_query::{rv_history_paths, rv_history_commits, rv_literal_file_pattern, rv_changed_paths, rv_show_commit, rv_show_file, rv_blame_file, rv_pickaxe, rv_diff_paths, rv_diff_patch, GitText, HistoryPaths, HistoryCommits, HistoryEntry};

#[path = "git_versions.rs"]
mod version_query;
pub use version_query::{rv_version_refs, rv_snapshot_text, VersionRefs};

pub fn rv_head_commit(root: PathBuf) -> TaskFuture<Option<String>> {
    Box::pin(worker(move || {
        let repo = open_repository(&root).ok()?;
        let head = repo.head().ok()?.peel_to_commit().ok()?.id().to_string();
        Some(head)
    }))
}

pub use history_query::{rv_grep_tree, rv_tree_paths, GrepLine, GrepResult};
pub use history_query::{rv_engine_version,rv_status_v2,rv_tracked_paths,rv_grep_worktree};
pub use history_query::{rv_numstat_history, rv_path_commits, rv_commit_files, rv_files_between};
