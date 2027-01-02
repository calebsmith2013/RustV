# What can I build with RustV?

RustV is strongest when you want to write an application in one language, use a broad SDK and let ordinary calls wait for asynchronous work. A command-line program can parse arguments, stream a CSV file, process rows concurrently and publish the result. A Lantern application can use the same data types for simulation, input, sound and rendering.

This page describes RustV 0.0.9. Check `rustv --version` and the [changelog](https://github.com/ktheindifferent/RustV/blob/v0.0.9/CHANGELOG.md) when comparing versions. Source compatibility can change before 1.0.

## Choose a target

| Target | What it does | Where the boundary lies |
| --- | --- | --- |
| [Native executable](toolchain.md#application-builds) | Builds tools, services and applications for Linux, macOS and Windows. The SDK family covers x86-64 and ARM64. | RustV generates Rust and needs a matching backend. Some modules depend on the operating system. |
| [Lantern](lantern.md) | Draws to images or windows, processes input, plays audio, uses textures and models, records input and replays sessions. | Devices and window features vary by host. Check [web support](lantern-web.md#export-from-the-terminal) before sharing a project. |
| [Compiled WebAssembly](cli.md#export-a-console-program) | Packages console programs and [Lantern applications](lantern-web.md) as offline HTML. | The browser has a smaller set of modules. Filesystem, native device and background task APIs need a native build. |
| [Rust host](embedded.md) | Generates a module for a host project or synchronous functions for callbacks and simulations. | Synchronous code cannot wait for tasks. The host supplies its own interfaces. |
| [C or C++ library](native.md) | Produces a static archive and header with exported functions, scalar values, copyable records and borrowed buffers. | This interface excludes ordinary strings, owned collections and the task scheduler. [Slice wrappers](native.md#call-from-a-safe-rust-host) also support a restricted `no_std` subset. |

## Language and tools

- **Model data** with [records and enums](language.md#generic-records-and-enums), tuples, aliases and [recursive boxes](language.md#recursive-data). Use [generic traits](language.md#generic-traits) to support different inputs and [associated types](language.md#associated-types) to name the type an implementation provides. A [`where` clause](language.md#where-clauses) collects requirements on generic parameters.
- **Read binary data** with [fixed-width integers](language.md#fixed-width-integers), [fixed-size arrays](language.md#fixed-size-arrays) and [typed binary layouts](api/binary.md#describe-a-fixed-record). An `array<u8, 4>` carries its length in its type. A [buffered reader](api/streams.md) can fill a record even if the source delivers it in smaller chunks.
- **Transform data** with lists, comprehensions, [custom iterables](language.md#iterate-over-your-own-types), [closures](language.md#inline-callbacks) and [function values](language.md#function-values). Use [ordered keys](language.md#ordered-records-and-enums) for sorted output or [hash maps and sets](api/collections.md#keep-keys-in-insertion-order) for insertion order.
- **Handle failure** with `option`, `result`, `?`, [try blocks](language.md#handle-failure-in-a-block) and [errors with causes and source locations](api/error.md). [`defer`](language.md#run-cleanup-on-block-exit) runs cleanup in reverse order when a block exits, including an early return through `?`. A failed bounds check or overflow can still stop a program.
- **Coordinate work** with `spawn` and the [task library](api/task.md). An ordinary call waits for its result. A function joins spawned children on normal return. Native [worker pools and scopes](api/task.md#reuse-a-worker-pool) bound concurrent submissions. [Parallel iterators](api/parallel.md) process one batch at a time and preserve input order. A [short standalone command](toolchain.md#startup-for-short-commands) can skip the pool of scheduler threads.
- **Develop a package** with [workspaces and dependency locks](toolchain.md#work-with-several-packages), formatting, tests, coverage, benchmarks, watch mode and [editor support](toolchain.md#editor-support). [Fast checking](toolchain.md#check-rustv-without-a-rust-compiler) and [type inspection](toolchain.md#inspect-inferred-types) work without a Rust compiler. A full build checks additional backend and host constraints.

## Find a library

Run `rustv --modules` for your native SDK. Compare [target support](cli.md#list-available-imports) with `rustv --modules --json`. The [built-in functions](api/core.md), [Lantern](api/lantern.md), [precompiled SDK packages](toolchain.md#precompiled-sdk-packages) such as [SQLite](sqlite.md) and [Cargo imports](toolchain.md#importing-a-cargo-dependency) are separate. Check each guide for target requirements.

| Task | Standard modules |
| --- | --- |
| Command lines, processes and host information | [cli](api/cli.md), [docopt](api/docopt.md), [dotenv](api/dotenv.md), [env](api/env.md), [log](api/log.md), [tracing](api/tracing.md), [process](api/process.md), [system](api/system.md), [terminal](api/terminal.md), [time](api/time.md), [calendar](api/calendar.md), [cron](api/cron.md), [semver](api/semver.md) |
| Files, streams, archives and paths | [archive](api/archive.md), [fs](api/fs.md), [glob](api/glob.md), [hash](api/hash.md), [io](api/io.md), [streams](api/streams.md), [tar](api/tar.md) |
| Text, bytes, encoding and source analysis | [buffer](api/buffer.md), [binary](api/binary.md), [packed](api/packed.md), [bytes](api/bytes.md), [editing](api/editing.md), [source](api/source.md), [encoding](api/encoding.md), [regex](api/regex.md), [syntax](api/syntax.md), [text](api/text.md), [unicode](api/unicode.md), [case](api/case.md), [diff](api/diff.md), [fuzzy](api/fuzzy.md), [humanize](api/humanize.md), [crc](api/crc.md) |
| [Relational databases](databases.md) | [db](api/db.md), [mssql](api/mssql.md), [mysql](api/mysql.md), [postgres](api/postgres.md) |
| Structured data, documents and settings | [compression](api/compression.md), [csv](api/csv.md), [decimal](api/decimal.md), [document](api/document.md), [json](api/json.md), [parquet](api/parquet.md), [toml](api/toml.md), [xml](api/xml.md), [bigdecimal](api/bigdecimal.md), [cbor](api/cbor.md) |
| Collections, lazy iteration and algorithms | [algorithms](api/algorithms.md), [collections](api/collections.md), [graph](api/graph.md), [grid](api/grid.md), [navigation](api/navigation.md), [physics](api/physics.md), [plot](api/plot.md), [strokes](api/strokes.md), [history](api/history.md), [iter](api/iter.md), [ranges](api/ranges.md), [seq](api/seq.md), [sketch](api/sketch.md) |
| Failure, optional values, background work and tests | [error](api/error.md), [option](api/option.md), [result](api/result.md), [parallel](api/parallel.md), [task](api/task.md), [test](api/test.md) |
| Numbers, vectors, samples and statistics | [geo](api/geo.md), [math](api/math.md), [matrix](api/matrix.md), [autodiff](api/autodiff.md), [neural](api/neural.md), [hdf5](api/hdf5.md), [safetensors](api/safetensors.md), [numeric](api/numeric.md), [tensor](api/tensor.md), [vision](api/vision.md), [tokenizer](api/tokenizer.md), [transformer](api/transformer.md), [random](api/random.md), [stats](api/stats.md) |
| Boards, firmware, sensors and device protocols | [arduino](api/arduino.md), [firmware](api/firmware.md), [devices](api/devices.md), [sensors](api/sensors.md), [wire](api/wire.md), [modbus](api/modbus.md), [mqtt](api/mqtt.md) |
| Build images, inspect filesystems and boot a kernel | [disk](api/disk.md), [fat](api/fat.md), [initrd](api/initrd.md), [elf](api/elf.md), [pe](api/pe.md), [uefi](api/uefi.md), [devicetree](api/devicetree.md), [multiboot](api/multiboot.md), [psf](api/psf.md) |
| Forms, panels and web pages | [forms](api/forms.md), [layout](api/layout.md), [datagrid](api/datagrid.md), [ui](api/ui.md), [html](api/html.md), [webapp](api/webapp.md), [http_stream](api/http_stream.md), [multipart](api/multipart.md), [sse](api/sse.md) |
| Networking, repository tools and identifiers | [git](api/git.md), [http](api/http.md), [ids](api/ids.md), [lfs](api/lfs.md), [net](api/net.md), [url](api/url.md), [uuid](api/uuid.md), [packet](api/packet.md) |
| Images, sound, animation and input | [audio](api/audio.md), [color](api/color.md), [music](api/music.md), [pcm](api/pcm.md), [dsp](api/dsp.md), [qr](api/qr.md), [avi](api/avi.md), [atlas](api/atlas.md), [raster](api/raster.md), [resample](api/resample.md), [sdl](api/sdl.md), [tween](api/tween.md), [wav](api/wav.md) |
| Storage, cryptography and platform services | [crypto](api/crypto.md), [desktop](api/desktop.md), [service](api/service.md), [storage](api/storage.md), [vault](api/vault.md) |

## Compare RustV, Rust and C

| Decision | RustV | Rust | C |
| --- | --- | --- | --- |
| Reading a value | Ordinary bindings preserve values. Lists, maps and sets can share storage until a write. Handles can share a cursor or other mutable resource. | [Ownership and borrowing](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html) expose moves, references and cloning in the program. | A pointer can give several parts of a program access to the same storage. The programmer manages the lifetime and access rules. |
| Asynchronous work | A plain call waits. `spawn` starts concurrent work. Suspension is less visible at call sites. | [Futures and `await`](https://doc.rust-lang.org/book/ch17-01-futures-and-syntax.html) make suspension explicit. The application chooses how to run futures. | Libraries or platform APIs provide event loops, callbacks and task scheduling. |
| Runtime cost | Snapshots simplify code. A shared collection can need a copy when changed. Text and record reads, reference counting and recursive asynchronous calls can add work. | Borrowing gives direct control over sharing and allocation. The compiler checks lifetime rules. | Direct access to layout, storage and calling conventions fits existing low-level interfaces. The language places more checking on the programmer. |
| Hardware and integration | Host applications and bounded synchronous kernels can call the SDK. A [board compiler](api/arduino.md) generates AVR instructions for a subset of RustV. | [`no_std`](https://doc.rust-lang.org/embedded-book/intro/no-std.html) supports embedded work. Rust also fits adapter crates for APIs that require complex borrows or macros. | [Freestanding C](https://gcc.gnu.org/onlinedocs/gcc/Standards.html) fits firmware, existing C libraries and platform interfaces. |

The C column uses the [C11 committee draft](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n1570.pdf), especially sections 6.2.4, 6.5.3.2 and 7.22.3. Runtime and library choices can change the trade-offs in every column.

## Measure the cost

For five million iterations, RustV and Rust were within 0.2% of each other in instruction count on four of the five workloads. RustV executed about 10% more instructions when reading two fields and checking a text prefix.

The table shows median **millions of user-space instructions** over five rounds on x86-64 Linux. Each sample includes startup, building the input and printing the answer. The [benchmark](toolchain.md#native-execution-speed) rotates program order and checks every result.

| Workload | RustV | Rust | C |
| --- | ---: | ---: | ---: |
| Inline integer arithmetic | 50.4 | 50.3 | 70.1 |
| Same arithmetic in a helper | 50.4 | 50.3 | 70.1 |
| Indexed integer reads | 77.5 | 77.4 | 87.1 |
| Bind a record and read its number and text length | 97.6 | 97.6 | 128.9 |
| Read two fields and check a text prefix | 127.6 | 116.4 | 133.9 |

The compilers were [RustV at 66bac37](https://github.com/ktheindifferent/RustV/commit/66bac37) with `-O`, Rust 1.99 nightly with level 3 optimization and overflow checks, and GCC 14.2 with `-O3`. Reproduce the table with `python3 tools/bench_native.py --instructions --rounds 5` on Linux with `perf`.

Instruction counts alone cannot predict elapsed time. For example, [timing the two RustV versions](https://github.com/ktheindifferent/RustV/blob/main/PROJECT-CONTEXT/development.md#local-lists-and-counters-on-2026-12-16) on the prefix workload showed a 45% reduction in median paired CPU time alongside a 5.8% reduction in instructions. Run `make bench-native` for timing, `make bench-startup` for short commands and a workload from your application before choosing a language on speed alone.
