# RustV project context

Read the files relevant to your change and keep them current as part of that change. Start with the [contributor instructions](../AGENTS.md) for how this directory and the [changelog](../CHANGELOG.md) are maintained.

| Topic | When to read it |
| --- | --- |
| [Development status](development.md) | Release boundaries, priorities and outstanding work |
| [Architecture](architecture.md) | Compiler stages, native and browser behavior, standard library and Lantern |
| [Standard library](library.md) | Native and browser APIs, documentation conventions, tasks and channels |
| [Lantern](lantern.md) | Shared game helpers, scene timing, motion, backend registration and replay tests |
| [Projects and CLI](projects.md) | Source selection, manifests, CLI names and project tests |
| [Editor tools](editor.md) | Playground traces, language server, offline API catalog, VS Code packaging and tests |
| [Verification](verification.md) | Local build commands, target-specific tests, SDK and documentation checks |
| [Portable linking](portable-linking.md) | Prebuilt runtime files, cross-host limitations and multi-target verification |

For current interfaces, check the source and [manual](../docs/README.md). Use `git log -- PROJECT-CONTEXT` to trace decisions that have since changed.
