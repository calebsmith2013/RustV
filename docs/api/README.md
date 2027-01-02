# API guides

Find a module by task. Each guide contains examples and a reference for its public calls. The source column leads to the implementation and its tests. See [the API chapter](../api.md) for target availability and build options.

## Language and tasks

| Reference | Task | Source |
| --- | --- | --- |
| [`algorithms`](algorithms.md) | Search, sort and enumerate choices | [core/algorithms](../../core/algorithms/README.md) |
| [`autodiff`](autodiff.md) | Differentiate a tensor computation | [core/autodiff](../../core/autodiff/README.md) |
| [`calendar`](calendar.md) | Work with Gregorian dates | [core/calendar](../../core/calendar/README.md) |
| [`collections`](collections.md) | Work with maps, stacks and queues | [core/collections](../../core/collections/README.md) |
| [`core`](core.md) | Use built-in values and collections | [bootstrap](../../bootstrap/README.md) |
| [`cron`](cron.md) | Schedule recurring jobs | [core/cron](../../core/cron/README.md) |
| [`error`](error.md) | Explain failures with error chains | [core/error](../../core/error/README.md) |
| [`graph`](graph.md) | Search and order graphs | [core/graph](../../core/graph/README.md) |
| [`grid`](grid.md) | Work with a rectangular grid | [core/grid](../../core/grid/README.md) |
| [`history`](history.md) | Give an edit an undo button | [core/history](../../core/history/README.md) |
| [`iter`](iter.md) | Read values on demand | [core/iter](../../core/iter/README.md) |
| [`log`](log.md) | Write task diagnostics | [core/log](../../core/log/README.md) |
| [`math`](math.md) | Calculate with integers and floats | [core/math](../../core/math/README.md) |
| [`matrix`](matrix.md) | Calculate with vectors and matrices | [core/matrix](../../core/matrix/README.md) |
| [`navigation`](navigation.md) | Route across weighted terrain | [core/navigation](../../core/navigation/README.md) |
| [`neural`](neural.md) | Train a dense network | [core/neural](../../core/neural/README.md) |
| [`numeric`](numeric.md) | Calculate with complex numbers and polynomials | [core/numeric](../../core/numeric/README.md) |
| [`option`](option.md) | Work with optional values | [core/option](../../core/option/README.md) |
| [`parallel`](parallel.md) | Run iterator work on a pool | [core/parallel](../../core/parallel/README.md) |
| [`random`](random.md) | Draw random values | [core/random](../../core/random/README.md) |
| [`ranges`](ranges.md) | Work with spans and coverage | [core/ranges](../../core/ranges/README.md) |
| [`result`](result.md) | Handle success and failure | [core/result](../../core/result/README.md) |
| [`safetensors`](safetensors.md) | Exchange model weights | [core/safetensors](../../core/safetensors/README.md) |
| [`seq`](seq.md) | Transform lists in order | [core/seq](../../core/seq/README.md) |
| [`task`](task.md) | Coordinate concurrent work | [core/task](../../core/task/README.md) |
| [`tensor`](tensor.md) | Compute with tensors | [core/tensor](../../core/tensor/README.md) |
| [`test`](test.md) | Check a RustV program | [core/test](../../core/test/README.md) |
| [`time`](time.md) | Measure intervals and format timestamps | [core/time](../../core/time/README.md) |
| [`tokenizer`](tokenizer.md) | Tokenize bytes and text | [core/tokenizer](../../core/tokenizer/README.md) |
| [`tracing`](tracing.md) | Record events and spans | [core/tracing](../../core/tracing/README.md) |
| [`transformer`](transformer.md) | Train a causal transformer | [core/transformer](../../core/transformer/README.md) |
| [`tween`](tween.md) | Animate a value or sample a curve | [core/tween](../../core/tween/README.md) |

## Text and data

