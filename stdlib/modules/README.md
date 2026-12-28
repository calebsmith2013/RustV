# Standard module adapters

[lib.rv](lib.rv) connects compiler-visible modules to the native SDK.
Start in [core](../../core/README.md) for the RustV source underlying a
call. This directory contains the remaining host implementations,
type bridges and bindings to generated code.

[shared_modules.rv](shared_modules.rv) lists modules that use their core
implementation unchanged in both the native SDK and compiled web programs.
Each `shared_module!(name);` loads the generated body for `name`. Register
these modules here in alphabetical order. Put platform-specific wrappers
in the matching subdirectory and declare them in the host that needs them.

[bindings.list](bindings.list) identifies the native RustV adapters shared
by the SDK builders. Each path is relative to this directory. A unique
filename such as `task/tasks.rv` produces `build/host_tasks.rs`. The
[bootstrap fragments](../../bootstrap/values/) have a separate list
so their generated code can be checked against the original sources.

[tasks.rv](task/tasks.rv) shares task groups, channels, deadlines and worker
pools with both runtimes. The [test adapter](test/README.md) records
selection events for controlled-clock tests in both SDKs.

[command_modules.rv](command_modules.rv) connects the full and standalone
kits to [environment values](env/README.md), the [URL adapter](url/README.md),
[bound SQL](../../core/database/README.md) and [parallel iterators](../../core/parallel/README.md).
Both also include the [syntax worker](syntax/README.md). The portable
library without the full feature leaves that worker out.

The [Linux service kit](openssl/README.md) adds TLS and cryptography
to the same native command adapters. Run `make check-service-sdk` to
exercise both providers after relocating the kit.

[standalone.rv](standalone.rv) connects the same generated bodies to the
standalone runtime. [files.rv](command/files.rv) shares process, filesystem and local stream adapters between the two builds. It uses [encoding_values.rv](encoding/encoding_values.rv) for
scalar operations needed inside protocols and shared digests for UUIDs. The full [encoding.rv](encoding/encoding.rv)
also provides the authenticated decryption and digest APIs.

The [command bindings](command_modules.rv) connect the hosted SDK and
[standalone root](standalone.rv) to the same RustV file, record and
media adapters. Run `make check-standalone-sdk` to test a relocated kit.

| Boundary | Files |
| --- | --- |
| Buffers and encoded data | [Bytes](bytes/README.md), [compression](compression/README.md), [text](text/README.md), [regular expressions](regex/README.md), [CSV](csv/README.md), [JSON](json/README.md), [TOML](toml/README.md) |
| Desktop and services | [Windows and displays](desktop/), [document extraction](document/), [timers](service/) and [vault storage](vault/) |
| Processes and machines | [Environment](env/README.md), [platform](platform/README.md), [tasks](task/README.md), [files](fs/README.md), [saved data](storage/README.md), [I/O](io/README.md) |
| Network and repositories | [Sockets](net/README.md), [HTTP](http/README.md), [Git](git/README.md) |
| Numeric and media | [Statistics](stats/README.md), [random sources](random/README.md), [hashes](hash/README.md), [colors](color/README.md), [QR codes](qr/README.md), [images](raster/README.md), [SDL](sdl/README.md) |
| Documents and command lines | [Compressed archives](archive/README.md), [XML events](xml/README.md), [Unicode](unicode/README.md), [usage matching](docopt/README.md) |
| Audio files | [WAV buffers and playback](wav/README.md) |
| Cross-target support | [Shared types](types/README.md) and [portable tests](../../tests/programs/runtime/modules/) |

Check public declarations with `python3 tools/standard_signatures.py`.
The [API index](../../docs/api/README.md) shows the supported entry points.
