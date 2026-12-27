# Process environment

Use `use std env;` to read process variables, temporary paths and the current process ID.

[API guide](../../../docs/api/env.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Locate a cache directory | `env.path`, `env.get`, `env.os` |

The [native adapter](adapter.rv) reads the operating system's native values. Both command and full SDKs use it. For project settings, see [the dotenv parser](../../../core/dotenv/README.md).

Exercise the environment and project settings with `make check-project-tools`.