| Reference | Task | Source |
| --- | --- | --- |
| [`bigdecimal`](bigdecimal.md) | Calculate with exact decimal numbers | [core/bigdecimal](../../core/bigdecimal/README.md) |
| [`binary`](binary.md) | Read and write binary records | [core/binary](../../core/binary/README.md) |
| [`buffer`](buffer.md) | Assemble and patch byte buffers | [core/buffer](../../core/buffer/README.md) |
| [`bytes`](bytes.md) | Inspect and slice binary data | [core/bytes](../../core/bytes/README.md) |
| [`case`](case.md) | Convert identifier case | [core/case](../../core/case/README.md) |
| [`cbor`](cbor.md) | Encode and decode CBOR | [core/cbor](../../core/cbor/README.md) |
| [`compression`](compression.md) | Compress and expand byte buffers | [core/compression](../../core/compression/README.md) |
| [`crc`](crc.md) | Check data with cyclic redundancy checks | [core/crc](../../core/crc/README.md) |
| [`crypto`](crypto.md) | Authenticate data and verify signatures | [core/crypto](../../core/crypto/README.md) |
| [`csv`](csv.md) | Read, write and index CSV records | [core/csv](../../core/csv/README.md) |
| [`decimal`](decimal.md) | Calculate exact amounts | [core/decimal](../../core/decimal/README.md) |
| [`diff`](diff.md) | Compare sequences and text and apply patches | [core/diff](../../core/diff/README.md) |
| [`editing`](editing.md) | Edit a line of text | [core/editing](../../core/editing/README.md) |
| [`encoding`](encoding.md) | Convert text, bytes and digests | [core/encoding](../../core/encoding/README.md) |
| [`forms`](forms.md) | Validate and submit a form | [core/forms](../../core/forms/README.md) |
| [`fuzzy`](fuzzy.md) | Measure text similarity and rank fuzzy matches | [core/fuzzy](../../core/fuzzy/README.md) |
| [`gzip`](gzip.md) | Compress and expand gzip data | [stdlib/packages/gzip](../../stdlib/packages/gzip/README.md) |
| [`hash`](hash.md) | Compute BLAKE3 hashes and file checksums | [core/hash](../../core/hash/README.md) |
| [`hdf5`](hdf5.md) | Read numeric HDF5 datasets | [core/hdf5](../../core/hdf5/README.md) |
| [`html`](html.md) | Compose HTML pages and forms | [core/html](../../core/html/README.md) |
| [`humanize`](humanize.md) | Format sizes, durations and counts for people | [core/humanize](../../core/humanize/README.md) |
| [`ids`](ids.md) | Work with sortable and short identifiers | [core/ids](../../core/ids/README.md) |
| [`json`](json.md) | Parse, query and serialize JSON | [core/json](../../core/json/README.md) |
| [`packed`](packed.md) | Share packed records with a kernel | [core/packed](../../core/packed/README.md) |
| [`parquet`](parquet.md) | Read and write typed Parquet files | [core/parquet](../../core/parquet/README.md) |
| [`regex`](regex.md) | Find and replace patterns | [core/regex](../../core/regex/README.md) |
| [`sketch`](sketch.md) | Summarize large streams | [core/sketch](../../core/sketch/README.md) |
| [`source`](source.md) | Inspect and edit RustV source | [core/source](../../core/source/README.md) |
| [`sqlite`](sqlite.md) | Read a SQLite snapshot | [stdlib/packages/sqlite](../../stdlib/packages/sqlite/README.md) |
| [`sqlite_store`](sqlite_store.md) | Commit a batch of SQLite changes | [stdlib/packages/sqlite_store](../../stdlib/packages/sqlite_store/README.md) |
| [`stats`](stats.md) | Summarize measurements and count values | [core/stats](../../core/stats/README.md) |
| [`syntax`](syntax.md) | Inspect source code with syntax trees | [core/syntax](../../core/syntax/README.md) |
| [`text`](text.md) | Search and format Unicode text | [core/text](../../core/text/README.md) |
| [`toml`](toml.md) | Read and edit TOML configuration | [core/toml](../../core/toml/README.md) |
| [`unicode`](unicode.md) | Keep visible characters together | [core/unicode](../../core/unicode/README.md) |
| [`uuid`](uuid.md) | Generate, parse and inspect UUIDs | [core/uuid](../../core/uuid/README.md) |
| [`xml`](xml.md) | Read XML elements and events | [core/xml](../../core/xml/README.md) |
| [`zip_writer`](zip_writer.md) | Read and write ZIP archives | [stdlib/packages/zip_writer](../../stdlib/packages/zip_writer/README.md) |

## Files and commands

