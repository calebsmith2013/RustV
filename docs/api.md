# RustV API guides

Use the [API index](index.html#api) to look up a name, an argument type or a task. For example, search for `tar` and open [`archive.create`](index.html#api/archive.create). Its example shows where the output goes, how to add members and when the archive becomes visible. The [archive guide](api/archive.md) also shows how to choose permissions.

## Read a signature

Select a type in a call’s signature to read about its [values and fields](api-types.md). The links below each type show where it appears. In the interactive guide, select any filter below to try it. You can also type filters in the API index or the documentation search.

If you only know the start of a name, try `returns:arch`. Press Enter to accept a single suggestion. For several choices, press the down arrow to reach the first one and Tab to move between them.

- `type:archive.Writer` finds every call that uses an archive writer.
- `returns:archive.Writer` finds the two ways to open one. It also matches a writer inside `result<archive.Writer>`.
- `takes:archive.Writer` finds the calls that add files, add links or finish the archive.
- `takes:archive.Writer finish` narrows the results to calls that also mention finishing.

`archive.create(path destination) -> result<archive.Writer>` takes a path and returns either a writer or an error. The type comes before the parameter name. At a call site, pass the value alone. In a function returning a compatible result, `?` passes a failure to the caller and gives you the successful value.

- `result<T>` uses a text error. A second type in `result<T, E>` identifies a different error type.
- `option<T>` represents `some(value)` or `none()`. Use `if let` or `match` to handle a missing value.
- Letters such as `T`, `K` and `V` stand for your types. For example, `map<text, int>()` creates an empty map from text keys to integer values.
- `fn(T) -> U` describes a callback that takes one value. Pass a [named function](api/seq.md) or an [inline callback](language.md#inline-callbacks) like `|n| n + 1` or `|n| { return n + 1; }`. For `fn() -> T`, a [fallback](api/option.md#choose-a-name-only-when-needed) can start with `||`.
- A `?` after a parameter name marks an optional argument. For [`sorted_by`](api/core.md#sort-by-a-key-or-comparison), omit `limit` to return the whole sorted list.
- Calls that update a collection in place take a mutable binding or a field of one. The [collections walkthrough](collections.md) explains how snapshots behave.

## Run an example

Open **Worked examples** in the API index to search programs by task. Use `uses:archive.file` to find examples that add a file to an archive. Combine filters such as `uses:archive.file uses:archive.finish` to see both operations together. **Find examples** keeps your current search and module selection.

Select a title to read the example in its guide, or choose **Playground** beside it to edit the code immediately. Lessons open directly in the editor. Try `uses:seq.chunk_by uses:seq.filter_map_indexed` to find the [station log walkthrough](sequences.md#build-a-stop-report). Search also follows named callbacks. For example, `uses:text.lower` finds programs that pass `text.lower` to `seq.chunk_by`.

Follow an underlined call in a code example to read its reference. Use Back to return to the example. **Wrap lines** fits long lines to your screen and starts on for narrow windows. Copying or downloading keeps the original source.

Choose **Playground only** to filter calls available in the browser. **Run here** runs the printed program with its sample inputs and shows the result below the code.

Choose **Playground** to edit the whole program, including project files when needed. Live examples open there so you can interact with the canvas. **Run** tries your changes. **Reset** restores the original example. [Browser limits](playground.md#understand-the-browser-target) explain how the worker handles input, files and time.

**Playground output** shows what the unmodified program prints with no arguments or input. Try the [sequence example](api/seq.md#compare-runs-of-three-turns) in the playground and follow the exercise below the editor. Expand **Original output** under the console to compare the scores without losing your edits.

### Build a native program

Download the example as `main.rv` into a scratch directory. If the download is a project, extract its files together. Check the example’s inputs and output paths first. With the compiler on your path, run the following commands.

```sh
rustv1 build main.rv -o example
./example
```

The download includes the imports shown on the call page. Built-ins are available by default. The standard library uses `use std` and the module name. Check the module’s introduction for platform restrictions and any files or tools to prepare.

- [Lantern](api/lantern.md) includes portable vector math as well as drawing and window functions that use an [engine-enabled SDK](lantern.md#build-the-development-sdk). Use that SDK’s `rustv1` for examples marked **Lantern SDK**.
- [Desktop forms](api/desktop.md) and [document converters](api/document.md) use the [full Linux SDK](toolchain.md#multi-file-applications-and-the-linux-sdk).
- A [precompiled SDK package](toolchain.md#precompiled-sdk-packages) uses `use sdk` followed by the package name. If a Rust function returns a future, use [`await_rust`](api/core.md#await-a-rust-future) to get its value.
- The [Rust URL example](api/core.md#adapt-a-rust-library-call) includes a [Cargo manifest](toolchain.md#importing-a-cargo-dependency) and lockfile. Keep them beside `main.rv`. This import requires Cargo and the dependencies listed in the manifest.

### Verify a compressed archive

Download the [`archive.create` example](index.html#api/archive.create) into an empty directory and build it as shown above. Run it there. It prints `Published notes.tar.zst` after `archive.finish` replaces the destination. With a `tar` that supports Zstandard, list the members and print the greeting without extracting any files.

```sh
tar -tf out/notes.tar.zst
tar -xOf out/notes.tar.zst notes/hello.txt
```

```text
notes/hello.txt
latest
Hello, RustV!
```

Run `tar -tvf out/notes.tar.zst` to see where the link points. The path `out/notes.tar.zst` names the archive on disk. Inside it, `latest` and `notes/hello.txt` are both relative to the archive root.

To try a failing export, change the member name in `archive.file` to `"../hello.txt"`, rebuild and run again. The writer rejects the parent directory and closes. The `?` returns the error before `archive.finish` can publish the new file. List the archive again to confirm that the previous two members are still there.

### Build a native library

The [native buffer examples](api/native.md) export functions for a host. Save one example as `main.rv` and generate the header and static library from the same file.

```sh
rustv1 emit-header main.rv -o example.h
rustv1 build-lib main.rv -o example.a
```

Include `example.h` in your C or C++ caller. Link the host with `example.a` and `-lm`. The [native library guide](native.md#borrow-a-byte-buffer) describes the views and writable buffers to pass to the exported function.

### Compile an engine callback

The [engine examples](api/engine.md) contain synchronous functions for a Rust host. Save one as `main.rv` and emit a Rust module.

```sh
rustv1 emit-sync main.rv -o callback.rs
```

Include `callback.rs` in the host and compile it with a compatible LanternEngine dependency. The host supplies the entry point and any live canvas or input. See [embedding RustV](embedded.md#existing-rust-or-webassembly-application) for a caller and [drawing into a host frame](embedded.md#draw-into-a-host-frame) for the canvas setup.

## Browse by task

### Language and tasks

- [`core` · Use built-in values and collections](api/core.md)
- [`algorithms` · Search, sort and enumerate choices](api/algorithms.md)
- [`autodiff` · Differentiate a tensor computation](api/autodiff.md)
- [`calendar` · Work with Gregorian dates](api/calendar.md)
- [`collections` · Work with maps, stacks and queues](api/collections.md)
- [`cron` · Schedule recurring jobs](api/cron.md)
- [`error` · Explain failures with error chains](api/error.md)
- [`graph` · Search and order graphs](api/graph.md)
- [`grid` · Work with a rectangular grid](api/grid.md)
- [`history` · Give an edit an undo button](api/history.md)
- [`iter` · Read values on demand](api/iter.md)
- [`log` · Write task diagnostics](api/log.md)
- [`math` · Calculate with integers and floats](api/math.md)
- [`matrix` · Calculate with vectors and matrices](api/matrix.md)
- [`navigation` · Route across weighted terrain](api/navigation.md)
- [`neural` · Train a dense network](api/neural.md)
- [`numeric` · Calculate with complex numbers and polynomials](api/numeric.md)
- [`option` · Work with optional values](api/option.md)
- [`parallel` · Run iterator work on a pool](api/parallel.md)
- [`random` · Draw random values](api/random.md)
- [`ranges` · Work with spans and coverage](api/ranges.md)
- [`result` · Handle success and failure](api/result.md)
- [`safetensors` · Exchange model weights](api/safetensors.md)
- [`seq` · Transform lists in order](api/seq.md)
- [`task` · Coordinate concurrent work](api/task.md)
- [`tensor` · Compute with tensors](api/tensor.md)
- [`tokenizer` · Tokenize bytes and text](api/tokenizer.md)
- [`test` · Check a RustV program](api/test.md)
- [`time` · Measure intervals and format timestamps](api/time.md)
- [`tracing` · Record events and spans](api/tracing.md)
- [`transformer` · Train a causal transformer](api/transformer.md)
- [`tween` · Animate a value or sample a curve](api/tween.md)

### Text and data

- [`bigdecimal` · Calculate with exact decimal numbers](api/bigdecimal.md)
- [`binary` · Read and write binary records](api/binary.md)
- [`buffer` · Assemble and patch byte buffers](api/buffer.md)
- [`bytes` · Inspect and slice binary data](api/bytes.md)
- [`case` · Convert identifier case](api/case.md)
- [`cbor` · Encode and decode CBOR](api/cbor.md)
- [`compression` · Compress and expand byte buffers](api/compression.md)
- [`crc` · Check data with cyclic redundancy checks](api/crc.md)
- [`crypto` · Authenticate data and verify signatures](api/crypto.md)
- [`csv` · Read, write and index CSV records](api/csv.md)
- [`decimal` · Calculate exact amounts](api/decimal.md)
- [`diff` · Compare sequences and text and apply patches](api/diff.md)
- [`editing` · Edit a line of text](api/editing.md)
- [`encoding` · Convert text, bytes and digests](api/encoding.md)
- [`forms` · Validate and submit a form](api/forms.md)
- [`fuzzy` · Measure text similarity and rank fuzzy matches](api/fuzzy.md)
- [`gzip` · Compress and expand gzip data](api/gzip.md)
- [`hash` · Compute BLAKE3 hashes and file checksums](api/hash.md)
- [`hdf5` · Read numeric HDF5 datasets](api/hdf5.md)
- [`html` · Compose HTML pages and forms](api/html.md)
- [`humanize` · Format sizes, durations and counts for people](api/humanize.md)
- [`ids` · Work with sortable and short identifiers](api/ids.md)
- [`json` · Parse, query and serialize JSON](api/json.md)
- [`packed` · Share packed records with a kernel](api/packed.md)
- [`parquet` · Export typed Parquet files](api/parquet.md)
- [`regex` · Find and replace patterns](api/regex.md)
- [`sketch` · Summarize large streams](api/sketch.md)
- [`source` · Inspect and edit RustV source](api/source.md)
- [`sqlite` · Query a read-only database snapshot](api/sqlite.md)
- [`sqlite_store` · Commit a batch of SQLite changes](api/sqlite_store.md)
- [`stats` · Summarize measurements and count values](api/stats.md)
- [`syntax` · Inspect source code with syntax trees](api/syntax.md)
- [`text` · Search and format Unicode text](api/text.md)
- [`toml` · Read and edit TOML configuration](api/toml.md)
- [`unicode` · Keep visible characters together](api/unicode.md)
- [`uuid` · Generate, parse and inspect UUIDs](api/uuid.md)
- [`xml` · Read XML elements and events](api/xml.md)
- [`zip_writer` · Read and write ZIP archives](api/zip_writer.md)

### Files and commands

- [`archive` · Write compressed tar archives](api/archive.md)
- [`cli` · Build and test a command-line interface](api/cli.md)
- [`docopt` · Parse command lines from a usage string](api/docopt.md)
- [`dotenv` · Read and edit project settings](api/dotenv.md)
- [`env` · Read the process environment](api/env.md)
- [`fs` · Work with paths and files](api/fs.md)
- [`glob` · Match and discover paths](api/glob.md)
- [`io` · Stream files, terminal input and local messages](api/io.md)
- [`process` · Run programs and communicate with children](api/process.md)
- [`semver` · Compare versions and match requirements](api/semver.md)
- [`storage` · Save progress and preferences](api/storage.md)
- [`streams` · Compose byte readers and writers](api/streams.md)
- [`tar` · Read and write tar archives in memory](api/tar.md)
- [`temp_space` · Create temporary files and directories](api/temp_space.md)
- [`terminal` · Adapt output to the terminal](api/terminal.md)

### Databases

- [`db` · Build SQL and read results](api/db.md)
- [`mssql` · Access SQL Server](api/mssql.md)
- [`mysql` · Use MySQL prepared statements](api/mysql.md)
- [`postgres` · Query PostgreSQL](api/postgres.md)

### Network and repositories

- [`git` · Inspect and synchronize Git repositories](api/git.md)
- [`http` · HTTP clients and local servers](api/http.md)

- [`http_stream` · Frame HTTP requests and streamed replies](api/http_stream.md)
- [`lfs` · Update a Git LFS checkout](api/lfs.md)
- [`local_http` · Serve a page on loopback](api/local_http.md)
- [`modbus` · Read sensors and simulate devices with Modbus](api/modbus.md)
- [`mqtt` · Exchange sensor messages with MQTT](api/mqtt.md)
- [`multipart` · Upload files with multipart forms](api/multipart.md)
- [`net` · Connect with TCP, UDP and WebSockets](api/net.md)
- [`packet` · Build and read network packets](api/packet.md)
- [`sse` · Read and write server-sent events](api/sse.md)
- [`url` · Parse and resolve URLs](api/url.md)
- [`webapp` · Route requests and decode form data](api/webapp.md)

### Graphics and sound

- [`audio` · Play a WAV file](api/audio.md)
- [`avi` · Read and write AVI packets](api/avi.md)
- [`color` · Build, compare and display palettes](api/color.md)
- [`dsp` · Filter audio and sensor readings](api/dsp.md)
- [`engine` · Draw and handle input in a LanternEngine host](api/engine.md)
- [`geo` · Move a map and find a tile](api/geo.md)
- [`lantern` · Draw frames and build interactive programs](api/lantern.md)
- [`datagrid` · Browse a virtual table](api/datagrid.md)
- [`layout` · Lay out a responsive view](api/layout.md)
- [`music` · Write and transpose a melody](api/music.md)
- [`pcm` · Process audio samples](api/pcm.md)
- [`physics` · Simulate rigid bodies in two dimensions](api/physics.md)
- [`plot` · Plot sampled signals](api/plot.md)
- [`qr` · Create and scan QR codes](api/qr.md)
- [`raster` · Decode, edit and encode images](api/raster.md)
- [`resample` · Sample pixels and numeric signals](api/resample.md)
- [`sdl` · Transform pixels, audio and byte buffers](api/sdl.md)
- [`strokes` · Work with pen and pointer strokes](api/strokes.md)
- [`ui` · Build a point-and-click panel](api/ui.md)
- [`atlas` · Pack a sprite atlas](api/atlas.md)
- [`vision` · Prepare images and locate objects](api/vision.md)
- [`wav` · Read and encode PCM audio](api/wav.md)

### System integration

- [`arduino` · Compile RustV for Arduino boards](api/arduino.md)
- [`clock_metrics` · Read Linux clock synchronization](api/clock_metrics.md)
- [`desktop` · Render and control a desktop form](api/desktop.md)
- [`devices` · Sample switches, timers and sensors](api/devices.md)
- [`devicetree` · Read and build devicetree blobs](api/devicetree.md)
- [`directory_reader` · Visit a directory in batches](api/directory_reader.md)
- [`directory_tree` · Traverse a directory tree](api/directory_tree.md)
- [`disk` · Read and build partitioned disks](api/disk.md)
- [`document` · Extract text from documents](api/document.md)
- [`elf` · Read and build ELF files](api/elf.md)
- [`fat` · Read and build FAT volumes](api/fat.md)
- [`file_metadata` · Inspect a local file entry](api/file_metadata.md)
- [`firmware` · Read and write device firmware](api/firmware.md)
- [`host_metrics` · Read memory and CPU counters](api/host_metrics.md)
- [`initrd` · Pack files for a kernel](api/initrd.md)
- [`multiboot` · Read and build Multiboot2 boot information](api/multiboot.md)
- [`native` · Borrow byte buffers from a host](api/native.md)
- [`pe` · Inspect PE files and build EFI applications](api/pe.md)
- [`pressure_metrics` · Read Linux pressure and group limits](api/pressure_metrics.md)
- [`psf` · Read, draw and write PC Screen Fonts](api/psf.md)
- [`sensors` · Read temperature, humidity and pressure sensors](api/sensors.md)
- [`service` · Manage a Linux user timer](api/service.md)
- [`system` · Use the clipboard and notifications](api/system.md)
- [`uefi` · Link a RustV kernel for UEFI](api/uefi.md)
- [`vault` · Manage named values in a private vault](api/vault.md)
- [`volume_metrics` · Find local volumes](api/volume_metrics.md)
- [`windows_metrics` · Read Windows performance counters](api/windows_metrics.md)
- [`wire` · Frame a serial stream](api/wire.md)
