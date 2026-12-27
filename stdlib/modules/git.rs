//! Read committed objects directly, including objects in packed and bare repositories.
#[path = "git/git_public.rs"]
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

pub fn open_repository(path: &std::path::Path) -> Result<git2::Repository, git2::Error> {
    git2::Repository::open(path)
}

pub fn rv_open(path: PathBuf) -> TaskFuture<Result<Repository, String>> {
    Box::pin(worker(move || {
        let repo = open_repository(&path)
            .map(|repo| Arc::new(Mutex::new(repo)))
            .map_err(|e| e.to_string());
        rustv::rv_open(repo, || path.display().to_string())
    }))
}
include!(concat!(env!("RUSTV_CORE_DIR"), "/git_tree.rs"));
pub type TreeLimits = rustv::rv__Limits;
pub type Entry = rustv::rv_Entry;
#[derive(Clone)]
pub struct Snapshot {
    pub p_commit: String,
    pub p_entries: RvList<Entry>,
}

pub async fn rv_limits(
    entries: u64,
    depth: u64,
    path: u64,
    paths: u64,
    tree: u64,
    trees: u64,
) -> TreeLimits {
    rustv::rv_limits(entries, depth, path, paths, tree, trees)
}
pub fn rv_head(repo: Repository) -> TaskFuture<Result<Snapshot, String>> {
    snapshot(repo, None)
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
        let error = |e: git2::Error| e.to_string();
        let head = repo
            .head()
            .and_then(|r| r.peel_to_commit())
            .map_err(error)?;
        let commit = rustv::rv_commit(Arc::from(head.id().as_bytes()));
        let root = head.tree_id().to_string();
        let mut tree = None;
        let mut index = 0;
        // A borrowed libgit2 tree never escapes the worker. No subtree
        // is collected in advance of the caller's entry and path limits.
        let next = |id: Option<String>| -> Result<Option<rustv::rv__Child>, String> {
            if let Some(id) = id {
                tree = Some(
                    repo.find_tree(Oid::from_str(&id).map_err(error)?)
                        .map_err(error)?,
                );
                index = 0;
            }
            let current = tree.as_ref().ok_or("missing Git tree cursor")?;
            let Some(entry) = current.get(index) else {
                return Ok(None);
            };
            index += 1;
            Ok(Some(rustv::rv__Child {
                p_name: entry.name().ok().map(str::to_owned),
                p_oid: entry.id().to_string(),
                p_mode: entry.filemode() as u64,
                p_directory: entry.kind() == Some(ObjectType::Tree),
            }))
        };
        let value = if let Some(limit) = limits {
            let odb = repo.odb().map_err(error)?;
            let header = |id: String| {
                let (size, kind) = odb
                    .read_header(Oid::from_str(&id).map_err(error)?)
                    .map_err(error)?;
                Ok((size as u64, kind == ObjectType::Tree))
            };
            rustv::rv_bounded_head(commit, root, limit, header, next)?
        } else {
            rustv::rv_head(commit, root, next)?
        };
        Ok(Snapshot {
            p_commit: value.p_commit,
            p_entries: RvList::from_shared(value.p_entries.into_shared()),
        })
    }))
}

pub fn rv_blob(repo: Repository, oid: String) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        rustv::rv_blob(
            oid,
            |key| {
                let id = Oid::from_bytes(&key).map_err(|e| e.to_string())?;
                let blob = repo.find_blob(id).map_err(|e| e.to_string())?;
                Ok(Arc::from(blob.content()))
            },
            |issue| {
                git2::Error::new(
                    git2::ErrorCode::GenericError,
                    git2::ErrorClass::Invalid,
                    format!("unable to parse OID - {issue}"),
                )
                .to_string()
            },
        )
    }))
}

