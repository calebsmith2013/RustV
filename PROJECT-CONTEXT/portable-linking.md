# Portable linking

A portable kit has native drivers and one or more packs with target
libraries and host proc macros. Matching compiler versions alone do not
make independent kits from different hosts interchangeable. Keep Cargo
host builds separate from the foreign shared libraries some crates also
produce. See `install_zig_wrappers` in `tools/build_portable_sdk.py` and
the export-definition handling in `bootstrap/zig.rs`.

## Prebuilt runtimes

The [setup guide](../docs/portable-sdk.md#prepare-native-linker-inputs-once)
documents the five supported targets. Setup still uses the locked Cargo
mirror, rustup components and Zig. `tools/platform_runtime.py` runs one
probe for each Linux GNU and Windows GNU target. It selects named files
from the final LLD command in Zig 0.14.1's verbose output. A different
Zig trace or an incomplete runtime stops setup. Review component notices
before distribution. The Apple SDK stays external.

- `bootstrap/platform_runtime.rs` uses the native toolchain's LLD and
  the pack's startup files and runtime libraries. Windows GNU has a
  native argument adapter in `bootstrap/windows_lld.rs`. An explicit
  target linker takes precedence and disables cache reuse for that link.
- `bootstrap/portable_reuse.rs` includes runtime files and LLD in the
  link input stamps. `rustv doctor` checks recorded runtime digests,
  links every installed pack and only runs an exact host target.
  `doctor --quick` skips the sample links. Neither needs Cargo for
  a prebuilt runtime kit.

Run `python3 tests/runtime_inputs.py`, then use
`python3 tests/prebuilt_runtime.py KIT` on a relocated kit. For two
or more targets, also run `python3 tests/multi_target.py KIT` and
`python3 tests/portable_reuse.py KIT`. File headers and successful links
do not prove that an executable runs on another system. Cross-check on
the destination platform before shipping.

## Link cache

`bootstrap/portable_reuse.rs` hashes each chunk during the copy. A v1
entry contains the 32-byte input key, 32-byte SHA-256 digest, little-endian
four-byte mode and executable bytes. The digest covers the mode and bytes.
Only the private temporary file gets a placeholder digest. Seek back and
finish the header before renaming. A missing or empty payload, failed
read or mismatched digest causes a relink. Run
`python3 tests/portable_reuse.py KIT` with two or more targets to check
both stages, the byte layout, corrupted entries and failed-link staging.
