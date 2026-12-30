# Gitbox Rust consumer compatibility

This crate keeps the Gitbox 0.1 public Rust API for callers that create archives, write and shard Parquet datasets, inspect filtered receipts, or run the Gitbox CLI. Native Gitbox applications compile the adjacent RustV sources directly.

## Build a Rust client

From the RustV repository, use the path `ports/gitbox/compat` for an
in-tree dependency. [seed.rv](seed.rv) bootstraps the two source generators
with the Rust compiler Cargo already uses. It writes only to Cargo's private
output directory. The [worker build](build.rv) accepts a prebuilt
`GITBOX_RUSTV_BIN` or compiles the Gitbox RustV sources with the selected
SDK. When using a prebuilt worker the build host needs no installed RustV
compiler. The worker must match the target and the API revision.

For a Rust project outside this checkout, use the generated crate shipped
under `ports/gitbox/compat` in the Linux SDK. To create a separate copy from
source, run the following commands in the repository root. Choose a fresh
directory for each export.

```sh
make gitbox-client GITBOX_CLIENT_OUT=build/my-client
GITBOX_RUSTV_BIN="$PWD/build/gitbox" cargo test --locked --manifest-path build/my-client/Cargo.toml
```

The example assumes `make build/gitbox` has built a worker for this host.
The export includes the Rust modules, manifest, lock, worker build and
all three test targets. Keep the whole exported directory together.
The export also contains RustV's temporary file and directory guards.
The client closes its writer before publishing the cached worker. If
another process wins the race, the client checks the entire executable
before using it.
The source checkout uses the Cargo targets under `bootstrap/` until the
compiled modules exist.

## Worker selection and storage

Set `RUSTV_SDK` to the installed SDK directory. Cargo builds the worker from the adjacent Gitbox RustV sources and embeds that executable in the consuming application. An already-qualified target-native executable can be selected at build time with `GITBOX_RUSTV_BIN`. Set `RUSTV` to select a specific compiler or `GITBOX_RUSTV_SOURCE` for a different source layout.

The shard API also uses that worker for writes, retirement and index loading.
Rebuild custom `GITBOX_RUSTV_BIN` executables from matching sources.
The client keeps the verified index locally. A revalidation checks the same shard
and sidecar file identities captured during verification. Reload the index
after each transaction. Applications importing Arrow or Parquet directly
need their own Cargo dependencies for those libraries.

The first worker call verifies or installs the embedded executable in the current user's private `$XDG_CACHE_HOME/gitbox/rust-consumer` directory (default `~/.cache/gitbox/rust-consumer`, with a private temporary cache when the environment supplies no home directory). The filename contains its SHA-256 digest. Archive creation, export, snapshot inspection and research scanning run the RustV implementation. The [client entry point](client.rv) and three shared storage modules are [generated from the SDK's native RustV sources](../storage/host/README.md) so a client with a prebuilt worker needs no RustV compiler. Setting `RUSTV_SDK` at runtime selects the installed engine directory for features such as document conversion and SDK Git transport. On Unix the client uses the same RustV file flags as the SDK to open receipts without following the final link or waiting on a pipe. It returns an unsupported error on an unknown target. Worker cache ownership is checked against the effective user ID. The Rust adapter retains the upstream Serde and JSON dependencies for compatibility with Rust callers. Parquet data is handled by the worker.

Run the original external public API check and the archive, dataset, shard and receipt integration test from the Gitbox checkout with `RUSTV_SDK=/path/to/RustV-SDK cargo test --locked`. From the RustV SDK source checkout, use the nested manifest.

```sh
RUSTV_SDK=/path/to/RustV-SDK cargo test --locked --manifest-path ports/gitbox/compat/Cargo.toml
```

## Worker build time

The build script hashes the complete embedded worker. Cargo reads profile
overrides from the workspace root. When using this crate as a dependency,
copy the `profile.dev.package.gitbox` and `profile.release.package.gitbox`
settings from [Cargo.toml](Cargo.toml) to the root manifest to optimize the
RustV digest code in the build script as well as the client.
