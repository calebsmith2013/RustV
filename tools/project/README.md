# Project settings, database migrations and assistant tools

[Project commands](../../docs/toolchain.md#configure-project-settings) embed RustV programs. Each uses [`std dotenv`](../../docs/api/dotenv.md). The [bootstrap launcher](../../bootstrap/project_tools.rs) resolves the project root. The settings and assistant tools share the regular-file checks in [files.rv](files.rv). The editor requests a [screen session](../../docs/api/terminal.md#read-individual-keys-in-the-alternate-screen) only when both standard streams are interactive.

| Command | Source |
| --- | --- |
| `rustv env` | [Save and line commands](env.rv), [full-screen fields](screen.rv) and [key decoding](keys.rv) |
| [`rustv db`](../../docs/databases.md#migrate-a-project-database) | [Planner](db_main.rv), [migration history](db_history.rv), [SQLite](db_sqlite.rv) and [server sessions](db_server.rv) |
| `rustv mcp` | [Read-only tools and resources](mcp.rv) and [JSON-RPC session](rpc.rv) |

The `rustv_api` tool returns an optional `example` for fieldless SDK enums in `names` and `query` results. It shows a complete RustV `match` over the declared choices. The optional `unavailable` field contains the installed compiler’s advice when a module or operation needs another SDK or component. The original `prefix` results keep their name and signature format.

[Linux Studio kits](../../mk/ide.mk) also ship a prebuilt copy of the MCP program. The launcher selects the matching helper beside the compiler or builds from embedded sources. Each launch gets a new catalog and project selection.

Each program has its own `main`. Run `make check-project-tools` to build them separately and run [their tests](../../tests/stages/project/README.md). Use synthetic data in examples and preserve the boundary that keeps configuration values out of display data and tool results.
