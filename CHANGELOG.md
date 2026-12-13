# RustV changelog

## 0.0.3-dev — Unreleased

### Added

- Prepare [native linker inputs](docs/portable-sdk.md#prepare-native-linker-inputs-once) with `--prebuilt-runtime` for Linux GNU and macOS on x86-64 and ARM64 and Windows GNU on x86-64. A relocated kit can link applications with its own Rust backend and LLD. The host still supplies a macOS SDK for Apple targets.
- Added a shared [project context index](PROJECT-CONTEXT/README.md) and [contributor instructions](AGENTS.md) for development decisions and verification.
- Create an application with `rustv new`, a library with `rustv new --lib` or a visual project with `rustv new --lantern`. [RustV.toml](docs/toolchain.md#rustv-projects) selects an entry, source files and local dependencies. Use `rustv sources` to inspect the result.
- Edit multiple RustV files in the [offline playground](docs/playground.md), jump to errors across tabs and download a project that runs with the CLI. Export whole Lantern projects with `rustv web --playground`, including assets relative to each file.
- Format sources and tests with `rustv fmt`. Use `--stdout` for a single-file preview or `--check` in CI. Formatting leaves local dependencies untouched.
- Discover and run tests with `rustv test`, select cases with `--filter` and time benchmarks with `--bench`. New library projects include a test. [std test](docs/api/test.md) provides assertions for native and browser programs and fixture readers for native suites.
- [Manage the local SDK](docs/portable-sdk.md#manage-a-development-sdk) with `rustv doctor`, `rustv docs` and `rustv update`. Check for a newer stable release, install a selected version or verify an offline archive before switching kits.

### Changed

- `rustv doctor` checks installed target packs and prebuilt runtime digests. Its full check links all selected platforms and runs a test program only when a host target is present. Portable SDK preparation uses the correct target linker for Rust dependencies that produce shared libraries.
- Development builds identify themselves as `0.0.3-dev`. Local installers accept development SDKs while the online installation commands keep using the latest stable release.
- The development SDK exposes `rustv` alongside `rustv1`. The checkout's `./rustv` runs the native compiler after `make compiler`. Use `./rustv-prototype` for the historical Python subset.
- Check, run and build commands accept the current project. Directory inputs discover sibling sources. Use an explicit file list or set `package.sources` for a smaller selection.

## [0.0.2](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.2) — 2026-12-13

- Shipped portable SDKs for x86-64 and ARM64 Linux, macOS and Windows, with matching Rust and Cargo tools and one-command installers.
- Added the offline manual, interactive playground, 24 Lantern starters and standalone HTML export.
- Extended language and library support with named constants, string interpolation, ordered sets, record updates, nested patterns, SQLite snapshots, loopback HTTP and host metrics.

## [0.0.1](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.1)

- Initial x86-64 GNU/Linux release.
