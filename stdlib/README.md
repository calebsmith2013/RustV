# Standard library and SDK

Use [core](../core/README.md) to edit the algorithms behind a standard import.
Use this tree for [native adapters](modules/README.md), [runtime services](runtime/),
[bundled SDK packages](packages/README.md) and the pinned game libraries.
The [API index](../docs/api/README.md) links each import to its sources
and tests. The [migration notes](../PROJECT-CONTEXT/migration.md) explain
how to measure the remaining native code and dependencies.

[The RustV Runtime Exception](../RUNTIME-EXCEPTION.md) applies to original
RustV runtime code, including code generated for applications. Keep the
[GPL](../LICENSE) and applicable [component notices](../CREDITS.md).

## Follow an import

1. Look up the name in [the API reference](../docs/api/). For example, [`std http`](../docs/api/http.md) starts in [http.rv](../core/http/http.rv) with [protocol helpers](../core/http/).
2. [modules/lib.rv](modules/lib.rv) declares the native adapters. For HTTP, follow [http.rv](modules/http/http.rv) into the [client and server transports](modules/http/). [modules/types/](modules/types/) contains shared type declarations for adapters and compiler targets.
3. Find [the RustV contracts](../tests/contracts/stdlib/) and the appropriate [integration suite](../tests/README.md). See the [development notes](../PROJECT-CONTEXT/library.md) for the signature and target checks.

## Where to work

| Location | Contents |
| --- | --- |
| [lib.rv](lib.rv), [prelude.rv](prelude/prelude.rv), [executor.rv](runtime/executor.rv) | Runtime entry point, prelude and asynchronous execution |
| [Certificate checks](certificate_checks/README.md) | Certificate paths, server names, signature profiles and revocation lists |
| [TLS sessions](tls_sessions/README.md) | Handshakes, authentication, session cache and record I/O |
| [TLS provider](tls_provider/README.md) | Record protection, key exchange and signatures through AWS-LC |
| [Shared host](shared_runtime/README.md) | Optional executor and asynchronous I/O for native callers |
| [modules/](modules/) | Standard module entry files and [portable checks](../tests/programs/runtime/modules/) |
| [Executor tests](../tests/programs/runtime/executor/) and [private module tests](../tests/programs/runtime/modules/) | Worker lifetimes, cancellation, storage and socket progress |
| [fs](modules/fs/), [io](modules/io/), [net](modules/net/), [http](modules/http/) | Filesystem operations, watchers, streams, sockets and HTTP transports |
| [bytes](modules/bytes/), [text](modules/text/), [regex](modules/regex/), [csv](modules/csv/), [json](modules/json/) | Byte and text storage, matching, record adapters and streaming data |
| [hash](modules/hash/), [random](modules/random/), [stats](modules/stats/) | Digest streams, entropy and table adapters |
| [git](modules/git/), [platform](modules/platform/), [task](modules/task/) | Repository integration, desktop and service hooks, worker and task state |
| [SDL adapters](modules/sdl/), [SDL sources](sdl/), [Lantern pin](lantern.lock) | Graphics and device integration. See the [engine notes](../PROJECT-CONTEXT/lantern.md) for the pinned repositories. |
| [Platform HTTP](platform_http/) | Shared HTTP policy and source builder for native clients |
| [Android client](android/) | Bounded HTTP requests through the device's Java runtime in RustV-SDL applications |
| [Windows libraries](windows/) | Native desktop, environment and domain APIs, Active Directory contacts and WinHTTP for standalone Win64 source builds |
| [Temporary files](temporary/) | Entry guards, named publication, anonymous files and platform identity checks |
| [Embedded host URLs](host_url/) | The native `url::Url` interface backed by the shared RustV parser |
| [SQLite driver](sqlite_driver/) | Shared connection, statement and row handling for the snapshot reader and transaction writer |
| [packages/](packages/) | Individually selectable SDK packages, each with its own manifest |
| [Cargo.toml](Cargo.toml), [vendor/](vendor/) | Workspace membership and inputs for offline builds |

Build from the repository root with `make compiler`. Generated RustV translations and SDK artifacts go in `build/`. See [repository layout](../PROJECT-CONTEXT/structure.md) for path conventions and [verification](../PROJECT-CONTEXT/verification.md) for target-specific checks.

[Unix handle operations](runtime/unix.rv) apply [RustV open rules](../core/fs/unix_open.rv)
to file samples, lock files and directory lookups.
