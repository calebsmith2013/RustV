# Tests

Start with the [verification guide](../PROJECT-CONTEXT/verification.md) for prerequisites and commands. Run Make targets from the repository root.

| Directory | What belongs here |
| --- | --- |
| [contracts](contracts/) | RustV suites for the library, language, compiler, kernels and Lantern. See [contract tests](../docs/contract-tests.md) for selection and coverage. |
| [programs](programs/) | Source programs, native adapters and replay inputs used by integration checks. Keep related inputs in the same topic folder. |
| [browser](browser/) | Node and browser checks for the playground, compiled WebAssembly, the editor and the manual. |
| [stages](stages/) | Cross-stage programs and API examples. These share [module_examples.py](stages/module_examples.py) and accept compiler paths. |
| [compiler](compiler/) | Parser, diagnostics, editor integration, projects, incremental builds and compiler performance. |
| [library](library/) | Standalone checks with host services, fixtures or custom runtimes. |
| [windows](windows/) | Native Win64 application checks with synthetic domain settings and linked resources. |
| [sdk](sdk/) | Installation, packaging, native targets, Lantern, manual builds and target comparisons. |
| [interop](interop/) | Native libraries and Rust imports. |
| [gitbox](gitbox/) | Port integration, including the [MCP server](gitbox/mcp/). |
| [fixtures](fixtures/) | Shared sample data for test drivers. |

Keep [the contract runner](contract_runner.py) and [the test report check](test_lab.py) at this level. They exercise the test infrastructure itself.

## Find a program

Use the feature name to find the test driver and its inputs. For example, [type_arguments.py](stages/type_arguments.py) and [type_arguments.cjs](browser/type_arguments.cjs) both exercise [the portable JSON program](programs/types/type_arguments_json.rv). The native run also exercises [file storage](programs/types/type_arguments_snapshot.rv).

```sh
git grep -n type_arguments -- Makefile mk tests
make compiler build/rustv2
python3 tests/stages/type_arguments.py
make docs
node tests/browser/type_arguments.cjs
```

For applications, see [Run tests and benchmarks](../docs/toolchain.md#run-tests-and-benchmarks).