pub fn rv_blob_size(repo: Repository, oid: String) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        rustv::rv_blob_size(oid, |key| {
            let id = Oid::from_str(&key).map_err(|e| e.to_string())?;
            let odb = repo.odb().map_err(|e| e.to_string())?;
            let (size, kind) = odb.read_header(id).map_err(|e| e.to_string())?;
            Ok((size as u64, kind == ObjectType::Blob))
        })
    }))
}

/// An explicitly granted HTTPS origin. Credentials are never embedded in the remote URL.
#[derive(Clone)]
pub struct HttpsCredentials {
    origin: crate::url::Value,
    username: String,
    password: String,
}

fn endpoint(value: &crate::url::Value) -> rustv::rv__Remote {
    rustv::rv__Remote(
        value.p_scheme.clone(),
        value.p_hostname.clone(),
        value.p_port,
        value.p_path == "/",
        value.p_username.is_empty() && value.p_password.is_empty()
            && value.p_query.is_none() && value.p_fragment.is_none(),
    )
}

fn parsed_remote(address: &str) -> Option<rustv::rv__Remote> {
    crate::url::rustv::rv_parse(address.into()).ok().as_ref().map(endpoint)
}

// Use the transport's own parser independently of the SDK parser.
fn transport_remote(address: &str) -> Option<rustv::rv__Remote> {
    let wire = url::Url::parse(address).ok()?;
    Some(rustv::rv__Remote(
        wire.scheme().into(),
        wire.host_str()?.into(),
        wire.port().map(u64::from),
        wire.path() == "/",
        wire.username().is_empty() && wire.password().is_none()
            && wire.query().is_none() && wire.fragment().is_none(),
    ))
}

impl HttpsCredentials {
    pub(crate) fn permits(&self, address: &str) -> bool {
        rustv::rv__permits(endpoint(&self.origin), parsed_remote(address), || {
            transport_remote(address)
        })
    }
    pub(crate) fn store_record(&self) -> Result<String, String> {
        let record = crate::url::rustv::rv__url_credentials(
            self.origin.clone(), self.username.clone(), self.password.clone(),
        );
        Ok(format!("{record}\n"))
    }
}
pub async fn rv_https_credentials(
    origin: String,
    username: String,
    password: String,
) -> Result<HttpsCredentials, String> {
    let parsed = crate::url::rustv::rv_parse(origin.clone()).ok();
    rustv::rv_https_credentials(
        parsed.as_ref().map(endpoint),
        || transport_remote(&origin),
        username.clone(),
        password.clone(),
    )?;
    Ok(HttpsCredentials {
        origin: parsed.ok_or("invalid Git credential origin")?,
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
    let private = crate::private_state::owner_only(&metadata);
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
    rustv::rv__public_http(parsed_remote(address), || transport_remote(address))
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
        let public_https = match &auth {
            TransportAuth::Agent => false,
            TransportAuth::Anonymous => rustv::rv_clone_public(address.clone(), public_http(&address))?,
            TransportAuth::Https(pair) => rustv::rv_clone_https(pair.permits(&address))?,
        };
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let stage = rustv_temp::Entry::directory_with_suffix(parent, ".gitbox-clone-", ".partial")
            .map_err(|e| e.to_string())?;
        let checkout = stage.path().join("checkout");
        let builtin = || {
            // Each attempt owns a fresh directory. A failed libgit2 operation can
            // leave refs or partially checked out files behind.
            let attempt = rustv_temp::Entry::directory(stage.path(), "attempt-")
                .map_err(|e| git2::Error::from_str(&e.to_string()))?;
            let mut options = git2::build::CheckoutBuilder::new();
            if !public_https { options.file_perm(WORKTREE_CREATE_MODE).dir_perm(0o777); }
            let tree = attempt.path().join("checkout");
            std::fs::create_dir(&tree).map_err(|e| git2::Error::from_str(&e.to_string()))?;
            git2::build::RepoBuilder::new().fetch_options(fetch_options(auth.clone()))
                .with_checkout(options).clone(&address, &tree)?;
            std::fs::rename(tree, &checkout).map_err(|e| git2::Error::from_str(&e.to_string()))
        };
        rustv::rv_clone(
            || {
                if let Some(transport) = &external {
                    std::fs::create_dir(&checkout).map_err(|e| e.to_string())?;
                    transport.transfer(true, &address, &checkout, builtin)
                } else {
                    builtin().map_err(|e| e.to_string())
                }
            },
            || super::fs_directory::publish_new(&checkout, &destination).map_err(|e| e.to_string()),
        )
    }))
}

