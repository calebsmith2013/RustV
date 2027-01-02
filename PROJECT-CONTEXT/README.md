# RustV project context

Read the files relevant to your change and keep them current as part of that change. Start with the [contributor instructions](../AGENTS.md) for how this directory and the [changelog](../CHANGELOG.md) are maintained.

| Topic | When to read it |
| --- | --- |
| [Development status](development.md) | Release boundaries, priorities and outstanding work |
| [Licensing](licensing.md) | Runtime exception, contributor terms, credits and distribution checks |
| [Repository layout](structure.md) | Starting points by task, build recipes, library source paths and test suites |
| [Architecture](architecture.md) | Compiler stages, native and browser behavior, standard library and Lantern |
| [RustV migration](migration.md) | Compiler bootstrap, remaining dependencies and RustV replacements |
| [Standard library](library.md) | Native and browser APIs, documentation conventions, tasks and channels |
| [Kernel development](kernels.md) | ELF, PE, the x64 UEFI linker, firmware handoff and emulator tests |
| [Board development](bare-metal.md) | RustV source tools, AVR firmware, memory images and emulator checks |
| [Application libraries](application-libraries.md) | Tensors, dense models, game navigation, panels and sensor protocols |
| [Tensor compute](compute.md) | Precompiled CPU, Vulkan and OpenCL kernels, device tests and measurement limits |
| [Lantern](lantern.md) | Engine and SDL submodule pins, native game hosts, shared game helpers and replay tests |
| [Projects and CLI](projects.md) | Source selection, manifests, CLI names and project tests |
| [Editor tools](editor.md) | Playground traces, language server, offline API catalog, VS Code packaging and tests |
| [RustV Studio](studio.md) | Linux IDE, native adapter, run reviews, AI requests, builds and desktop tests |
| [Verification](verification.md) | Local build commands, target-specific tests, SDK and documentation checks |
| [Portable linking](portable-linking.md) | Prebuilt runtime files, cross-host limitations and multi-target verification |
| [Native Windows](windows.md) | Win64 application modules, directory contact reviews, shared sources and offline coverage |

For current interfaces, check the source and [manual](../docs/README.md). Use `git log -- PROJECT-CONTEXT` to trace decisions that have since changed.
