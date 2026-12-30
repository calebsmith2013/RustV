# Inspect and synchronize Git repositories

Local object operations use a repository handle. History, grep and patch queries use the Git engine from the full Linux SDK. Import `use std process;` alongside `use std git;` in examples that use `sdk_path()`. See [Git LFS](lfs.md) for large files.

The [Linux developer SDK](../toolchain.md#build-a-linux-developer-sdk)
can read local objects, inspect the index, report changes and use the
system libgit2 transport. Operations that take an SDK path may need
the separate engine directory from the matching full Linux SDK.

## Read the current commit

Run inside the root of a repository with a commit. Use the optional lookup when a repository may be absent, or open a handle for multiple queries. The final check detects checkouts configured for SHA-256 objects.

```rustv
use std git;

fn main() -> result<unit> {
    let root = path(".");
    if git.sha256_checkout(root)? { print("SHA-256 checkout"); return ok(()); }
    if let some(id) = git.head_commit(root) { print(id); }
    let repo = git.open(root)?;
    print(git.commit(repo)?);
    return ok(());
}
```

### `git.open`

Open a repository at a native path for repeated object or checkout operations. The shared handle serializes access. An unavailable or invalid repository returns an error.

### `git.commit`

Read the commit ID resolved from the open repository’s HEAD. An unborn branch or unreadable commit is an error.

### `git.head_commit`

Try to resolve a repository root directly to its current commit ID. Failure to open the repository or resolve HEAD gives `none()`.

### `git.sha256_checkout`

Check whether the checkout’s `.git/config` selects the SHA-256 object format. Missing configuration gives false. The check follows ordinary includes in file order, including paths relative to the containing file and paths beginning with `~/`. The last value wins. This standalone check has no repository context for `includeIf`. Unreadable files, invalid configuration and chains deeper than ten files can return an error.

## Inspect a committed file without checking it out

Run in a small repository. Locate the committed `README.md`, check its size before loading it, then inspect the bytes for a Git LFS pointer. This reads committed data even if the working file has local edits.

```rustv
use std git;

fn main() -> result<unit> {
    let repo = git.open(path("."))?;
    let snapshot = git.head(repo)?;
    print(snapshot.commit);
    for entry in snapshot.entries {
        if entry.path == "README.md" && entry.mode == 0o100644 {
            let size = git.blob_size(repo, entry.oid)?;
            if size <= 1048576 {
                let data = git.blob(repo, entry.oid)?;
                if git.is_lfs_pointer(data) { print("LFS pointer"); }
                print(int_text(size));
            }
        }
    }
    return ok(());
}
```

### `git.head`

Read the committed HEAD tree into a snapshot with `commit` and path-sorted `entries`. Each entry has `path`, `valid`, `oid` and `mode`. Invalid path components can fail the traversal. Prefer `git.bounded_head` for large repositories.

### `git.blob_size`

Read the declared byte length of a blob from the object database before allocating its contents. Missing objects, invalid IDs and other object kinds return errors.

### `git.blob`

Load a blob’s complete raw contents by object ID. Pass the full ID returned by `git.head`. For compatibility, the built-in SHA-1 reader pads a shorter hexadecimal value with trailing zeroes and looks up that exact ID. A commit or tree ID cannot be read as a blob. An LFS-managed blob can hold pointer text. RustV verifies the complete object ID and length before returning data. A successful size check alone cannot detect a damaged payload. If a local object fails verification, restore it from a known good copy.

### `git.is_lfs_pointer`

Recognize bytes beginning with the Git LFS v1 header and containing the SHA-256 object marker. This is a quick marker test. It does not check the referenced object or download it.

## Bound a tree traversal

Choose limits for a project of known size. The four byte budgets below apply to a single path, all paths, a single tree object and all tree objects. Only process entries with valid names.

```rustv
use std git;

fn main() -> result<unit> {
    let repo = git.open(path("."))?;
    let bounds = git.limits(100000, 64, 4096, 16777216, 4194304, 33554432);
    let snapshot = git.bounded_head(repo, bounds)?;
    for entry in snapshot.entries {
        if entry.valid { print(entry.path); }
    }
    return ok(());
}
```

### `git.limits`

Construct traversal budgets in order for total entries, nesting depth, single path bytes, cumulative path bytes, one tree’s bytes and all tree bytes. The root tree has depth zero.

### `git.bounded_head`

List the HEAD snapshot under explicit traversal limits. An exceeded budget fails the operation. An unrepresentable path can appear with `valid` false and an empty path string. Check the flag before using each name. Components containing a Windows drive prefix such as `C:` are invalid even on Unix. Unbounded `git.head` rejects them. The bounded reader returns `valid` false with an empty path.

## Compare working files and registered worktrees

List the registered worktrees, count paths visible to Git and show changes within a 4 KiB status budget. A path can be absent from the text representation, so handle it as an option.

```rustv
use std fs;
use std git;

fn main() -> result<unit> {
    let root = path(".");
    for tree in git.worktrees(root)? { print(fs.display(tree.root)); }
    print(int_text(list_len(git.working_files(root)?)));
    let report = git.status_report(root, 4096)?;
    print(report.branch);
    for item in report.changes {
        print(text_join([item.code, option_unwrap_or(item.path, "(no text path)")], " "));
    }
    if report.truncated { print("More changes available"); }
    return ok(());
}
```

### `git.worktrees`

Enumerate the primary and linked worktrees of a repository. Each record includes its `root`, a `label` and an optional `branch`. Repository inspection failures propagate.

### `git.working_files`

Return sorted, deduplicated UTF-8 paths from the index and nonignored untracked files. Non-Unicode names are omitted. An index entry can still refer to a locally deleted file.

### `git.status_report`

Inspect the index and worktree with a caller-selected byte limit. The report includes `branch`, `changes` and `truncated`. Changes have a status `code`, optional `path` and optional `previous` name. The budget counts the bytes of `git status --porcelain=v1 -bz`, including the header, separators and NUL terminators. A rename fits only when both names fit. Invalid UTF-8 names still count toward the limit and appear as `none()`. The branch string is always returned, even if the header alone exceeds the limit.

Branch tracking and rename settings follow system, XDG, global and repository configuration in order. When the shared repository configuration enables `extensions.worktreeConfig`, the active worktree's `config.worktree` comes last. Includes are processed where they appear. The `gitdir`, `gitdir/i` and `onbranch` conditions use this checkout's Git directory and HEAD.

## Compare staged and committed text

Use `none()` to read the stage-zero index and `some("HEAD")` for a commit. Inspect the description and tags when the SDK Git engine is available. This example looks at `README.md` within a one-megabyte budget.

```rustv
use std git;
use std process;

fn main() {
    let root = path(".");
    let staged = git.snapshot_text(root, none(), "README.md", 1048576);
    let committed = git.snapshot_text(root, some("HEAD"), "README.md", 1048576);
    if staged != committed { print("The snapshots differ"); }
    let refs = git.version_refs(sdk_path(), root);
    if let some(desc) = refs.description { print(desc); }
    for tag in refs.tags { print(tag); }
}
```

### `git.snapshot_text`

Read a bounded blob from the index or a revision as lossily decoded UTF-8 text. An invalid relative path, missing file, oversized blob or repository error gives `none()`.

### `git.version_refs`

Return an optional Git description and up to 100 tags pointing at HEAD. Unavailable or failed engine queries yield a missing description or empty tag list.

## Check the SDK Git engine

With a full SDK, print the engine version, count tracked paths and measure the size of the machine-readable status. Handle `truncated` when consuming a bounded path list. Path entries that are invalid UTF-8 appear as `none()`.

```rustv
use std git;
use std process;
use std text;

fn main() -> result<unit> {
    let sdk = sdk_path();
    let root = path(".");
    print(git.engine_version(sdk)?);
    let tracked = git.tracked_paths(sdk, root, 5000)?;
    print(int_text(list_len(tracked.names)));
    if tracked.truncated { print("Incomplete list"); }
    let status = git.status_v2(sdk, root, 5000)?;
    print(int_text(text.byte_len(status)));
    return ok(());
}
```

### `git.engine_version`

Query the Git binary shipped under the selected SDK and return its version line. A missing or failed engine reports an error.

### `git.tracked_paths`

List cached index paths with a millisecond deadline capped at 20 seconds. The result holds optional UTF-8 `names` and a `truncated` flag. Only complete NUL-delimited records are returned.

### `git.status_v2`

Return bounded Git porcelain v2 status text including branch metadata and all untracked files. Records use NUL separators. The timeout is in milliseconds, capped at 20 seconds. Command failures and timeouts are errors.

## List paths across revisions

Compare a current tree, its most recent commit and its history. The history can contain repeated names because several commits may touch the same file. Check for truncated output before treating any listing as exhaustive.

```rustv
use std git;
use std process;

fn main() -> result<unit> {
    let sdk = sdk_path();
    let root = path(".");
    let tree = git.tree_paths(sdk, root, "HEAD", none())?;
    let changed = git.changed_paths(sdk, root, "HEAD")?;
    let history = git.history_paths(sdk, root, "HEAD", some("README.md"))?;
    for result_set in [tree, changed, history] {
        print(int_text(list_len(result_set.names)));
        if result_set.truncated { print("Partial results"); }
    }
    return ok(());
}
```

### `git.tree_paths`

Recursively list paths in a revision’s tree with an optional literal path restriction. The result has optional UTF-8 names and a truncation flag.

### `git.changed_paths`

Return names changed by a commit, comparing a root commit to an empty tree and a merge against its parents. Rename detection is disabled, so a rename can yield two paths.

### `git.history_paths`

List names touched by history reachable from a revision, optionally restricted to one path. Use `--all` to examine all refs. Names can recur in different commits.

## Find commits that touch a file

Read a short structured log, then obtain the hashes and line-change records for the same exact file. The pattern helper shows how the SDK quotes special characters for commands that require an exact path. Give these APIs the original name.

```rustv
use std git;
use std process;

fn main() -> result<unit> {
    let sdk = sdk_path();
    let root = path(".");
    let file = "README.md";
    print(git.literal_file_pattern(file));
    let log = git.history_commits(sdk, root, "HEAD", [file], none(), 5)?;
    for item in log.entries { print(text_join([item.hash, item.subject], " ")); }
    let hashes = git.path_commits(sdk, root, "HEAD", file, 5)?;
    print(hashes.content);
    let stats = git.numstat_history(sdk, root, "HEAD", [file], 5)?;
    for record in stats.names {
        if let some(line) = record { print(line); }
    }
    return ok(());
}
```

### `git.literal_file_pattern`

Escape a filename as a repository-rooted Git pathspec for exact matching. This operation only produces text. APIs that apply it internally expect the original path.

### `git.history_commits`

Return up to `limit` commits with `hash`, `date`, `author` and `subject` fields. Paths restrict the log to exact files. An optional query filters commit messages by case-insensitive literal text. Inspect `truncated` on the result.

### `git.path_commits`

Return newline-separated commit hashes for a path at a revision. The text is capped at 16 KiB as well as the requested commit count. Inspect `content` and `truncated`.

### `git.numstat_history`

Read bounded, non-merge commit markers and numeric line-change records for one or more exact files. The `names` list contains the decoded records, including commit IDs and authors. An empty selection is an error.

## Read a commit and annotate a line

Choose a revision containing a nonempty `README.md`. Show the commit description, read the stored file, then ask who last changed its first line. Every text response has `content` and `truncated` fields.

```rustv
use std git;
use std process;
use std text;

fn main() -> result<unit> {
    let sdk = sdk_path();
    let root = path(".");
    let overview = git.show_commit(sdk, root, "HEAD", list<text>())?;
    let file = git.show_file(sdk, root, "HEAD", "README.md")?;
    let line = git.blame_file(sdk, root, "HEAD", "README.md", 1, 1)?;
    print(overview.content);
    print(int_text(text.byte_len(file.content)));
    print(line.content);
    return ok(());
}
```

### `git.show_commit`

Return detailed commit metadata and optionally a patch for exact selected files. An empty path list requests metadata alone. The revision must resolve to a commit.

### `git.show_file`

Read a committed blob as bounded display text for a revision and relative file path. Invalid UTF-8 is replaced and trailing whitespace is trimmed. For exact bytes use `git.blob`.

### `git.blame_file`

Return line-porcelain attribution for an inclusive, one-based line range in a committed file. Missing revisions, files and invalid ranges can return errors.

## Search current and historical content

Compare literal matches in a committed file and its working copy. A pickaxe query finds commits where the number of occurrences changed. Substitute a term present in your own README.

```rustv
use std git;
use std process;

fn main() -> result<unit> {
    let sdk = sdk_path();
    let root = path(".");
    let paths = ["README.md"];
    let query = "RustV";
    let saved = git.grep_tree(sdk, root, "HEAD", query, paths)?;
    let working = git.grep_worktree(sdk, root, [query], paths, 5000)?;
    for results in [saved, working] {
        for hit in results.entries {
            print(text_join([hit.path, int_text(hit.line), hit.content], " "));
        }
    }
    let changes = git.pickaxe(sdk, root, "HEAD", query, 5, paths)?;
    print(changes.content);
    return ok(());
}
```

### `git.grep_tree`

Search a committed tree for a fixed string, ignoring case and skipping binary files. Supply at least one path. Results include `entries` with `path`, `line` and `content`, and a `truncated` flag. Both search functions keep newlines and tabs inside file names. The line number and matched text are separate fields.

### `git.grep_worktree`

Search tracked working files for any supplied literal term without regard to case. Empty terms or path lists give no results. The millisecond timeout is capped at 20 seconds.

### `git.pickaxe`

Find commits where the occurrence count of a literal query changed. Specify a starting revision or `--all`, a commit limit and optional exact files. The result contains bounded tab-separated log text.

## Review differences

Use a repository with at least two commits. Ask for staged names, an unstaged patch with three lines of context and a summary of the most recent commit. Check the truncation flag on large results.

```rustv
use std git;
use std process;

fn main() -> result<unit> {
    let sdk = sdk_path();
    let root = path(".");
    let staged = git.diff_paths(sdk, root, "staged", none(), none(), none())?;
    print(int_text(list_len(staged.names)));
    let patch = git.diff_patch(sdk, root, "working", none(), none(), 3, ["README.md"])?;
    print(patch.content);
    let names = git.commit_files(sdk, root, "HEAD")?;
    print(names.content);
    let changed = git.files_between(sdk, root, "HEAD~1", "HEAD")?;
    print(changed.content);
    return ok(());
}
```

### `git.diff_paths`

List changed names for `working`, `staged` or `commit` scope with an optional path filter. Commit comparisons require a base revision and default the head to HEAD. Other scopes ignore revision arguments.

### `git.diff_patch`

Return a unified patch for at least one exact file in the selected diff scope. `context` sets the number of surrounding lines. Commit scope requires a base. Invalid scopes or empty file selections give errors.

### `git.commit_files`

Return bounded display text listing a commit’s changed files with rename detection disabled. For structured names and merge handling see `git.changed_paths`.

### `git.files_between`

Return a bounded name-only diff between two explicit revisions. Examine `truncated` before treating the list in `content` as complete.

## Create a checkout

Choose the public HTTP transport or the standard transport for a local or SSH address. On Linux supply the address and a new destination as arguments. Pass `public` as a third argument for an anonymous HTTP or HTTPS remote. Running without arguments only prints usage.

```rustv
use std git;

fn main() -> result<unit> {
    let argv = args();
    if list_len(argv) < 2 {
        print("Usage: checkout ADDRESS NEW_DIRECTORY [public]");
        return ok(());
    }
    let address = path_text(argv[0])?;
    if list_len(argv) == 3 && path_text(argv[2])? == "public" {
        return git.clone_public(address, argv[1]);
    }
    return git.clone(address, argv[1]);
}
```

### `git.clone`

Clone a repository into a new directory, with support for SSH authentication. A temporary checkout is staged beside the destination. Linux publishes it without replacing an existing entry. Unsupported platforms, transport and publication failures return errors.

### `git.clone_public`

Clone an anonymous HTTP or HTTPS repository to a new path on Linux. The remote URL must have a host and no embedded credentials, query string or fragment.

For an ordinary smart HTTP repository with a named default branch, RustV
can download the pack with the SDK HTTP client and check its objects before
publishing the checkout. A sign-in challenge ends the anonymous operation.
Use the origin-scoped HTTPS API for a private repository. Custom Git HTTP
settings and unsupported repository layouts use the existing Git transport.

## Inspect an update before applying it

The default command only checks local readiness. Pass `fetch` to update remote-tracking refs and review the result or `apply` to fetch and fast-forward when behind. A second argument pins the expected origin. Run in a disposable checkout when testing changes.

```rustv
use std git;

fn main() -> result<unit> {
    let repo = git.open(path("."))?;
    let argv = args();
    let mut origin = "";
    if list_len(argv) > 1 { origin = path_text(argv[1])?; }
    let state = git.update_status(repo, origin)?;
    print(state);
    if state != "ready" || list_len(argv) == 0 { return ok(()); }
    let command = path_text(argv[0])?;
    if command != "fetch" && command != "apply" { return err("Expected fetch or apply"); }
    let plan = if origin == "" {
        git.fetch_update(repo)?
    } else {
        git.fetch_update_at(repo, origin)?
    };
    print(plan.status);
    if command == "apply" && plan.status == "behind" {
        print(git.apply_update(plan)?);
    }
    return ok(());
}
```

### `git.update_status`

Check the origin, working state and branch locally before fetching. An empty expected address skips the origin comparison. Possible statuses include `ready`, `dirty`, `detached` and `origin_mismatch`.

### `git.fetch_update`

Fetch the configured upstream remote and inspect the branch without moving the local branch. The result’s `status` can be `behind`, `up_to_date`, a refusal to update or an `ahead`, `diverged` or `no_upstream` status with branch information.

### `git.fetch_update_at`

Fetch and prepare an update only for the supplied origin address. A different configured remote or URL gives `origin_mismatch`. A clean branch behind its upstream gets a fast-forward plan.

### `git.apply_update`

Apply a fetched fast-forward after rechecking the branch, upstream and worktree. A successful fast-forward reports `pulled`. A plan with no pending move returns its status. Ref changes during the operation can cause an error.

An existing index lock stops checkout before it writes worktree files.
Avoid running another writer during the update. In particular, a large
checkout can write files before acquiring its own index lock.

On Linux, a fast-forward that adds a submodule can create an empty
directory for it. The update records the child commit in the parent
index without downloading the child repository.

A fast-forward can remove a submodule from the parent index while leaving
the child directory and its files in place. Inspect any remaining files
before cleaning up. If the update needs to replace a submodule directory
or the checkout cannot safely preserve it, the update stops with an error.
The fetch may already have updated remote-tracking refs.

On Linux, a fast-forward that replaces tracked files can leave a private
`.checkout-*` directory inside the Git directory if another writer prevents
rollback. Each saved original keeps its worktree-relative path. Compare it
with the current file before deciding which edits to keep.

## Choose between checking and updating

In a disposable checkout with a configured upstream, use `update` to fetch and apply an eligible fast-forward. For a public HTTP checkout pass `check URL` to fetch without applying or `update URL` to perform both steps. With no arguments this example does no work.

```rustv
use std git;

fn main() -> result<unit> {
    let argv = args();
    if list_len(argv) == 0 { return ok(()); }
    let command = path_text(argv[0])?;
    let repo = git.open(path("."))?;
    if list_len(argv) == 1 && command == "update" {
        print(git.update(repo)?);
    } else if list_len(argv) == 2 {
        let address = path_text(argv[1])?;
        if command == "check" {
            let plan = git.fetch_update_public(repo, address)?;
            print(plan.status);
        } else if command == "update" {
            print(git.update_public(repo, address)?);
        }
    }
    return ok(());
}
```

### `git.update`

Fetch and apply an eligible fast-forward from the configured upstream. A clean updated branch reports `pulled`. Ahead and diverged branches are left in place. A missing upstream produces an error.

### `git.fetch_update_public`

Fetch from the expected anonymous HTTP or HTTPS origin. Check `status` before passing the result to `git.apply_update`. Invalid anonymous URLs fail.

On Linux, a smart HTTP fetch can request only missing objects and reuse the previous tracking tips. It can also remove stale remote-tracking branches. If the origin, local branch or tracking state changes during the transfer, check the current checkout and fetch again before applying an update.

### `git.update_public`

Fetch from a specified public HTTP or HTTPS origin and apply an eligible fast-forward. The plan must still identify the requested URL. Check the returned status for an origin mismatch, local edits or a branch that cannot advance.

## Use an origin-scoped HTTPS account

Supply an account and secret through the application, keeping them separate from the clone URL. The helper below chooses exactly one operation. Its `check` branch fetches remote information without applying the plan. The example entry point never contacts a server.

```rustv
use std git;

fn transfer(text action, text user, text secret, path dest) -> result<text> {
    let address = "https://example.org/team/project.git";
    let pair = git.https_credentials("https://example.org", user, secret)?;
    if action == "clone" {
        git.clone_https(address, dest, pair)?;
        return ok("cloned");
    }
    let repo = git.open(dest)?;
    if action == "check" {
        let plan = git.fetch_update_https(repo, address, pair)?;
        return ok(plan.status);
    }
    if action == "update" { return git.update_https(repo, address, pair); }
    return err("Unknown operation");
}

fn main() { print("Configure an authorized origin before calling transfer"); }
```

### `git.https_credentials`

Create an HTTPS credential pair scoped to one origin. Supply an HTTPS origin with no repository path, query, fragment or embedded login and nonempty username and password without control characters. Both public and authenticated HTTP transfers require an explicit `http://` or `https://` address. Use an ASCII hostname, dotted IPv4 or bracketed IPv6 address. Write international domain labels in their `xn--` form. Escape spaces in repository paths as `%20`.

### `git.clone_https`

Clone to a new Linux destination using an authorized HTTPS pair. The SDK and transport must agree on scheme, host and port. The same check runs again when the transport asks for credentials. Keep the address free of embedded credentials.

On Linux, the SDK smart HTTPS client starts each request without a login.
It accepts one Basic challenge with a realm and an optional UTF-8 charset.
Use a username without a colon. Discovery and pack transfer each require
their own challenge. A rejected login or a redirect ends the request.
These rules also apply to the two authenticated update operations.

### `git.fetch_update_https`

Fetch from the expected HTTPS origin and return an update plan without advancing the checkout. An unauthorized origin returns an error. Inspect the plan’s status before applying.

### `git.update_https`

Fetch and fast-forward a clean, eligible checkout with origin-scoped HTTPS credentials. Both the fetched plan and the configured origin must match the requested URL. Credential, fetch and checkout failures can return errors.

## Allow the SDK transport fallback

These helpers use the full SDK’s Git engine when the built-in public transport needs a fallback. Here `exporting` is false because the checkout is for normal use, and `quiet` is true. The entry point leaves the choice of remote and destination to the caller.

```rustv
use std git;
use std process;

fn copy_public(text address, path dest) -> result<unit> {
    return git.clone_external(sdk_path(), address, dest, false, true);
}

fn inspect_public(text address, path root) -> result<text> {
    let repo = git.open(root)?;
    let plan = git.fetch_external(sdk_path(), repo, address, false, true)?;
    return ok(plan.status);
}

fn main() { print("Choose copy_public or inspect_public for a public remote"); }
```

### `git.clone_external`

Clone a public HTTP repository with retries and an SDK Git fallback on eligible failures. Set `exporting` for archive or dataset workflows that cannot process SHA-256 repositories. Set `quiet` to suppress transport diagnostics. The built-in transport retries transient failures twice, waiting 500 ms then one second. Certificate errors always stop the transfer, even when the same error mentions the object format.

### `git.fetch_external`

Fetch from an expected public HTTP or HTTPS origin with the SDK fallback and return a plan. The `exporting` and `quiet` flags follow `git.clone_external`. Apply the plan separately to move the branch.

## Mirror a disposable backup

Mirroring can overwrite and delete references on the destination. Use only a destination reserved for an exact backup. The helper leaves the source unchanged. The entry point does not perform a push.

```rustv
use std git;

fn mirror_backup(path source, text backup) -> result<unit> {
    let repo = git.open(source)?;
    return git.mirror(repo, backup);
}

fn main() { print("Choose an exclusive backup destination before mirroring"); }
```

### `git.mirror`

Push all local refs to a designated backup, force-updating matching refs and deleting destination refs absent locally. The mirror skips the advertised `HEAD` and the peeled targets of annotated tags. Connection failures and rejected reference updates return errors.

For an anonymous smart HTTP(S) backup on Linux, the SDK can send one
request with the advertised old IDs and the new objects. It requests an
atomic update when available. If the reply is missing or incomplete, the
backup may already have changed. Inspect the destination before retrying.

Before contacting the backup, RustV checks the local loose and packed refs. A damaged entry or an incomplete listing stops the mirror. If a reference uses a filesystem symlink, replace it with a Git symbolic ref using `git symbolic-ref` and verify its target before retrying.