fn update_preflight(
    repo: &git2::Repository,
    expected: Option<&str>,
) -> Result<String, git2::Error> {
    use rustv::rv__Inspect as Inspect;
    let check = |step| -> Result<bool, git2::Error> {
        match step {
            Inspect::v_Origin => Ok(Some(repo.find_remote("origin")?.url()?) == expected),
            Inspect::v_Idle => Ok(repo.state() == git2::RepositoryState::Clean),
            Inspect::v_Unchanged => {
                let mut status = git2::StatusOptions::new();
                status.include_untracked(true).recurse_untracked_dirs(true);
                Ok(repo.statuses(Some(&mut status))?.is_empty())
            }
            Inspect::v_Detached => repo.head_detached(),
        }
    };
    rustv::rv_update_status(expected.is_some(), |step| check(step).map_err(|e| e.to_string()))
        .map_err(|issue| git2::Error::from_str(&issue))
}

pub fn rv_update_status(repo: Repository, expected: String) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        update_preflight(&repo, (!expected.is_empty()).then_some(expected.as_str()))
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
    if let Err(issue) = checked_public_fetch(&address) {
        return Box::pin(async move { Err(issue) });
    }
    fetch_update(repo, Some(address), TransportAuth::Anonymous, None)
}

fn checked_public_fetch(address: &str) -> Result<(), String> {
    rustv::rv_fetch_update_public(parsed_remote(address), || transport_remote(address))
}

pub fn rv_fetch_external(
    sdk: PathBuf,
    repo: Repository,
    address: String,
    exporting: bool,
    quiet: bool,
) -> TaskFuture<Result<FetchedUpdate, String>> {
    if let Err(issue) = checked_public_fetch(&address) {
        return Box::pin(async move { Err(issue) });
    }
    let external = ExternalTransport { sdk, exporting, quiet };
    fetch_update(repo, Some(address), TransportAuth::Anonymous, Some(external))
}

