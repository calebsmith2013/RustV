# Update a Git LFS checkout

Use the full Linux SDK and an existing checkout with its own `.git` directory. Supply the exact expected origin URL. A status such as `dirty` or `origin_mismatch` is a successful inspection that prevented an update. See [Git operations](git.md) for repository access.

Programs built with the [Linux developer SDK](../toolchain.md#build-a-linux-developer-sdk)
also expose these operations. Pass the root of the matching full Linux
SDK as the first argument. The developer kit alone omits the sandbox
and its Git LFS programs.

When upgrading, use the `engines/` directory from the same full Linux SDK as your compiler. The sandbox runs the included `usr/bin/rustv-lfs` helper. SSH network phases also use `usr/bin/rustv-lfs-ssh`. If either required program is missing, the SDK returns an error before that phase runs.

## Check a checkout before updating

Point `assets` and the example URL at a disposable public checkout. With no arguments this program only checks its state. Passing `sync` allows the SDK to fetch, fast-forward and download LFS content. Print the returned status even when the operation succeeds.

```rustv
use std lfs;

fn main() -> result<unit> {
    let root = path("assets");
    let origin = "https://example.org/team/assets.git";
    let status = lfs.checkout_step(sdk_path(), root, "check", origin)?;
    print(status);
    let argv = args();
    if status == "ready" && list_len(argv) == 1 && path_text(argv[0])? == "sync" {
        print(lfs.sync(sdk_path(), root, false, origin)?);
    }
    return ok(());
}
```

### `lfs.checkout_step`

Perform one Git LFS phase for an HTTP or HTTPS checkout. Use `check` to inspect, `fetch` to compare with the remote and `pull` to hydrate LFS files. To fast-forward, pass the complete `behind ...` result from fetch as the next phase. A changed checkout invalidates that plan.

### `lfs.sync`

Check a new clone or fetch an existing checkout, then fast-forward when possible and hydrate eligible files. Set `cloned` only for a fresh clone. Sync reuses the entire fetched plan when advancing and reports `origin_mismatch` if the remote changes before hydration. Results include `cloned`, `pulled`, `up_to_date`, `ahead`, `diverged`, `dirty`, `detached`, `no_upstream` and `origin_mismatch`. Failed engine operations return errors.

## Reuse an HTTPS authorization

Pass a `git.HttpsCredentials` value created for the same HTTPS origin as the checkout. The helper below updates a previously cloned repository only after a successful check. The sample entry point performs no network requests.

```rustv
use std git;
use std lfs;

fn refresh(path root, text remote, git.HttpsCredentials pair) -> result<text> {
    let sdk = sdk_path();
    let state = lfs.checkout_step_https(sdk, root, "check", remote, pair)?;
    if state != "ready" { return ok(state); }
    return lfs.sync_https(sdk, root, false, remote, pair);
}

fn main() { print("Pass a checkout and its authorized HTTPS origin to refresh"); }
```

### `lfs.checkout_step_https`

Run a single LFS phase with credentials restricted to the expected HTTPS origin. A different origin fails before the SDK opens the checkout or creates a credential file. The phase and status protocol matches `lfs.checkout_step`. A mismatched credential origin fails before the transfer.

### `lfs.sync_https`

Update and hydrate a checkout with an HTTPS credential pair. Pass true for a newly cloned repository and false to fetch changes first. The returned status describes whether the checkout advanced.

## Inspect an SSH checkout

Use `git@host:team/project.git` or `ssh://git@host:2222/team/project.git`. Bracket IPv6 addresses. The checkout and transport must agree on the SSH user, host, port and path. Use simple repository components containing ASCII letters, digits or `_ . ~ + -`. Avoid whitespace, empty segments and relative traversal. The SDK runs OpenSSH separately from the checkout and requires host key verification.

Supply a checkout configured for the exact SSH URL. The check phase reports readiness without fetching content. Network phases require the Linux SDK’s SSH support and the user’s configured host and identity information.

```rustv
use std lfs;

fn main() -> result<unit> {
    let origin = "git@example.org:team/assets.git";
    print(lfs.checkout_step_ssh(sdk_path(), path("assets"), "check", origin)?);
    return ok(());
}
```

### `lfs.checkout_step_ssh`

Run a single LFS checkout phase for an SSH remote. Pass an `ssh://` or user-at-host clone address matching the checkout. The result is a status string. Invalid addresses, missing SSH prerequisites and engine failures produce errors.
