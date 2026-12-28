# Linux developer kit installer

Run `make developer-kit` from the repository root to build the combined
command and game SDK, [RustV Studio](../ide/README.md) and the installer.
The [installation guide](../../docs/toolchain.md#install-a-linux-developer-kit)
covers local installs, offline documentation and upgrades.

## How the two programs work

1. [prepare.rv](prepare.rv) checks a trusted local build against the
   [command profile](../command_profile.rv), toolchain identity and engine
   locks. It writes an ordered file list into a private build directory.
2. The build compiles [install.rv](install.rv) with a copy of
   [embedded.rv](embedded.rv) beside that list, the current license,
   [user guide](guide.md) and version. This binds the verifier to that
   build without storing checkout paths.
3. [catalog.rv](catalog.rv) inventories both copies by relative file
   name, owner execute bit, size and SHA-256. Installation uses a staging
   directory beside the requested destination. The installer compares
   the staged tree with the embedded list before publishing it.

Build from a trusted checkout. Keep the original installer for independent
checks of a moved copy. The file list cannot authenticate the origin of
the installer itself. A build's optional `site` link is skipped. Use
`make developer-kit-manual` to include the generated site as real files.

Run `make check-developer-kit` to exercise the [receipt tests](../../tests/programs/lantern/kit_receipts.rv),
move an installation, run two applications and check rejection of an
existing destination and a modified SDK identity.
