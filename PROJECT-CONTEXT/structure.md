# Repository layout

Use the [verification guide](verification.md) to choose a check and the [tests index](../tests/README.md) to locate its inputs.

The [project chooser](../README.md#what-can-i-build) links programmer tasks to working examples, modules and the relevant SDK. Keep the development label separate from the released installer and playground while they differ. The RustV layout check resolves local README links against the index. Keep Markdown destinations on a single line and put sample paths in fenced blocks. Use the manual builder for documentation anchors. After moving an example run `python3 tests/sdk/release_consistency.py` and `make check-layout`.

## Find a starting point

| Change | Source | First check |
| --- | --- | --- |
| Language or diagnostics | [Scanner](../compiler/scanner.rv), [syntax](../compiler/syntax.rv), [inference](../compiler/inference.rv), [instruction selection](../compiler/instructions.rv) and [the seed driver](../bootstrap/compiler.rs) | `make check-language` |
| Standard import | [RustV implementations](../core/README.md), [adapters and packages](../stdlib/README.md) and [API pages](../docs/api/) | `python3 tools/standard_signatures.py` |
| Operating systems and devices | [Freestanding code](../core/native/), [firmware tools](../examples/os/) and [board examples](../examples/arduino/) | `make check-os` or `make check-arduino` with the [emulator prerequisites](verification.md) |
| Games and UI | [Shared game code](../core/lantern/), [widgets](../core/ui/), [native host](../native/) and [web host](../web/) | `make check-lantern-web` |
| Browser or manual | [Playground](../playground/), [guides](../docs/) and [site builder](../tools/build_docs.py) | `make check-docs` |
| Distribution | [Build rules](../mk/README.md), [portable builder](../tools/build_portable_sdk.py) and [SDK tests](../tests/sdk/) | `python3 tests/sdk/release_consistency.py` |

The [architecture notes](architecture.md#compiler) describe how changes to a RustV compiler component reach the three stages. Keep the inputs in [compiler/](../compiler/) and generated translations in `build/`. Use `make check-bootstrap` for stage agreement.

## Build recipes

[The root Makefile](../Makefile) sets the default goal and includes [the rule groups](../mk/README.md). Some variables expand as Make reads a rule. Load shared inputs before the compiler and library recipes. Keep the main `check` prerequisites ahead of the extra Gitbox checks so their order is stable.

`GENERATOR_RULES` names the files that can change a translation. Include the relevant recipe file when adding another generator. The timestamp check uses all prerequisites, so pass only the source files to the translator. Changes limited to a test recipe should leave generated sources alone.

The [contract runner](../tools/contracts.py) copies all the `.mk` files, the Makefile and the verified SDL inputs into each isolated tree. [Coverage discovery](../tools/contract_coverage.py) uses the resulting Make database to recover source order. Run the following checks from the root.

```sh
make -nB build/tensor.rs
python3 tests/compiler/generated_sources.py
python3 tests/compiler/staged_build.py
python3 tools/contracts.py --list
```

After `make compiler build/rustv2`, run `python3 tests/contract_runner.py` to verify the second snapshot independently of a submodule checkout.

Run `make -j2 check-contracts` and check for jobserver warnings even when Make succeeds. With GNU Make 4.4, repeat with `--jobserver-style=pipe`. Python closes inherited pipe descriptors. The Make queries and coverage builds in [contract coverage](../tools/contract_coverage.py) can still reopen a named pipe. Timed commands in `invoke` cannot safely borrow a slot because a worker can exit while returning it or a timeout can stop the entire process group. The RustV probe in `tests/contract_runner.py` checks that the parent keeps its settings and the timed child receives neither format.

## Library sources

The [shared module list](../stdlib/modules/shared_modules.rv) binds core
implementations directly in both `stdlib/modules/lib.rv` and `web/runtime/lib.rv`.
Use `shared_module!(name);` only when the generated module needs the common
prelude and no host adapter or extra aliases. `mk/library.mk` and
`tools/build_portable_sdk.py` lower the list after building the importer.
`tools/docs_api.py` reads the original RustV declarations. Run
`python3 tests/stages/module_targets.py` and `python3 tests/compiler/generated_sources.py`
to compare registrations, targets and build inputs. `make check-bootstrap`
compares this shared list with the stage-two translation. The 0.0.2
synchronous compiler also accepts `for _ in 1..width` in `core/time/utc.rv`.
Keep that formatter usable by older package-only installs.

See the [core index](../core/README.md) for a map by topic. Most primary files follow `core/<name>/<name>.rv`. Shared codecs, transport and low-level code use family folders, including `core/database/`, `core/compression/` and `core/runtime/`. Start from the [API directory](../docs/api/README.md) when a public import spans files. Maintain unique RustV basenames across these folders. The build generates flat names in `build/` and direct contract tests may translate temporary copies of individual files. The [SDK index](../tools/sdk_packages.py) and [library rules](../mk/library.mk) both reject collisions.

- Keep a short comment immediately above each declaration, including
  private helpers, host functions and foreign function declarations.
  Run `make check-layout` against the Git index to check both the guides
  and source annotations. See [the annotation rules](../tools/repository/annotations.rv).
- The native provider and compatibility directories in `stdlib/` describe
  their boundary and test command in each README. Start at the [service
  client index](../stdlib/service_clients/README.md) for build requirements
  and [client test guide](../tests/programs/service_clients/README.md)
  for the local protocol checks.
- Keep the [checks guide](../.github/CHECKS.md) at `.github/CHECKS.md`. [GitHub prioritizes a README directly under `.github/`](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/about-readmes) over the project introduction. `tools/repository/guides.rv` keeps the usual README requirement in nested folders such as `.github/workflows/`.
- Run `make check-layout` in a checkout after staging source paths and directory guides. [The RustV checker](../tools/repository/README.md) uses the Git index to ignore build products and submodule internals. It also checks for one API index link per published module. The manual builder treats `docs/api/README.md` as navigation.
- Write a `//` description immediately above each named RustV library function, including private helpers, methods, trait signatures, exports and host declarations. [The scanner](../tools/repository/annotations.rv) checks every tracked RustV source under `core/`, `native/`, `stdlib/`, `web/runtime/` and `playground/wasm/` in the same `make check-layout` run. No folder list needs updating when a module is added. The two pinned submodules maintain their own sources. It pairs brackets through `std source` to associate a comment with the full block of adjacent native attributes. Compare semantics with the function body and API guide during review. Edit portable SDL in its own repository and [refresh both pins](lantern.md) to keep the offline copy identical.
- The directory index `docs/api/README.md` is separate from the per-module files read by `tools/docs_guides.py`. API summaries use the first sentence. Keep line breaks as spaces and preserve adjacency around inline code. Run `make docs` and `node tests/browser/docs_api.cjs` for the wrapped `bytes.find` and `bytes.split_once` descriptions.
- The synchronous registry embeds `core/<name>/<name>.rv` for the primary modules in `embedded_modules!`. Its diagnostics must identify the same file. Use `sdk_packages.core_source` in tools that also need to find private helpers by stem.
- The library build uses the filename to find the primary source. List extra inputs explicitly in compilation order. The [portable builder](../tools/build_portable_sdk.py) and [API collector](../tools/docs_api.py) must agree with that order. Check the [compiler includes](../bootstrap/synchronous.rs) and [SDK packaging](../tools/package_native_sdk.py) for other consumers before moving a source. The target-native package shares the portable frontend and library
  generators. Keep full-only inputs in `generate_native` and check both
  profiles against `CORE_MODULES` and `SDK_SUPPORT` with
  `python3 tests/compiler/generated_sources.py`.
- Keep `embed_bytes` inputs beside their source. Check the matching generator in `tools/` and the [license inventory](../tools/docs_licenses.py) when moving a table.
- Include the extensionless [prototype](../rustv-prototype) in path searches. It reads [Lantern declarations](../core/lantern/lantern.rv) and [texture lookup](../core/lantern/texture_pixel.rv) directly. Its parser still needs the [original geometry routines](../tools/prototype/lantern_math.rv). Run `python3 tests/compiler/records.py` after moving these files.
- The contract reports use repository-relative source paths with forward slashes, including subdirectories. File paths change the source ID. Collect new measurements after a move. [Test Lab](../tools/test_lab/model.rv) can still open existing reports with flat source paths.

Run these checks after `make compiler build/rustv2`.

```sh
python3 tools/standard_signatures.py
python3 tools/target_matrix.py
python3 tests/compiler/stdlib_sources.py
python3 tests/stages/module_targets.py
python3 tools/stdlib_progress.py --json
python3 tools/contracts.py --list
make check-bootstrap check-contracts
```

## Native adapters

The [SDK source index](../stdlib/README.md) covers the host workspace. Keep the public adapter declarations in [modules/lib.rv](../stdlib/modules/lib.rv) and list generated adapters in [bindings.list](../stdlib/modules/bindings.list). Companion implementations share family folders. [Types](../stdlib/modules/types/) can also be included by the synchronous compiler and WebAssembly builds.

The [API collector](../tools/docs_api.py) expands a literal Rust include relative to the file that contains it. It resolves `pub use super::` against the crate root and local re-exports against their module. Check both [the compiler's embedded paths](../bootstrap/synchronous.rs) and [the playground](../playground/wasm/wasm.rv) after a move. In particular the compiler replaces the embedded byte and text module declarations verbatim.

Run `python3 tests/compiler/generated_sources.py` to check isolated Make rules, a nested primary source, duplicate filenames and timestamp handling. The compiler and runtime input checks follow `include!` and out-of-line modules, including `#[path]` declarations such as the snapshot helper in `stdlib/runtime/trace.rv`. Include every seed input in `COMPILER_SOURCES` in `mk/inputs.mk`, even a RustV component embedded verbatim with `include_str!`. Add bindings used only after the bootstrap to `STAGED_COMPILER_SOURCES`. The bundled driver check compares its Make prerequisites with the compiler source tree, excluding modules specific to the portable SDK builder. Keep sources from all target configurations in `RUNTIME_SOURCES`. `python3 tests/stages/module_targets.py` compares the synchronous inventory to the [embedded table](../docs/embedded.md) and checks the companion files, including the JSON string helper used by tracing. Run `python3 tools/standard_signatures.py` to check comparison support as well as signatures. Regenerate metadata after changing RustV record modifiers, including SDL records.

## Test programs and browser checks

Program paths under `tests/programs/<topic>/` are explicit. The SDK checks run from temporary directories and can use a compiler from a different installation. Resolve repository inputs from the driver file. Keep the driver's working directory available for relative application data and outputs.

- Put paired RustV files, replay data and reference adapters together. For example, [the native fault checks](../tests/programs/kernel/uefi_faults.rv) use a small [faulting program](../tests/programs/kernel/native_fault.rv). Keep file basenames stable when a diagnostic or debug record contains the source name.
- The [language matrix](../tests/sdk/language_programs.py) keys expected output by topic and program. The [manual comparison](../tests/sdk/docs.py) retains the short case IDs used by the browser. The [SDK package checks](../tests/stages/sdk_signatures.py) select programs by package name.
- Node entry points and their local helpers live in `tests/browser/`. Build the worker with `make docs`. Run `python3 tests/sdk/language_programs.py --playground` and `node tests/browser/type_arguments.cjs`. Run `python3 tests/sdk/language_programs.py build/rustv1` for the corresponding native programs.
- The RustV contract runner scans `tests/contracts/` independently. Application projects, generated starters and exercise ZIPs retain their own test layouts.

## Running the drivers

The [tests index](../tests/README.md) names the driver groups. Keep shared helpers next to their callers so a driver still works when invoked directly from a temporary directory. For a helper used across suites, resolve its directory relative to `__file__`. The SDK installer, release qualification scripts and Gitbox checks run several drivers by name. Both `make check-gitbox-mcp` and [full SDK qualification](../tests/sdk/full_sdk.py) discover scripts under `tests/gitbox/mcp/` and fail on an empty list.

Check path changes outside the checkout after `make docs compiler build/rustv2`.

```sh
root=$PWD
(cd build && python3 "$root/tests/sdk/language_programs.py" --playground)
(cd build && python3 "$root/tests/stages/type_arguments.py" "$root/build/rustv1")
python3 -m compileall -q tests
```
