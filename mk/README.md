# Build rules

Run Make from the repository root. The [Makefile](../Makefile) sets the default goal, defines the main commands and loads these files in order.

| Look here | For |
| --- | --- |
| [inputs.mk](inputs.mk) | Compiler sources, runtime inputs, SDK libraries, portable guides and offline dependencies |
| [compiler.mk](compiler.mk) | Cargo preparation, imports, checked writes and the three compiler stages |
| [library.mk](library.mk) | Module translation order, embedded assets, library artifacts and SDK versioning |
| [standalone.mk](standalone.mk) | Native command, Linux service, developer and [compute](../docs/toolchain.md#build-a-linux-compute-sdk) kits with first-party packages |
| [ide.mk](ide.mk) | Build RustV Studio, stage it in a Linux SDK and run isolated desktop tests |
| [embedded.mk](embedded.mk) | `compiler-os`, `check-os`, `compiler-arduino` and `check-arduino` |
| [playground.mk](playground.mk) | WebAssembly, the graphics interface and generated Lantern helpers |
| [docs.mk](docs.mk) | Manual, playground checks, API examples, starters and the editor extension |
| [check/bootstrap.mk](check/bootstrap.mk) | Stage comparisons, compiler integration checks and the bootstrap report |
| [check/contracts.mk](check/contracts.mk) | RustV contracts and Test Lab |
| [check/standard.mk](check/standard.mk) | Standard library integration checks |
| [check/suites.mk](check/suites.mk) | Directory guides, language, system, example, interop and port checks |
| [gitbox.mk](gitbox.mk) | Gitbox, MCP and reference comparisons |
| [linux.mk](linux.mk) | Linux archives and full SDK tests |
| [lantern.mk](lantern.mk) | Lantern standalone, native and web compilers, adapter comparisons, tests and SDK archives |
| [platform_http.mk](platform_http.mk) | Win64 and Android JSON clients for direct source builds and local transport tests |
| [windows.mk](windows.mk) | Local Win64 API library, header layout checks, executable fixtures, examples and coverage |
| [winldap.mk](winldap.mk) | Active Directory source library and offline host and Win64 tests |

Use `make -n check-standard` to inspect a suite or `make -nB build/tensor.rs` to see the inputs to one generated module. For the programs behind these commands, see the [test index](../tests/README.md).

After adding a library folder, run `python3 tests/compiler/generated_sources.py`. It checks the file lists used to rebuild the SDK, tests a nested source in isolation and verifies that a duplicate filename reports both paths.

When copying the build rules into an isolated tree, include `Makefile` and `mk/`. The [layout notes](../PROJECT-CONTEXT/structure.md) cover generation timestamps and source snapshots.
