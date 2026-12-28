# Repository operations

Public Git calls, history and working tree status connect
[the RustV git sources](../../../core/git/README.md) to the native SDK.

The [Linux developer kit](../../../docs/toolchain.md#build-a-linux-developer-sdk)
uses [git_system.rv](git_system.rv) for the system libgit2 1.9 ABI.
Configuration sizes and field offsets are checked at build time.
The full SDK keeps its bundled engine. Both profiles share the handle
lifetimes in [git_driver.rv](git_driver.rv). Run `make check-developer-sdk`
to check repository operations after moving the kit.

- [git.rv](git.rv) opens repositories, reads trees and blobs, and stages a fast-forward for review before it changes the checkout.
- [git_public.rv](git_public.rv) selects the public transport and handles unsupported formats.
- [git_history.rv](git_history.rv) bounds the time and output of history and search queries.
- [git_status.rv](git_status.rv) reports branch, index and worktree changes.
- [lfs.rv](lfs.rv) starts the [RustV checkout helper](../../../tools/document-engines/checkout.rv) inside the full Linux SDK's Git sandbox. The [SSH transport](../../../tools/document-engines/transport/) runs OpenSSH in a separate sandbox. See the [LFS API](../../../docs/api/lfs.md).

Run `python3 tools/contracts.py stdlib.git` to check repository operations.

See [the git API](../../../docs/api/git.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.