pub fn rv_fetch_update_https(
    repo: Repository,
    address: String,
    pair: HttpsCredentials,
) -> TaskFuture<Result<FetchedUpdate, String>> {
    let result = rustv::rv_fetch_update_https(endpoint(&pair.origin), parsed_remote(&address), || {
        transport_remote(&address)
    });
    if let Err(issue) = result {
        return Box::pin(async move { Err(issue) });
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
    let status = update_preflight(repo, expected.as_deref())?;
    if status != "ready" {
        return Ok(FetchedUpdate::unchanged(&status));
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
        let matches = rustv::rv_fetch_update_at(remote_name.into(), address.into(), || {
            remote.url().map(str::to_owned).map_err(|e| e.to_string())
        }).map_err(|issue| git2::Error::from_str(&issue))?;
        if !matches {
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
        transport.transfer(false, address, path, fetch).map_err(|e|git2::Error::from_str(&e))?;
    } else { fetch()?; }
    let upstream = match branch.upstream() {
        Ok(branch) => Some(branch),
        Err(err) if err.code() == git2::ErrorCode::NotFound => None,
        Err(err) => return Err(err),
    };
    let target = upstream.as_ref().map(|reference| {
        reference.get().peel_to_commit().map(|commit| commit.id())
    }).transpose()?;
    let distance = target.map(|id| repo.graph_ahead_behind(local, id)).transpose()?;
    let unchanged = rustv::rv_fetch_update(
        distance.map(|(ahead, behind)| (ahead as u64, behind as u64)),
        || upstream.as_ref().unwrap_or(&branch).get().shorthand()
            .map(str::to_owned).map_err(|e| e.to_string()),
    ).map_err(|issue| git2::Error::from_str(&issue))?;
    if let Some(status) = unchanged {
        return Ok(FetchedUpdate::unchanged(&status));
    }
    let (Some(upstream), Some(target)) = (upstream, target) else {
        return Err(git2::Error::from_str("missing fast-forward target"));
    };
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

fn apply_fetched(plan: &FastForward, repo: &git2::Repository) -> Result<String, String> {
    let message = |e: git2::Error| e.to_string();
    let mut transaction = repo.transaction().map_err(message)?;
    for name in ["HEAD", &plan.branch, &plan.tracking] {
        transaction.lock_ref(name).map_err(message)?;
    }
    let current = git2::Branch::wrap(repo.head().map_err(message)?);
    let local = current.get().name().map_err(message)? == plan.branch
        && current.get().target() == Some(plan.local);
    let mut pending = Some(transaction);
    rustv::rv_apply_update(
        local,
        || {
            let upstream = current.upstream().map_err(message)?;
            Ok(upstream.get().name().map_err(message)? == plan.tracking
                && upstream.get().target() == Some(plan.target))
        },
        || update_preflight(repo, plan.expected.as_deref()).map_err(message),
        || {
            let target = repo.find_commit(plan.target).map_err(message)?;
            let mut options = git2::build::CheckoutBuilder::new();
            options.safe().file_perm(WORKTREE_CREATE_MODE).dir_perm(0o777);
            repo.checkout_tree(target.as_object(), Some(&mut options)).map_err(message)?;
            let mut transaction = pending.take().expect("one fast-forward");
            transaction.set_target(&plan.branch, plan.target, None, "RustV fast-forward")
                .map_err(message)?;
            transaction.commit().map_err(message)
        },
    )
}

pub fn rv_apply_update(update: FetchedUpdate) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let Some(plan) = update.plan else {
            return Ok(update.p_status);
        };
        let repo = plan.repo.lock().map_err(|_| "repository unavailable")?;
        apply_fetched(&plan, &repo)
    }))
}

fn finish_update(
    fetched: TaskFuture<Result<FetchedUpdate, String>>,
    finish: impl FnOnce(&FetchedUpdate) -> Result<Option<String>, String> + Send + 'static,
) -> TaskFuture<Result<String, String>> {
    Box::pin(async move {
        let fetched = fetched.await?;
        if let Some(status) = finish(&fetched)? {
            return Ok(status);
        }
        rv_apply_update(fetched).await
    })
}

fn pinned(fetched: &FetchedUpdate, address: &str) -> bool {
    fetched.plan.as_ref().and_then(|plan| plan.expected.as_deref()) == Some(address)
}

pub fn rv_update(repo: Repository) -> TaskFuture<Result<String, String>> {
    finish_update(rv_fetch_update(repo), |f| rustv::rv_update(f.p_status.clone()))
}

pub fn rv_update_public(repo: Repository, address: String) -> TaskFuture<Result<String, String>> {
    finish_update(rv_fetch_update_public(repo, address.clone()), move |f| {
        rustv::rv_update_public(f.p_status.clone(), || pinned(f, &address))
    })
}

pub fn rv_update_https(
    repo: Repository,
    address: String,
    pair: HttpsCredentials,
) -> TaskFuture<Result<String, String>> {
    finish_update(rv_fetch_update_https(repo, address.clone(), pair), move |f| {
        rustv::rv_update_https(f.p_status.clone(), || pinned(f, &address))
    })
}