| Reference | Task | Source |
| --- | --- | --- |
| [`archive`](archive.md) | Write compressed tar archives | [core/archive](../../core/archive/README.md) |
| [`cli`](cli.md) | Build and test a command-line interface | [core/cli](../../core/cli/README.md) |
| [`docopt`](docopt.md) | Parse command lines from a usage string | [core/docopt](../../core/docopt/README.md) |
| [`dotenv`](dotenv.md) | Read and edit project settings | [core/dotenv](../../core/dotenv/README.md) |
| [`env`](env.md) | Read the process environment | [stdlib/modules/env](../../stdlib/modules/env/README.md) |
| [`fs`](fs.md) | Work with paths and files | [core/fs](../../core/fs/README.md) |
| [`glob`](glob.md) | Match and discover paths | [core/glob](../../core/glob/README.md) |
| [`io`](io.md) | Stream files, terminal input and local messages | [core/io](../../core/io/README.md) |
| [`process`](process.md) | Run programs and communicate with children | [core/process](../../core/process/README.md) |
| [`semver`](semver.md) | Compare versions and match requirements | [core/semver](../../core/semver/README.md) |
| [`storage`](storage.md) | Save progress and preferences | [core/storage](../../core/storage/README.md) |
| [`streams`](streams.md) | Compose byte readers and writers | [core/streams](../../core/streams/README.md) |
| [`tar`](tar.md) | Read and write tar archives in memory | [core/tar](../../core/tar/README.md) |
| [`temp_space`](temp_space.md) | Create temporary files and directories | [stdlib/packages/temp_space](../../stdlib/packages/temp_space/README.md) |
| [`terminal`](terminal.md) | Adapt output to the terminal | [core/terminal](../../core/terminal/README.md) |

## Databases

| Reference | Task | Source |
| --- | --- | --- |
| [`db`](db.md) | Build SQL and read results | [core/database](../../core/database/README.md) |
| [`mssql`](mssql.md) | Access SQL Server | [core/database/mssql](../../core/database/mssql/README.md) |
| [`mysql`](mysql.md) | Use MySQL prepared statements | [core/database/mysql](../../core/database/mysql/README.md) |
| [`postgres`](postgres.md) | Query PostgreSQL | [core/database/postgres](../../core/database/postgres/README.md) |

## Network and repositories

| Reference | Task | Source |
| --- | --- | --- |
| [`git`](git.md) | Inspect and synchronize Git repositories | [core/git](../../core/git/README.md) |
| [`http`](http.md) | HTTP clients and local servers | [core/http](../../core/http/README.md) |
| [`http_stream`](http_stream.md) | Frame HTTP requests and streamed replies | [core/http_stream](../../core/http_stream/README.md) |
| [`lfs`](lfs.md) | Update a Git LFS checkout | [core/lfs](../../core/lfs/README.md) |
| [`local_http`](local_http.md) | Serve a page on loopback | [stdlib/packages/local_http](../../stdlib/packages/local_http/README.md) |
| [`modbus`](modbus.md) | Read sensors and simulate devices with Modbus | [core/modbus](../../core/modbus/README.md) |
| [`mqtt`](mqtt.md) | Exchange sensor messages with MQTT | [core/mqtt](../../core/mqtt/README.md) |
| [`multipart`](multipart.md) | Upload files with multipart forms | [core/multipart](../../core/multipart/README.md) |
| [`net`](net.md) | Connect with TCP, UDP and WebSockets | [core/net](../../core/net/README.md) |
| [`packet`](packet.md) | Build and read network packets | [core/packet](../../core/packet/README.md) |
| [`sse`](sse.md) | Read and write server-sent events | [core/sse](../../core/sse/README.md) |
| [`url`](url.md) | Parse and resolve URLs | [core/url](../../core/url/README.md) |
| [`webapp`](webapp.md) | Route requests and decode form data | [core/webapp](../../core/webapp/README.md) |

## Graphics and sound

| Reference | Task | Source |
| --- | --- | --- |
| [`atlas`](atlas.md) | Pack a sprite atlas | [core/atlas](../../core/atlas/README.md) |
| [`audio`](audio.md) | Play a WAV file | [core/audio](../../core/audio/README.md) |
| [`avi`](avi.md) | Read and write AVI packets | [core/avi](../../core/avi/README.md) |
| [`color`](color.md) | Build, compare and display palettes | [core/color](../../core/color/README.md) |
| [`datagrid`](datagrid.md) | Browse a virtual table | [core/datagrid](../../core/datagrid/README.md) |
| [`dsp`](dsp.md) | Filter audio and sensor readings | [core/dsp](../../core/dsp/README.md) |
| [`engine`](engine.md) | Draw and handle input in a LanternEngine host | [native](../../native/README.md) |
| [`geo`](geo.md) | Move a map and find a tile | [core/geo](../../core/geo/README.md) |
| [`lantern`](lantern.md) | Draw frames and build interactive programs | [core/lantern](../../core/lantern/README.md) |
| [`layout`](layout.md) | Lay out a responsive view | [core/layout](../../core/layout/README.md) |
| [`music`](music.md) | Write and transpose a melody | [core/music](../../core/music/README.md) |
| [`pcm`](pcm.md) | Process audio samples | [core/pcm](../../core/pcm/README.md) |
| [`physics`](physics.md) | Simulate rigid bodies in two dimensions | [core/physics](../../core/physics/README.md) |
| [`plot`](plot.md) | Plot sampled signals | [core/plot](../../core/plot/README.md) |
| [`qr`](qr.md) | Create and scan QR codes | [core/qr](../../core/qr/README.md) |
| [`raster`](raster.md) | Decode, edit and encode images | [core/raster](../../core/raster/README.md) |
| [`resample`](resample.md) | Sample pixels and numeric signals | [core/resample](../../core/resample/README.md) |
| [`sdl`](sdl.md) | Transform pixels, audio and byte buffers | [core/sdl](../../core/sdl/README.md) |
| [`strokes`](strokes.md) | Work with pen and pointer strokes | [core/strokes](../../core/strokes/README.md) |
| [`ui`](ui.md) | Build a point-and-click panel | [core/ui](../../core/ui/README.md) |
| [`vision`](vision.md) | Prepare images and locate objects | [core/vision](../../core/vision/README.md) |
| [`wav`](wav.md) | Read and encode PCM audio | [core/wav](../../core/wav/README.md) |

