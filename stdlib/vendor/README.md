# SDK source mirror

Each `.crate` is an unmodified, gzip-compressed source tarball with the files that the upstream author distributed. Use `tar -tzf` to list its contents. The mirror covers the standard library, Rust importer, portable driver, browser playground and SDK compatibility tests. Their Cargo lockfiles select the complete set of registry packages, including transitive dependencies and platform-specific releases. `graphics.lock` lists the public registry inputs of the engine. Keep separate archives for distinct versions of the same crate.

`make compiler` and `make sdk-linux` use the local mirror and Cargo's locked, offline mode. They need a compatible Rust toolchain and native development files. They work with an empty Cargo home. An engine-enabled build also needs a [LanternEngine](https://github.com/ktheindifferent/LanternEngine) checkout containing the pinned revision. A project with `use rust` imports supplies its own manifest and manages its own dependencies.

## How the builder uses a release

1. Check the tarball SHA-256 against the appropriate lockfile before opening it. Reject foreign roots, links, path traversal and duplicate entries.
2. Install one directory per name and version in `build/registry` with Cargo's per-file checksums. Verify reused files against the archive. Reject modified, missing and additional files.
3. Use `build/vendor.toml` for Cargo source replacement. Check that the selected standard bindings in `crates.txt` actually compiled from this tree. The separately patched `libgit2-sys` copy is the one exception. Its original source and both patches ship with the SDK.
4. Package the original archives and `SHA256SUMS` in `sources/crates/`. RustV applications link precompiled libraries.

If verification fails, inspect the indicated file. Move a damaged generated directory out of `build/registry` and run `python3 tools/vendor_sdk.py --prepare` to recreate it. Keep deliberate changes as reviewed patches in the repository.

## Rechecking a build

When `build/registry` is complete the builder can skip decompressing every archive again. It hashes the exact bytes of each Cargo file list (`.cargo-checksum.json`), binds each digest to its archive name and locked checksum, and compares the combined hash with `receipts.sha256` in this directory. A match lets the builder use those lists to check the files on disk. It still reads and hashes every source and archive, even if modification times are unchanged.

Any missing list or mismatch causes a full check against the locked archives. A modified source or forged list still fails verification. After changing the dependency set, `python3 tools/vendor_sdk.py --receipts` regenerates the pin offline directly from the archives. Review and commit the updated pin with the locks. The `--refresh` command also regenerates it.

## Updating the mirror

Change the relevant manifest and lockfile, inspect the resulting graph and review the source and license changes. For a new binding that must be compiled by the SDK, add its package name to `crates.txt`. If several versions exist, write `name@version` including build metadata such as `+spec-1.1.0`.

```sh
python3 tools/vendor_sdk.py --refresh
python3 tests/vendor_sources.py
make compiler
```

Only `--refresh` asks Cargo to fetch sources. The script copies releases whose digests match the locks. It reports any obsolete archives for manual review. Move superseded unpacked versions out of `build/registry`. Commit the lockfile and archive changes together.

When changing the pinned engine revision, use a checkout at that commit and run `python3 tools/vendor_sdk.py --graphics-lock "$LANTERN_ENGINE_DIR/Cargo.lock" --refresh`. Only the names, versions, sources and checksums of public releases enter `graphics.lock`. The engine builder verifies them against the exported revision.

The current pinned engine export applies reviewed security and yanked-package lockfile updates in `tools/build_lantern.py`; it rejects unexpected original entries. Run `python3 tests/lantern_lock.py "$LANTERN_ENGINE_DIR"` to check the export and graphics pins. Regenerate the pins from the patched `build/lantern-src/Cargo.lock`, not the original checkout. Remove the override when changing to an engine revision that includes these updates, and verify the replacement lock before refreshing the mirror.

To test an entire committed tree on Debian with Bubblewrap, choose a new output directory and run `python3 tools/check_offline_build.py build/offline-check`. The script exports the Git tree and builds the compiler and Linux package without the network or host Cargo cache. It retains the resulting package in `build/offline-check/build/`. Add `--docs` to build the website after `make docs-toolchain`. Add `--lantern-dir "$LANTERN_ENGINE_DIR"` to build the Lantern SDK with the pinned engine.
