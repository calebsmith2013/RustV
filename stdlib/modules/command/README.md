# Command and file adapters

Applications import [cli](../../../docs/api/cli.md), [process](../../../docs/api/process.md),
[system](../../../docs/api/system.md), [fs](../../../docs/api/fs.md) or
[io](../../../docs/api/io.md). The compiler uses these native RustV sources
when an operation needs a host handle or an operating system call.

| Source | Responsibility |
| --- | --- |
| [cli.rv](cli.rv) | Pass process arguments to the [command parser](../../../core/cli/) |
| [process.rv](process.rv) | Launch child processes and manage their I/O and exit status |
| [system.rv](system.rv) | Run clipboard and desktop notification helpers on workers |
| [files.rv](files.rv) | Connect file, directory, stream and local transport implementations to the SDK |

The [binding list](../bindings.list) also covers [typed CSV](../csv/),
[filesystem operations](../fs/), [input and output](../io/),
[local connections](../net/) and [platform calls](../platform/).
Each line is relative to `stdlib/modules/`. Keep the list sorted and give
each source a unique filename. The build translates `folder/name.rv` to
`build/host_name.rs` for the bootstrap backend. Edit the RustV source.

Run `make standalone-sdk` for the command SDK or `make compiler` for the
full SDK. Run `make check-standard` to exercise filesystem events and
native path handling. [Transport tests](../../../tests/programs/runtime/adapters/)
use private types and compile only in the test configuration.