## System integration

| Reference | Task | Source |
| --- | --- | --- |
| [`arduino`](arduino.md) | Compile RustV for Arduino boards | [core/arduino](../../core/arduino/README.md) |
| [`clock_metrics`](clock_metrics.md) | Read Linux clock synchronization | [stdlib/packages/clock_metrics](../../stdlib/packages/clock_metrics/README.md) |
| [`desktop`](desktop.md) | Render and control a desktop form | [core/desktop](../../core/desktop/README.md) |
| [`devices`](devices.md) | Sample switches, timers and sensors | [core/devices](../../core/devices/README.md) |
| [`devicetree`](devicetree.md) | Read and build devicetree blobs | [core/devicetree](../../core/devicetree/README.md) |
| [`directory_reader`](directory_reader.md) | Visit a directory in batches | [stdlib/packages/directory_reader](../../stdlib/packages/directory_reader/README.md) |
| [`directory_tree`](directory_tree.md) | Traverse a directory tree | [stdlib/packages/directory_tree](../../stdlib/packages/directory_tree/README.md) |
| [`disk`](disk.md) | Read and build partitioned disks | [core/disk](../../core/disk/README.md) |
| [`document`](document.md) | Extract text from documents | [core/document](../../core/document/README.md) |
| [`elf`](elf.md) | Read and build ELF files | [core/elf](../../core/elf/README.md) |
| [`fat`](fat.md) | Read and build FAT volumes | [core/fat](../../core/fat/README.md) |
| [`file_metadata`](file_metadata.md) | Inspect a local file entry | [stdlib/packages/file_metadata](../../stdlib/packages/file_metadata/README.md) |
| [`firmware`](firmware.md) | Read and write device firmware | [core/firmware](../../core/firmware/README.md) |
| [`host_metrics`](host_metrics.md) | Read memory and CPU counters | [stdlib/packages/host_metrics](../../stdlib/packages/host_metrics/README.md) |
| [`initrd`](initrd.md) | Pack files for a kernel | [core/initrd](../../core/initrd/README.md) |
| [`multiboot`](multiboot.md) | Read and build Multiboot2 boot information | [core/multiboot](../../core/multiboot/README.md) |
| [`native`](native.md) | Borrow buffers and numeric arrays from a host | [core/native](../../core/native/README.md) |
| [`pe`](pe.md) | Inspect PE files and build EFI applications | [core/pe](../../core/pe/README.md) |
| [`pressure_metrics`](pressure_metrics.md) | Read Linux pressure and group limits | [stdlib/packages/pressure_metrics](../../stdlib/packages/pressure_metrics/README.md) |
| [`psf`](psf.md) | Read, draw and write PC Screen Fonts | [core/psf](../../core/psf/README.md) |
| [`sensors`](sensors.md) | Read environmental sensors and two-channel ADC recordings | [core/sensors](../../core/sensors/README.md) |
| [`service`](service.md) | Manage a Linux user timer | [core/service](../../core/service/README.md) |
| [`system`](system.md) | Use the clipboard and notifications | [core/system](../../core/system/README.md) |
| [`uefi`](uefi.md) | Link a RustV kernel for UEFI | [core/uefi](../../core/uefi/README.md) |
| [`vault`](vault.md) | Manage named values in a private vault | [core/vault](../../core/vault/README.md) |
| [`volume_metrics`](volume_metrics.md) | Find local volumes | [stdlib/packages/volume_metrics](../../stdlib/packages/volume_metrics/README.md) |
| [`windows_metrics`](windows_metrics.md) | Read Windows performance counters | [stdlib/packages/windows_metrics](../../stdlib/packages/windows_metrics/README.md) |
| [`wire`](wire.md) | Frame a serial stream | [core/wire](../../core/wire/README.md) |
