# SDK source mirror

Each `.crate` is an unmodified, gzip-compressed source tarball with the files that the upstream author distributed. Use `tar -tzf` to list its contents. The mirror covers the Rust importer, portable driver, browser playground and SDK compatibility tests. Their Cargo lockfiles select the complete set of registry packages, including transitive dependencies and platform-specific releases. `graphics.lock` lists the public registry inputs of the engine. Keep separate archives for distinct versions of the same crate.

`make compiler` and `make sdk-linux` use the local mirror and Cargo's locked, offline mode. They need a compatible Rust toolchain and native development files. They work with an empty Cargo home. An engine-enabled build also needs a [LanternEngine](https://github.com/ktheindifferent/LanternEngine) checkout containing the pinned revision. A project with `use rust` imports supplies its own manifest and manages its own dependencies.

## How the builder uses a release

1. Check the tarball SHA-256 against the appropriate lockfile before opening it. Reject foreign roots, links, path traversal and duplicate entries.
2. Install one directory per name and version in `build/registry` with Cargo's per-file checksums. Verify reused files against the archive. Reject modified, missing and additional files.
3. Use `build/vendor.toml` for Cargo source replacement. The standard library currently resolves all packages locally, so `crates.txt` is empty. The build checks any entries against the packages Cargo actually compiled.
4. Package the original archives and `SHA256SUMS` in `sources/crates/`. RustV applications link precompiled libraries.

The RustV build recipes for the [Git engine](../git_driver/NOTICE.txt) and
[AWS-LC](../aws_lc_driver/NOTICE.txt) use separate native source archives.
The full SDK bundles these inputs, notices and checksums in `sources/git-engine/`
and `sources/aws-lc/`. The Git bundle includes the patches applied during
the build. The provider uses the unmodified upstream C and assembly sources,
prebuilt NASM objects and universal declarations. To reproduce that archive
from the published package, run `python3 tools/repack_aws_lc.py aws-lc-sys-0.48.0.crate build/aws-lc.tar.xz`
with a new output path. Compare the result with `stdlib/aws_lc_driver/aws-lc.tar.xz`.

If verification fails, inspect the indicated file. Move a damaged generated directory out of `build/registry` and run `python3 tools/vendor_sdk.py --prepare` to recreate it. Keep deliberate changes as reviewed patches in the repository.

The [certificate verifier](../certificate_checks/README.md) embeds only the
eight distrusted public keys from `rustls-webpki 0.103.17`. To check the data
and its [notice](../../CREDITS.md), run
`python3 tools/cert_distrust.py --check path/to/rustls-webpki-0.103.17.crate`
from the repository root. Omit `--check` to regenerate the file from the
same pinned source. The SDK builds offline from the checked-in table.

## Rechecking a build

When `build/registry` is complete the builder can skip decompressing every archive again. It hashes the exact bytes of each Cargo file list (`.cargo-checksum.json`), binds each digest to its archive name and locked checksum, and compares the combined hash with `receipts.sha256` in this directory. A match lets the builder use those lists to check the files on disk. It still reads and hashes every source and archive, even if modification times are unchanged.

Any missing list or mismatch causes a full check against the locked archives. A modified source or forged list still fails verification. After changing the dependency set, `python3 tools/vendor_sdk.py --receipts` regenerates the pin offline directly from the archives. Review and commit the updated pin with the locks. The `--refresh` command also regenerates it.

## Updating the mirror

Change the relevant manifest and lockfile, inspect the resulting graph and review the source and license changes. For a new binding that must be compiled by the SDK, add its package name to `crates.txt`. If several versions exist, write `name@version` including build metadata such as `+spec-1.1.0`.

```sh
python3 tools/vendor_sdk.py --refresh
python3 tests/sdk/vendor_sources.py
make compiler
```

Only `--refresh` asks Cargo to fetch sources. The script copies releases whose digests match the locks. It reports any obsolete archives for manual review. For an intentionally retired crate, add a line to `retired.sha256` containing its locked archive digest, the SHA-256 of the verified generated `.cargo-checksum.json` and the archive stem, separated by two spaces. Collect both hashes from a verified build before removing the archive. On upgrade, the builder verifies the entire retired source and bundled archive before moving generated copies into a new `build/retired-*` directory. Unknown or modified entries still stop the build. Review and move those aside manually. Commit the lockfile and archive changes together.

When changing the pinned engine revision, use a checkout at that commit and run `python3 tools/vendor_sdk.py --graphics-lock "$LANTERN_ENGINE_DIR/Cargo.lock" --refresh`. Only the names, versions, sources and checksums of public releases enter `graphics.lock`. The engine builder verifies them against the exported revision.

The pinned engine exports its lock unchanged. Run `python3 tests/sdk/lantern_lock.py "$LANTERN_ENGINE_DIR"` to verify the export and graphics pins. The compatibility overrides in `tools/build_lantern.py` apply only to specific historical revisions. Check the web lock too before retiring any engine dependency. The pinned Linux engine uses its own RustV glTF importer and builds against RustV-SDL directly. The web worker and other host targets still use locked Cargo builds. The RustV font renderer keeps the [fontdue notice](../../docs/assets/fonts/LICENSE-fontdue.txt) after removal of the parser, rasterizer and their transitive dependencies.

To test an entire committed tree on Debian with Bubblewrap, choose a new output directory and run `python3 tools/check_offline_build.py build/offline-check`. The script exports the Git tree and builds the compiler and Linux package without the network or host Cargo cache. It retains the resulting package in `build/offline-check/build/`. Add `--docs` to build the website after `make docs-toolchain`. Add `--lantern-dir "$LANTERN_ENGINE_DIR"` to build the Lantern SDK with the pinned engine.