pub fn rv_commit(repo: Repository) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let repo = repo.lock().map_err(|_| "repository unavailable")?;
        let commit = repo
            .head()
            .and_then(|r| r.peel_to_commit())
            .map_err(|e| e.to_string())?;
        Ok(rustv::rv_commit(Arc::from(commit.id().as_bytes())))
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
    let mut local = Vec::new();
    for reference in repo.references()? {
        let reference = reference?;
        let name = reference.name()?.to_owned();
        if rustv::rv__mirror_ref(name.clone()) {
            reference.resolve()?;
            local.push(name);
        }
    }
    let mut remote = repo.remote_anonymous(destination)?;
    let specs = {
        let connection = remote.connect_auth(
            git2::Direction::Push,
            Some(credentials(TransportAuth::Agent)),
            None,
        )?;
        let mut advertised = connection.list()?.iter();
        let mut names = local.into_iter();
        rustv::rv_mirror(
            || names.next(),
            || advertised.next().map(|item| item.name().to_owned()),
        )
    };
    if specs.as_slice().is_empty() {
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
    remote.push(specs.as_slice(), Some(&mut options))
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
            let (name, detached) = match head.as_ref() {
                Some(reference) if reference.is_branch() => {
                    (reference.shorthand().ok().map(str::to_owned), None)
                }
                Some(reference) => (None, reference.target().map(|oid| oid.to_string())),
                None => (None, None),
            };
            let (label, branch) = rustv::rv_worktrees(
                name,
                detached,
                || repo.find_reference("HEAD").ok()?.symbolic_target().ok()?.map(str::to_owned),
                worktree.file_name().and_then(|name| name.to_str()).map(str::to_owned),
            );
            entries.push(WorktreeInfo { p_root: worktree, p_label: label, p_branch: branch });
        }
        Ok(RvList::new(entries))
    }))
}

/// Workspace files visible to Git: index entries plus nonignored, untracked files.
pub fn rv_working_files(root: PathBuf) -> TaskFuture<Result<RvList<String>, String>> {
    Box::pin(worker(move || {
        let repo = open_repository(&root).map_err(|e| e.to_string())?;
        let index = repo.index().map_err(|e| e.to_string())?;
        let mut options = git2::StatusOptions::new();
        options.include_untracked(true).recurse_untracked_dirs(true)
            .include_ignored(false).exclude_submodules(true);
        let status = repo.statuses(Some(&mut options)).map_err(|e| e.to_string())?;
        let mut tracked = index.iter();
        let mut others = status.iter().filter(|e| e.status().contains(git2::Status::WT_NEW));
        let paths = rustv::rv_working_files(|indexed| {
            if indexed {
                tracked.next().map(|entry| std::str::from_utf8(&entry.path).ok().map(str::to_owned))
            } else {
                others.next().map(|entry| entry.path().ok().map(str::to_owned))
            }
        });
        Ok(RvList::from_shared(paths.into_shared()))
    }))
}

#[path = "git/git_status.rs"]
mod worktree_status;
pub use worktree_status::{rv_status_report, StatusPath, StatusReport};

#[path = "git/git_history.rs"]
mod history_query;
pub use history_query::{rv_history_paths, rv_history_commits, rv_literal_file_pattern, rv_changed_paths, rv_show_commit, rv_show_file, rv_blame_file, rv_pickaxe, rv_diff_paths, rv_diff_patch, GitText, HistoryPaths, HistoryCommits, HistoryEntry};

#[path = "git/git_versions.rs"]
mod version_query;
pub use history_query::{rv_is_lfs_pointer, rv_version_refs, VersionRefs};
pub use version_query::rv_snapshot_text;

pub fn rv_head_commit(root: PathBuf) -> TaskFuture<Option<String>> {
    Box::pin(worker(move || {
        rustv::rv_head_commit(|| {
            let repo = open_repository(&root).ok()?;
            let id = repo.head().ok()?.peel_to_commit().ok()?.id();
            Some(Arc::from(id.as_bytes()))
        })
    }))
}

pub use history_query::{rv_grep_tree, rv_tree_paths, GrepLine, GrepResult};
pub use history_query::{rv_engine_version,rv_status_v2,rv_tracked_paths,rv_grep_worktree};
pub use history_query::{rv_numstat_history, rv_path_commits, rv_commit_files, rv_files_between};
