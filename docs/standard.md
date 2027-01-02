# First-party standard API

Open the [API index](index.html#api) to search names, arguments and return types. The [module guides](api.md) group calls by task and include complete examples, from [reading a CSV file](api/csv.md) to [creating an archive](api/archive.md).

See [Building a command-line tool](cli.md) for typed arguments, streaming byte I/O, atomic file replacement, byte regexes and BLAKE3 in the portable SDK.

Import a module once at the top of a native program, for example `use std csv;`. Qualified calls such as `csv.row(cells)` follow normal RustV call semantics. A program can combine multiple standard modules, Lantern and explicit Rust imports. Each input namespace has a single meaning per source file.

An operation can move from a Rust crate into RustV without changing how an application calls it. Before 1.0 the API may also change between versions. Check the [changelog](https://github.com/ktheindifferent/RustV/blob/main/CHANGELOG.md) when upgrading. The CSV row encoder and glob result collector already live in [core/csv/csv.rv](../core/csv/csv.rv) and [core/glob/glob.rv](../core/glob/glob.rv). The initial native backend represents RustV values with Rust types. Rebuild the SDK and consumer executables together when the underlying toolchain changes.

| Module | Public operations and behavior |
| --- | --- |
| [`cli`](api/cli.md) | Declare arguments, parse native paths, inspect diagnostics and generate [completion scripts](cli.md#declare-the-interface). |
| [`webapp`](api/webapp.md) | Route by method and path, bind URL-encoded forms, choose media types and content encodings and parse byte ranges. |
| [`html`](api/html.md) | Combine escaped text, structured elements, local links, [audio and video controls](api/html.md#play-a-recording), forms and SVG charts into a page. |
| [`multipart`](api/multipart.md) | Encode file uploads, read complete or chunked forms and bind text controls. |
| [`http_stream`](api/http_stream.md) | Decode HTTP requests and [responses](api/http_stream.md#read-a-response) in pieces, frame fixed and chunked replies, and [resume a download](api/http_stream.md#resume-a-download) with validators and byte ranges. |
| [`sse`](api/sse.md) | Encode server-sent events and decode streams with resumable IDs. |
| [`arduino`](api/arduino.md) | Create AVR firmware with [timers and nonblocking serial I/O](boards.md#schedule-a-reading-without-blocking), check pin capabilities and choose UART settings. |
| [`firmware`](api/firmware.md) | Sparse byte images, differential flash pages, Intel HEX and UF2 files. |
| [`disk`](api/disk.md) | Check both GPT copies, read MBR entries and put a filesystem on an EFI system disk. A kernel can [scan partitions](api/native.md#read-gpt-sectors-on-demand) one sector at a time. |
| [`fat`](api/fat.md) | Create FAT12, FAT16 and FAT32 volumes, read long names and check cluster ownership. A kernel can [stream file ranges](api/native.md#stream-a-fat-file-from-disk). |
| [`initrd`](api/initrd.md) | Pack named boot files, inspect cpio entries and read individual byte ranges. |
| [`tar`](api/tar.md) | Read ustar, pax and GNU tar archives in memory, look up files through links and write reproducible ustar archives for boot images and initial RAM disks. |
| [`elf`](api/elf.md) | Inspect objects and archives, [name addresses](api/elf.md#name-addresses-in-a-crash-report), produce ELF64 and check static load plans. |
| [`devicetree`](api/devicetree.md) | Parse and build flattened devicetree blobs, follow aliases and decode memory, `reg` and `compatible` properties for ARM and RISC-V boards. |
| [`psf`](api/psf.md) | Read PSF1 and PSF2 console fonts, look up glyphs through their Unicode tables, draw text in bitmap rows and write fonts for a kernel console. |
| [`multiboot`](api/multiboot.md) | Find and write Multiboot2 image headers, and parse or build GRUB boot information with modules, memory maps, framebuffers and ACPI tables. |
| [`pe`](api/pe.md) | Map PE addresses and build relocatable x64 EFI applications. |
| [`packed`](api/packed.md) | Define packed integers, bit fields, arrays and nested records once and generate hosted and heap-free RustV readers and writers. |
| [`uefi`](api/uefi.md) | Link x86-64 objects and prepare a framebuffer, memory map and workspace for a RustV kernel. Select a [serial callback](api/uefi.md#select-a-serial-entry) or [read an ATA disk](api/uefi.md#select-a-disk-entry) after firmware exit. [Combine both devices](api/uefi.md#link-a-combined-console-and-disk-entry) in a single kernel. |
| [`devices`](api/devices.md) | Debounce switches, decode quadrature, keep timers in phase and turn raw readings into calibrated values. |
| [`sensors`](api/sensors.md) | Read dual-channel ADC streams, track gaps, decode calibration registers and convert SHT3x, SHT4x, DS18B20, BMP280 and BME280 readings. |
| [`wire`](api/wire.md) | Encode COBS and SLIP frames, check CRC-16 and recover after damaged packets. |
| [`modbus`](api/modbus.md) | Poll coils and registers, simulate a station and exchange binary frames over serial or TCP. |
| [`mqtt`](api/mqtt.md) | Encode MQTT 3.1.1 packets and drive a transport-independent client with QoS 0, 1 and 2. |
| [`packet`](api/packet.md) | Build and parse [Ethernet, ARP, IPv4, IPv6, ICMP, UDP and TCP headers](api/packet.md) with their checksums, split and join IPv4 fragments and read or write pcap captures. |
| [`source`](api/source.md) | Token positions, balanced delimiters, literal conversion and ordered edits. |
| [`forms`](api/forms.md) | Define reusable fields, validate editable drafts and bind submitted values in declaration order. |
| [`editing`](api/editing.md) | [Move a caret and edit a selection](api/editing.md) with Unicode scalar positions and a size limit. |
| [`graph`](api/graph.md) | Construct directed or undirected graphs. Find shortest paths, [schedule dependencies](api/graph.md#schedule-dependencies) and [explain cycles](api/graph.md#explain-circular-dependencies). |
| [`ranges`](api/ranges.md) | Combine half-open spans, [find available slots](api/ranges.md#find-time-for-a-task), count overlaps and index sparse selections. |
| [`grid`](api/grid.md) | Build a [rectangular board](api/grid.md), [route around walls](api/grid.md#find-a-path-around-walls), visit adjacent cells, fill a connected region or [stamp a design](api/grid.md#print-a-border-with-one-stamp). |
| [`algorithms`](api/algorithms.md) | Search sequences, sort by integer keys, select a rank and generate combinations, permutations, products and subsets on demand. Build [suffix and LCP arrays](api/algorithms.md#index-the-suffixes-of-a-sequence), [rank and pick values](api/algorithms.md#rank-and-pick-values) and [detect cycles](api/algorithms.md#detect-a-cycle). |
| [`collections`](api/collections.md) | Work with stacks, deques, priority queues, ring buffers, bitsets, ordered maps, multimaps and [hash maps and sets](api/collections.md#keep-keys-in-insertion-order). |
| [`iter`](api/iter.md) | Pull values on demand. Transform a stream, stop early or collect a finite result. |
| [`physics`](api/physics.md) | Simulate discs and rotating boxes, connect springs, cast rays and react to collisions or sensor crossings. |
| [`plot`](api/plot.md) | Plot sampled signals in a viewport, find threshold crossings and retain peaks when zooming out. |
| [`strokes`](api/strokes.md) | Read and edit timed pointer paths, interpolate pressure and clip lines into separate strokes. |
| [`atlas`](api/atlas.md) | Cut grids and alpha regions, pack sprite sheets and position trimmed frames. |
| [`navigation`](api/navigation.md) | Plan paths with A*, guide crowds toward exits, budget moves and calculate visibility and clearance. |
| [`history`](api/history.md) | [Undo and redo edits](api/history.md) to text, collections or a complete game state. Set a limit on saved versions. |
| [`docopt`](api/docopt.md) | [Parse usage strings](data.md#parse-a-usage-string), repeatable flags and positional arguments. |
| [`semver`](api/semver.md) | Parse, compare and bump [semantic versions](api/semver.md) and match them against Cargo or npm style requirements. |
| [`db`](api/db.md) | [Build parameterized SQL](databases.md), bind nullable text and read checked result cells. |
| [`postgres`](api/postgres.md) | Connect to PostgreSQL on loopback, reuse sessions and run transactions. |
| [`mysql`](api/mysql.md) | Use MySQL and MariaDB prepared statements on loopback and decode binary results. |
| [`mssql`](api/mssql.md) | Read and write SQL Server entities through Data API builder or encode requests and decode results for an existing TDS session. |
| [`dotenv`](api/dotenv.md) | Read literal project settings, edit assignments and export an empty template. |
| [`stats`](api/stats.md) | Compute [quantiles and sample statistics](api/stats.md#describe-a-distribution), [track rolling percentiles](api/stats.md#track-moving-percentiles), [fit a trend](api/stats.md#fit-a-trend-line), measure [skewness, kurtosis and entropy](api/stats.md#describe-the-shape-of-a-sample), compare rankings with [Kendall's tau](api/stats.md#compare-rankings-with-ties), read [normal probabilities](api/stats.md#use-the-normal-distribution) or collect [column summaries and frequencies](data.md#summarize-observations). |
| [`storage`](api/storage.md) | Save text, settings and high scores. Standalone games can keep progress. Recordings, replays and playground sessions have isolated saves. |
| [`terminal`](api/terminal.md) | Detect [terminal dimensions and color capabilities](cli.md#display-bytes-in-a-terminal) and create ANSI foreground sequences. |
| [`compression`](api/compression.md) | Compress byte buffers as gzip, raw Snappy or Zstandard. Set an output limit when decoding. |
| [`crypto`](api/crypto.md) | Generate random bytes, authenticate messages, derive keys and use AES-256-GCM or Ed25519 in native programs. |
| [`hash`](api/hash.md) | Incrementally hash buffers, files and streams with [BLAKE3](cli.md#hash-a-stream), or [check chunks with CRC-32 and Adler-32](api/hash.md#check-a-compressed-stream). |
| [`hdf5`](api/hdf5.md) | Read classic HDF5 numeric datasets and scalar text attributes in memory. |
| [`crc`](api/crc.md) | [Check messages](api/crc.md) with 111 catalogued CRCs from 3 to 64 bits or [a datasheet's parameters](api/crc.md#define-a-custom-crc), [combine CRCs of separate parts](api/crc.md#process-data-in-pieces) and [identify an unknown checksum](api/crc.md#identify-an-unknown-checksum). |
| [`toml`](api/toml.md) | Read typed configuration and [query or edit TOML documents](toml.md) while keeping key order and comments. |
| [`syntax`](api/syntax.md) | [Parse source code](#source-syntax-trees), find nodes by grammar kind and read fields such as a function's name. |
| [`numeric`](api/numeric.md) | Calculate with complex numbers and polynomials and integrate sampled functions at double precision. |
| [`bigdecimal`](api/bigdecimal.md) | [Add and multiply decimal amounts exactly](api/bigdecimal.md), [round and divide](api/bigdecimal.md#round-and-divide) with an explicit rounding mode, [split a total](api/bigdecimal.md#split-an-amount) without losing a cent and [convert to whole units](api/bigdecimal.md#store-whole-units) with overflow checks. |
| [`autodiff`](api/autodiff.md) | Differentiate tensor graphs, continue [GRU and LSTM streams](api/autodiff.md#carry-state-across-a-stream), train with clipped Adam updates and resume an [image classifier](learning.md). |
| [`safetensors`](api/safetensors.md) | Exchange weights in four floating-point formats, decode a batch of rows or [save a vector index](api/safetensors.md#save-a-vector-index). |
| [`neural`](api/neural.md) | Train and save dense networks with backpropagation and Adam. Fit scalers, evaluate predictions and resume checkpoints. |
| [`tensor`](api/tensor.md) | Reshape dense data, [rank embeddings](api/tensor.md#search-local-embeddings), pack weights and compute batched products, image filters and scaled dot-product attention. |
| [`vision`](api/vision.md) | Prepare image tensors, remap masks, find connected regions and compare predicted boxes. |
| [`tokenizer`](api/tokenizer.md) | Train and save a byte pair vocabulary, map tokens to byte ranges and decode UTF-8 incrementally. |
| [`transformer`](api/transformer.md) | Train small causal decoders, compress their weights and continue generation with a reusable cache. |
| [`matrix`](api/matrix.md) | Combine real matrices, solve linear systems and fit overdetermined data using `f64`. |
| [`math`](api/math.md) | All integer types share [checked division](api/math.md#divide-negative-values), [overflow policies](api/math.md#choose-an-overflow-policy) and [bit operations](api/math.md#shift-and-rotate-a-word). [Calculate a percentage](api/math.md#calculate-a-percentage-with-large-totals) with `math.mul_div` when the intermediate product could overflow. `floor_int(f64)` accepts finite nonnegative values below 2⁶⁴. `integer(x)` requires an exact integer in that range. Use `integer(round64(x))` to round explicitly. `sin`, `cos`, `atan2(y, x)` and `pi()` use `f32` and radians. `real(n)` converts an unsigned integer to `f64`. `log2_64(x)` and `ln64(x)` compute the base-two and natural logarithms of an `f64`. Both return negative infinity for zero and NaN for negative inputs. |
| [`color`](api/color.md) | [Parse, compare, mix and display colors](color.md) in the terminal or on a Lantern frame. |
| [`ui`](api/ui.md) | Build [scrollable forms](api/ui.md#scroll-a-form), [menus and dialogs](api/ui.md#open-a-menu-or-dialog) with keyboard navigation, pointer capture, text selection and actions. |
| [`datagrid`](api/datagrid.md) | Navigate a virtual table with sortable headings, rectangular selections and a draggable scrollbar. |
| [`layout`](api/layout.md) | Divide space into fixed and flexible tracks, wrap items and scroll through visible rows. |
| [`geo`](api/geo.md) | [Project geographic coordinates](api/geo.md), pan or zoom a viewport, and locate Web Mercator XYZ tiles. |
| [`uuid`](api/uuid.md) | [Generate, name, format and inspect UUIDs](identifiers.md). |
| [`ids`](api/ids.md) | Work with [ULIDs, ObjectIds, NanoIDs and CUIDs](identifiers.md#sortable-ulids). |
| [`qr`](api/qr.md) | [Encode and scan symbols](qr.md) as binary or UTF-8 data. Render a code as an image, SVG or terminal text. |
| [`sdl`](api/sdl.md) | [Save game data](sdl.md#give-a-game-a-save-file), [convert pixel formats](sdl.md#convert-raw-pixels), [paint surfaces](sdl.md#paint-a-surface), rotate sprites, draw textured triangles, map controllers and mix audio samples. |
| [`seq`](api/seq.md) | [Transform, search, group and reduce lists](#working-with-sequences) with named functions or inline callbacks. |
| [`option`](api/option.md) | [Compute a fallback on demand](api/option.md#choose-a-name-only-when-needed), test a condition or combine two lookups. |
| [`result`](api/result.md) | [Add context to errors](api/result.md#label-a-bad-input), transform a success or try another source after a failure. |
| [`tween`](api/tween.md) | [Interpolate, loop and ease values](api/tween.md) with a supplied time or fraction. Choose from [sine, exponential, circular, back, bounce and elastic curves](api/tween.md#choose-an-easing-curve). The [RustV implementation](../core/tween/tween.rv) also runs in the playground and embedded callbacks. |
| [`raster`](api/raster.md) | [Decode, transform and export images](qr.md#decode-transform-and-export) shared by CLIs and Lantern. Tint, blur, pixelate and blend layers while preserving transparency. |
| [`json`](api/json.md) | `parse(text)` yields a fallible JSON value. `get`, `at`, `text` and `int` return options. `encode` writes JSON. Use [`json sparse struct`](language.md#optional-json-fields) to omit absent optional fields. Declare a `json struct` and call `decode` with a known result type or `encode_record` for typed JSON. Field names match the RustV declaration. Typed maps decode both JSON objects and arrays of key/value pairs. Pair arrays reject duplicate keys. |
| [`decimal`](api/decimal.md) | Add, multiply, divide and split amounts with up to 38 digits, an explicit scale and a choice of rounding rules. |
| [`csv`](api/csv.md) | [Typed records](api/csv.md#decode-named-columns) use `csv struct` for named columns, optional fields and streaming. `row(list<text>)` quotes a single record, without a trailing newline. `parse(text)` reads records including the first. `open(path)` and `next(reader)` stream rows as `result<option<list<text>>>`. Unequal record widths produce errors by default. Use `open_flexible(path)` for variable-width rows. [Byte-oriented CSV](data.md) adds dialects, batched streams, staged output and indexed lookup. |
| [`glob`](api/glob.md) | `open(pattern)` and `next(paths)` iterate native paths. `paths(pattern)` collects all matches. Invalid patterns and traversal failures propagate as errors. `matches_segments(pattern, path)` filters slash-separated names in memory. |
| [`xml`](api/xml.md) | `open(path)` and `next(stream)` stream UTF-8 events with `kind` and `value`. Kinds include start, end, empty, text, cdata and reference. Names retain prefixes. Declarations, comments, attributes and namespace resolution are outside this event API. `elements(text)` collects start and empty element names. |
| [`url`](api/url.md) | `parse(text)` and `resolve(base, relative)` return results. `host(url)` returns optional text. `text(url)` serializes the parsed address. |
| [`http`](api/http.md) | `get_text(url)` performs an async GET using a shared client, checks HTTP error status and returns `result<text>`. HTTPS uses platform TLS. |
| [`http`](api/http.md#reuse-a-client) | Reuse `client(maximum_active, timeout_ms)` across native requests. Add headers and query pairs or a text, binary, JSON or form body. Use `send` for a bounded text response, or `open` to read headers and stream bytes. |
| [`http`](api/http.md) | `listen(address, max_bytes)` binds an HTTP/1 listener. `serve(listener, max_connections, handler)` accepts a named function, a stored function or an inline handler. [Serve compressed assets](api/http.md#serve-precompressed-content) with separate validators for each encoding. [Build a local service](api/http.md#serve-a-local-route). |
| [`http`](api/http.md#stream-a-response) | `serve_streams` writes live responses over a TCP listener with concurrency limits, deadlines, cancellation and per-connection outcomes. |
| [`parallel`](api/parallel.md) | Map, filter or reduce iterators with a reusable worker pool. Use `iter.try_collect` to collect ordered values and propagate errors. |
| [`task`](api/task.md) | `channel(capacity)` queues text. `channel_of(capacity)` queues any one message type. Use `select` to wait on several queues and `cancellation` to wake waiting tasks. `parallel_map(list, function)` schedules bounded concurrent calls and preserves input order. |
| [`test`](api/test.md) | Check exact and approximate results. Read fixtures, check tables of inputs and [reproduce and reduce failing properties](api/test.md#generate-repeatable-inputs) in native tests. |
| [`cron`](api/cron.md) | [Parse five-field cron expressions](api/cron.md) with names, ranges, steps and macros, test a time and list the next matching times in UTC. |
| [`calendar`](api/calendar.md) | Parse and format Gregorian dates, inspect leap years and ISO week dates, and add or compare calendar days without time-zone conversions. |
| [`time`](api/time.md), [`random`](api/random.md) | `time.sleep(ms)` suspends a task. `time.monotonic_ms()` measures process-local elapsed time. `time.unix_ms()` returns a fallible wall-clock timestamp. [Seeded draws](api/random.md#replay-any-turn), [shuffles and samples](api/random.md#deal-cards-without-replacement) and [terrain noise](api/random.md#grow-seamless-terrain) run on every target. `random.int()` produces a random unsigned 64-bit value. `random.int_between(minimum, maximum)` returns a uniformly distributed value in the half-open range and errors when it is empty. `random.bytes(count)` returns OS-generated bytes as `result<bytes>`, propagates allocation or entropy failures, and accepts at most 16 MiB per call. `random.hc128(some(seed))` creates a shared, repeatable stream for sampling. `random.below(stream, upper)` draws from zero up to an exclusive positive bound. |
| [`tracing`](api/tracing.md) | [Filter events and time nested spans](api/tracing.md#follow-a-request) with a caller-supplied clock. The output is one JSON object per record. |
| [`log`](api/log.md), [`error`](api/error.md) | `debug`, `info`, `warn` and `error` write leveled messages to stderr with task identity. Use `result<T,error.Error>` for [structured failures](api/error.md#follow-an-error-through-a-program). Preserve the cause, attach a machine-readable code and add the RustV file, line and column with `error.trace`. |
| [`unicode`](api/unicode.md) | Normalize, compare and lay out grapheme clusters. [Convert UTF-16 positions](api/unicode.md#convert-utf-16-positions) and split shared views by word or display column. |
| [`fuzzy`](api/fuzzy.md) | Measure [edit distances and similarity](api/fuzzy.md), suggest close spellings, compare Soundex codes and rank fuzzy subsequence matches with highlighted positions. |
| [`humanize`](api/humanize.md) | Format [byte sizes, durations and counts](api/humanize.md) for people, read sizes and durations back, and write ordinals, Roman numerals, English number words and joined lists. |
| [`diff`](api/diff.md) | Find [a shortest edit script](api/diff.md) between lists or lines, group it into hunks, write and apply unified diffs, mark changed words and [merge two edits of a common base](api/diff.md#merge-two-edited-copies). |
| [`sketch`](api/sketch.md) | Use fixed memory to test [membership with a Bloom filter](api/sketch.md), estimate frequencies with a Count-Min sketch and count distinct values with HyperLogLog. Sketches built anywhere merge. |
| [`case`](api/case.md) | [Convert identifiers](api/case.md) between snake, kebab, camel, Pascal, constant, title, train, sentence and dot case with the word boundaries of Rust's heck crate, and make URL slugs. |
| [`cbor`](api/cbor.md) | Read and write [CBOR values and sequences](api/cbor.md), inspect tagged data and [encode maps deterministically](api/cbor.md#sign-deterministic-bytes). |
| [`text`](api/text.md) | [Share UTF-8 slices](api/text.md#share-a-slice-of-text) and [reuse a builder](api/text.md#reuse-a-text-builder). `trim` removes surrounding whitespace, `lower` applies Unicode lowercasing and `alphanumeric` keeps Unicode letters and numbers. `char_count(value)` counts Unicode scalar values. For example, `"雪"` has one scalar and three UTF-8 bytes. `repeat(value, count)` concatenates the complete value `count` times. Empty input or zero repetitions yield empty text. A result exceeding platform string capacity panics. |
| [`regex`](api/regex.md) | `compile(pattern)` returns `result<regex.Pattern>`. Reuse the compiled pattern with `is_match(pattern, text)`, `find(pattern, text)` or `captures(pattern, text)`. Matching searches anywhere unless the pattern has anchors. `find` returns the first matching substring as optional text. `captures` returns an optional list of optional strings for the first match. Index zero holds the whole match. An unmatched group yields `none()` and a group that matched zero characters yields `some("")`. |
| [`encoding`](api/encoding.md) | `bytes(text)` encodes UTF-8. `text(bytes)` decodes it fallibly. `base64`, `decode64`, `sha1`, `sha256` and their parts variants operate on bytes; the parts variants hash sequentially without joining the input buffers. `hex(bytes)` emits lowercase hexadecimal, and `unhex(text)` decodes it. `hex_int(value)` writes an unsigned integer in lowercase hexadecimal without padding or a prefix. `open_aes256_gcm(key, nonce, sealed, associated_data)` authenticates and decrypts a message with a 32-byte key, a 12-byte nonce and a 16-byte tag appended to the ciphertext. |
| [`buffer`](api/buffer.md) | Build bounded binary records and patch fields at fixed offsets. |
| [`binary`](api/binary.md) | Read and write [typed binary records](api/binary.md#describe-a-fixed-record), variable-length integers and [streamed frames](api/binary.md#feed-chunks-to-a-decoder). Errors include a byte offset. |
| [`bytes`](api/bytes.md) | Byte buffers support indexed reads and writes, slicing, UTF-8 validation and searches by literal or byte set. Updates preserve earlier copies. |
| [`music`](api/music.md) | [Transpose a tune](api/music.md), look up a pitch or follow a melody one beat at a time. Pass the same score to [Lantern](lantern-music.md). |
| [`pcm`](api/pcm.md) | [Process floating-point audio](api/pcm.md) with downmixing, normalization, DC offset removal, fades and [peak measurements](api/pcm.md#measure-short-peaks). Generate tones, [find frequencies](api/pcm.md#find-a-note) or make a spectrogram with an FFT. |
| [`dsp`](api/dsp.md) | Design [digital filters](api/dsp.md), process interleaved audio or sensor samples and inspect the frequency response. |
| [`resample`](api/resample.md) | [Sample numeric signals](api/resample.md) or reuse nearest, linear, cubic and Lanczos filter weights across image channels. |
| [`wav`](api/wav.md) | `info(path)` returns channels, rate, frames and bits. `read_pcm16(path)` returns interleaved normalized floats. `encode_pcm16(rate, channels, samples)` returns WAV bytes, with samples scaled to signed 16-bit PCM. Read and encode are fallible. |
| [`audio`](api/audio.md) | `play_wav(path)` opens the default audio output and waits for playback. File, decode and device errors return to the caller. |
| [`avi`](api/avi.md) | Read and write AVI video packets and optional PCM audio in memory. |

Stream and channel handles share state across copies. Concurrent reads consume from the same stream. A receiver yields `none()` after all senders have been dropped and queued messages are drained. The channel record itself holds a sender.

Use [`task.pool`](api/task.md#reuse-a-worker-pool) to reuse a fixed number of workers. `task.scope` returns the values of its child jobs in submission order. If the body or a child fails, it cancels siblings and waits for the scope to drain.

`task.group()` creates a `task.Group<T>` that collects results as jobs finish. Use `task.submit(group, value, function)` to start a call that returns `T`. Use `task.next(group)` to wait for a result. It returns `ok(some(value))` on completion, `ok(none())` when the group is empty, and an error if a job panics. The last handle cancels unfinished jobs when dropped. The caller controls concurrency by limiting outstanding submissions. For up to eight concurrent requests with results in input order, use [`task.map_limit`](api/task.md#bound-parallel-work).

`task.next_timeout(group, milliseconds)` limits the wait for a completion. After propagating errors with `?`, the outer option is `none()` on timeout. A completed wait yields `some(some(value))` for a job or `some(none())` for an empty group. Pending jobs remain available for a later receive.

`json.encode_pretty(value)` returns a fallible UTF-8 JSON string with sorted object keys, two-space indentation and no trailing newline.

`task.cache(capacity)` creates a shared, bounded `task.Cache<T>` keyed by text. `task.cache_put` inserts or replaces a value. `task.cache_get` returns an optional value and marks a hit as recently used. `task.cache_peek` reads without changing eviction order, and `task.cache_keys` snapshots keys from least to most recently used. Zero capacity retains no entries.

`text.find(value, needle)` and `text.rfind(value, needle)` return the first or last UTF-8 byte offset as an `option<int>`. An empty needle matches at zero and at the byte length, respectively. `text.first_segment(value, separator)` returns the prefix before the first separator, or the entire input if the separator is absent. An empty separator yields an empty prefix.

`text.get_range(value, start, end, inclusive)` returns `option<text>` using the same byte bounds as a native text slice. Pass `none()` for an open exclusive end. Out-of-range bounds, inclusive-end overflow, and endpoints inside a UTF-8 scalar yield `none()`.

| Text traversal | Items yielded in order |
| --- | --- |
| `text.iter_lines(value) -> text.Lines` | Lines separated by LF or CRLF. A lone CR stays in the line. Empty input yields zero lines and a final newline adds no extra line. |
| `text.iter_words(value) -> text.Words` | Nonempty runs between Unicode whitespace characters. |
| `text.iter_split(value, separator) -> text.Split` | Fields between exact, non-overlapping separator matches, including leading, trailing, and adjacent empty fields. An empty separator yields a leading empty field, each Unicode scalar, and a trailing empty field. |

Each view keeps a snapshot of its input. A loop creates each item when it reaches it, and a second loop starts from the beginning. Use `for index, word in text.iter_words(value)` for zero-based item numbers. Use `text.lines(value)`, `text_words(value)`, or `text_split(value, separator)` when you need a list for indexing.

The built-ins `text_append(out, suffix)` and `text_clear(out)` update a mutable text binding or field and return `unit`. Clearing retains the buffer capacity for subsequent appends.

## Angles and pixel bounds

A point on a circle starts with a radius and an angle. Use `f64` for precise coordinates, then round just once when placing a pixel. The example recovers the heading (30 degrees) and radius (10), then prints the integers on either side of the horizontal coordinate (8 and 9).

```rustv playground id=bearing
use std math;

fn main() {
    let turn = math.radians64(30.0f64);
    let x = 10.0f64 * math.cos64(turn);
    let y = 10.0f64 * math.sin64(turn);
    let bearing = math.atan2_64(y, x);
    if math.finite64(bearing) && bearing <= math.pi64() {
        print(i64_text(math.trunc_i64(math.round64(math.degrees64(bearing)))));
        print(i64_text(math.trunc_i64(math.round64(math.hypot64(x, y)))));
        print(i64_text(math.trunc_i64(math.floor64(x))));
        print(i64_text(math.trunc_i64(math.ceil64(x))));
    }
}
```

```text
30
10
8
9
```

`math.atan2_64(y, x)` uses the vertical coordinate first and returns radians. `math.floor64` and `math.ceil64` round down and up, including for negative numbers. `math.trunc_i64` drops the fraction toward zero. Out-of-range inputs saturate at the signed limit and NaN becomes zero. Use `math.finite64` to reject infinities and NaN before conversion. [RustV-SDL](sdl.md#rotate-an-image) uses double precision to compute the enclosing rectangle of a rotated image.

## Built-in collections

These operations are available in every native source file.

| Operation | Result |
| --- | --- |
| [`array_len(items)`, `array_get(items, index)`, `array_to_list(items)`](api/core.md#keep-a-fixed-number-of-samples) | Inspect a fixed-size array, read an optional item or copy its values into a growable list. |
| `list_first(items)`, `list_last(items)` | Optional first or final element. The list keeps its contents. |
| `list_pop(items)` | Removes and returns the final element of a mutable list. Both `list_last` and `list_pop` yield `none()` on empty input. |
| `list_insert(items, index, value)` | Inserts before `index`, shifting later elements right. An index equal to the length appends. Returns `unit`. |
| `list_remove(items, index)` | Removes and returns the indexed element, shifting later elements left in order. |
| `list_swap_remove(items, index)` | Removes and returns the indexed element and fills its slot with the former last element. Takes constant time when the list has unique storage. |
| `list_split_off(items, index)` | Keeps the prefix in `items` and returns the tail starting at `index`. Splitting at zero or at the length copies no elements. |
| `list_contains(items, value)` | Scans for an equal element and stops at the first match. |
| `list_reverse(items)` | Reverses a mutable list in place and returns `unit`. Empty and single-element lists keep their order. |
| `list_swap(items, first, second)` | Exchanges two elements of a mutable list and returns `unit`. Both indices must be in bounds, even when equal. |
| `list_sort(items)` | Stably sorts a mutable list in ascending order and returns `unit`. Elements must have a total order. |
| `list_sort_unstable(items)` | Sorts a mutable list in ascending order and returns `unit`. Equal elements may change relative order. Requires the same element order as `list_sort`. |
| `list_dedup(items)` | Keeps the first element of each consecutive run of equal values. For example, `[2,2,1,2]` becomes `[2,1,2]`. Returns `unit`. |
| `list_is_sorted(items)` | Checks that elements are in nondecreasing order. Empty and one-element lists return true. Requires the same element order as `list_sort`. |
| `sorted_by(items, key)`, `sorted_by(items, key, limit)` | Returns a new list ordered by ascending key, keeping input order for ties. The optional unsigned limit caps the output length. Both forms call the named key function once per element in input order, including when the limit is zero. A limit smaller than the input length uses auxiliary space proportional to the limit. |
| `list_extend(items, more)` | Appends all elements of `more` to a mutable list of the same element type, preserving order. Returns `unit`. |
| `list_truncate(items, limit)` | Shortens a mutable list to at most `limit` elements. Zero clears the list. Returns `unit`. |
| `list_get_range(items, start, end, inclusive)` | Returns `option<list<T>>`. Pass `some(index)` for an explicit end or `none()` for the list length with an exclusive end. An inclusive end selects through that index. After conversion to exclusive bounds, a valid range satisfies `start <= end <= length`. Invalid bounds and inclusive-end overflow yield `none()`. A whole-list result shares storage. |
| `map_set(table, key, value)` | Inserts or updates a mutable map. Returns `some(previous)` for an existing key or `none()` for a new key. |
| `map_iter_keys(table)`, `map_iter_values(table)` | Reusable snapshot views in ascending key order. A loop copies only the visited keys or values. In `for i, value in map_iter_values(table)`, `i` counts from zero. |
| `map_clear(table)` | Removes every entry from a mutable map. Existing copies and iteration views retain their entries. |
| `map_len(table)` | Number of distinct keys, available in constant time. |
| `map_contains(table, key)` | Checks key presence in the ordered map without copying the stored value. A key mapped to `none()` is present. |
| `map_get_before(table, bound)` | Returns the value at the greatest key strictly less than `bound`, or `none()` when the map has no such key. |
| `map_values(table)` | Collects the values in ascending key order, retaining duplicate values. |
| `set<T>()`, `set_from(items)` | Construct an empty ordered set or collect the distinct elements of a list. |
| `set_len(values)`, `set_contains(values, item)` | Count distinct elements or check membership. |
| `set_insert(values, item)`, `set_remove(values, item)` | Add or remove an element of a mutable set. Return true when membership changes. |
| `set_clear(values)` | Empty a mutable set. Previous copies and active loops retain the original elements. |
| `set_values(values)` | Return a list of the elements in ascending order. A loop over the set uses the same order. |
| `set_is_subset(a, b)`, `set_is_disjoint(a, b)` | Test whether every element of `a` occurs in `b`, or whether they have no common element. |
| `set_union(a, b)`, `set_intersection(a, b)` | Create a set of elements in either input, or only those in both. |
| `set_difference(a, b)`, `set_symmetric_difference(a, b)` | Create a set of elements in `a` alone, or in exactly one of the two inputs. |

`list_insert`, `list_remove`, `list_swap_remove` and `list_split_off` take a mutable list and a zero-based `int` index. Removal requires an existing element. Insertion and splitting accept indices through the length. Each panics for an out-of-range index. Collection copies preserve their values across updates. [Language guide](language.md#typed-lists)

## Choosing a fallback

Use `option<T>` for a setting that may be missing and `result<T, E>` for a
value that may fail to parse. In this example a game defaults to two players.
Try an absent setting, an explicit count and a spelling mistake.

```rustv playground id=players
use std option;
use std result;

fn players(option<text> setting) -> result<int> {
    let raw = option.unwrap_or_else(setting, || "2");
    return result.map_err(parse_int(raw), |_| f"Expected a player count, got {raw}");
}

fn main() {
    for setting in [none(), some("4"), some("four")] {
        match players(setting) {
            ok(count) { print(f"Players {count}"); }
            err(problem) { print(problem); }
        }
    }
}
```

```text
Players 2
Players 4
Expected a player count, got four
```

Change the default `"2"` to `"3"`. Only the first line changes.
The last setting is present, so its parse error still reaches the player.

For a fixed value like `"2"`, the built-in `option_unwrap_or(setting, "2")`
also works. A callback becomes useful when making a default costs time or
has side effects. [Try a guest name](index.html#play/guest), then see how to
[parse an optional number](api/option.md#read-an-optional-number) without
discarding a parse error.

## Reporting every invalid value

A loop with `?` stops on the first failure. For a form or import where the
caller needs every problem at once, [`result.validate`](api/result.md#report-every-invalid-row)
runs the check once per item. It returns either the complete list of values or
the list of zero-based positions and errors. Use `result.partition_indexed` to
keep valid rows alongside the errors. For optional values, [`option.missing`](api/option.md#locate-gaps-in-a-batch)
returns the positions of all absent entries.

Use [`result.using`](api/result.md#release-a-resource-on-either-outcome) when successful
acquisition requires cleanup. Its release callback runs after the body returns,
even if the body uses `?` to return an error. If both fail, the body error comes
first. Avoid relying on a callback to run after a panic or cancellation.

## Working with sequences

Import `use std seq;` and pass a named function or an
[inline callback](language.md#inline-callbacks) such as `seq.map(items, |n| n * 2)`.
`seq.map(items, int_text)` calls `int_text` once per item. You can also
use a function from an imported module, such as `text.lower`.
[Score the team](index.html#play/podium) shows how to pass a callback
through your own [generic function](language.md#generic-functions) to
collect different fields from the same records.

The compiler checks the parameter count of callbacks declared in your
program. A callback for `seq.map` takes one item. A callback for
`seq.fold` takes the current state and the next item. Each operation
reads a snapshot of its input. Even if a callback suspends, it finishes
before the next one begins.

```rustv playground id=sequence-fold
use std seq;

fn add(int total, int value) -> int { return total + value; }

fn main() -> result<unit> {
    let values = seq.try_map(["4", "12", "6"], parse_int)?;
    let total = seq.fold(values, 0, add);
    print(int_text(total));
    return ok(());
}
```

```text
22
```

Replacing `"12"` with `"?"` stops the conversion before
`"6"` and propagates the parse error through `main`. Use `seq.filter_map`
with an option-returning callback to skip individual missing values instead.

| Operation | Behaviour |
| --- | --- |
| `seq.generate(count, make)?` | Build a list from zero-based indices. |
| `seq.cycle_at(items, index)` | Read a looping pattern, or get `none()` for an empty list. |
| `seq.rotated(items, distance)` | Shift left or right by a signed distance. [Rearrange a melody](api/seq.md#rearrange-a-looping-melody). |
| `seq.step_by(items, step)?` | Keep item zero and every nth item after it. |
| `seq.interleave(left, right)` | Alternate two lists and keep any extra items. |
| [`seq.merge`, `seq.merge_by`](api/seq.md#combine-two-tracks) | Combine two sorted lists in one pass. Keep the left items first on ties. |
| [`seq.binary_search`, `seq.lower_bound`, `seq.upper_bound`](api/seq.md#find-a-beat) | Find the first occurrence or the insertion range in a sorted list. |
| `seq.partition_point(items, test)` | Find where a true prefix ends by testing successive midpoints. |
| `seq.intersperse(items, separator)` | Insert a separator between neighbors. |
| `seq.windows(items, width)?` | Slide a fixed-width window by one item. [Compare runs of three turns](api/seq.md#compare-runs-of-three-turns). |
| `seq.reduce(items, step)` | Start with the first item. Return `none()` for empty input. |
| `seq.min_by(items, key)`, `seq.max_by(items, key)` | Find the first item with the smallest or largest key in a single pass. |
| `seq.map(items, transform)`, `seq.try_map(items, transform)` | Collect one output per input. The fallible version returns the first error or `ok(outputs)`. |
| `seq.map_indexed(items, transform)`, `seq.filter_map_indexed(items, choose)` | Pass the original zero-based index before the item. The second form skips missing values. |
| [`seq.try_map_indexed`, `seq.try_filter_map_indexed`](api/seq.md#report-the-first-broken-row) | Keep the original row number when reporting a conversion error. |
| [`seq.try_filter`, `seq.try_filter_map`](api/seq.md#search-as-far-as-necessary) | Keep matching items or their transformed values. Return the first error on failure. |
| `seq.try_find`, `seq.try_find_map` | Stop at the first match or error. Return `ok(none())` when the search ends without either. |
| `seq.try_for_each(items, visit)?` | Perform one fallible action at a time without collecting a list of unit values. |
| `seq.chunks(items, width)?`, `seq.chunk_by(items, key)` | Split into fixed-width rows or runs of adjacent equal keys. |
| `seq.pairwise(items, combine)`, `seq.scan(items, initial, step)` | Process neighbors or collect a running state after each item. |
| `seq.find_map(items, choose)` | Stop at the first present result. |
| `seq.take_while(items, test)`, `seq.drop_while(items, test)` | Keep or skip the matching prefix. |
| `seq.filter(items, keep)`, `seq.filter_map(items, choose)` | Keep items that pass a boolean test, or collect just the payloads of `some` results. |
| `seq.flatten(groups)`, `seq.flat_map(items, expand)` | Concatenate a list of lists, or concatenate the lists returned by a callback. Both preserve outer and inner order. |
| `seq.zip_with(left, right, combine)` | Call `combine(a, b)` on corresponding elements until either list ends. |
| `seq.fold(items, initial, step)`, `seq.try_fold(items, initial, step)` | Pass the current state and next item to `step`, from left to right. On empty input return `initial` or `ok(initial)`. The fallible version stops at the first error. |
| `seq.find(items, test)`, `seq.position(items, test)` | Return the first matching item or its zero-based index inside `some`. No match gives `none()`. |
| `seq.any(items, test)`, `seq.all(items, test)` | Stop as soon as the answer is known. On empty input, `any` returns false and `all` returns true. |
| `seq.unique(items)`, `seq.unique_by(items, key)` | Keep the first occurrence of each distinct value or key, in encounter order. |
| `seq.group_by(items, key)`, `seq.count_by(items, key)` | Return an ordered map of key to matching items in encounter order, or key to count. Counting stores only the totals. |

Distinct values and grouping keys must support a total order. Use `seq.unique_by`
to compare records by an ordered field. [Work through the station report](collections.md)
to combine `seq` with ordered sets, or [open the program](index.html#play/station-report).

## Source syntax trees

`use std syntax;` parses source in RustV with embedded Tree-sitter grammar tables for Rust, C, C++, Go, Java, JavaScript, Python, TypeScript and TSX. Supply the lowercase grammar name to `syntax.parse(language, source)`, using `cpp` for C++. Parsing returns a `result<syntax.Tree>`. The tree owns the UTF-8 source and retains incomplete syntax for editor workloads.

| Operation | Returned data |
| --- | --- |
| `syntax.nodes(tree, kinds, limit)` | Named nodes in source traversal order. An empty list of kinds selects all named nodes. |
| `syntax.within(node, kinds, limit)` | Matching nodes in the subtree, including its root when its kind matches. |
| `syntax.children(node)` | Immediate named children in source order. |
| `syntax.field(node, field)` | The immediate named child assigned to that grammar field, if present. |
| `syntax.text(node, max_bytes)` | Source text for the node, bounded at a UTF-8 character boundary. |

Nodes expose the grammar's `kind`, optional `field`, and one-based `start_line` and `end_line`. A node's half-open preorder range runs from `index` up to `after`. Use those intervals to find the enclosing declaration for a call.

## Text, bytes and native paths

To [pack an integer field](api/encoding.md#pack-a-score-and-a-color), use
`encoding.uint_le(value, width)` or `encoding.uint_be(value, width)`.
Choose a width of 1 to 8 bytes. Both report overflow. Read from a byte
offset with `encoding.read_uint_le(data, offset, width)` or
`encoding.read_uint_be(data, offset, width)`. Each returns `option<int>`
so a short record stays distinct from a stored zero.

`text.parse_f32(value)` and `text.parse_f64(value)` parse finite decimal
numbers, including exponents, at the requested precision. Surrounding
whitespace, overflow to infinity and nonfinite values return `none()`.
For elapsed seconds or fractional unit conversions use
`math.truncate_u64(value)`. This checks the double is in [0, 2⁶⁴) before
discarding fractional units. Use `math.integer` for exact conversions.

`math.fixed64(value, places)` returns optional decimal text for a finite
`f64` with exactly 0 through 18 fractional digits. The decimal separator
is a period and halfway values round to even. Nonfinite values and larger
precision requests return `none()`.

`text.escape_html(value)` escapes ampersands, angle brackets and both
quotes for HTML text nodes and quoted attributes. Use it on plain text
once. Script, style and URL contexts require their own handling.

`url.ip(value)` parses a bare IPv4 or IPv6 literal into `option<url.Ip>`
without resolving a name. The fields are `text` (canonical spelling),
`version` (4 or 6) and `octets` (4 or 16 bytes in network order).
Sort by version and then by octets for numeric address order. Whitespace,
ports, bracketed IPv6 URL hosts and zone identifiers are rejected.
Use [`url.network`](api/url.md#check-a-cidr-block) to get the inclusive
endpoints of a CIDR block and test address or subnet containment.

| Text operation | Result |
| --- | --- |
| `text.byte_len(value)` | UTF-8 byte count. For example, `"é"` occupies two bytes. |
| `text.char_index(value, byte)`, `text.char_offset(value, index)` | Convert a UTF-8 byte boundary to a Unicode scalar position or back. |
| `text.char_at`, `text.slice_chars`, `text.replace_chars`, `text.split_at_char` | [Read or edit at a cursor](api/text.md#edit-a-name-at-a-cursor). Positions count Unicode scalars. Invalid ranges yield `none()`. |
| `text.take_chars`, `text.drop_chars`, `text.ellipsize` | Keep a prefix, skip a prefix or shorten a label to a scalar limit with a marker. |
| `text.ascii_digits(value)`, `text.ascii_hex(value)` | True when every byte is an ASCII decimal digit or hexadecimal digit, respectively. Both accept empty text. |
| `text.ascii_lower(value)` | Converts ASCII `A` through `Z` to lowercase and preserves every other character. |
| `text.starts_with(value, prefix)`, `text.ends_with(value, suffix)` | Tests the exact prefix or suffix. An empty prefix or suffix matches. |
| `text.strip_prefix(value, prefix)`, `text.strip_suffix(value, suffix)` | Returns the remaining text inside `some` on a match. Returns `none()` when the affix is absent. |
| `text.rsplit_once(value, separator)` | Returns `option<text.SplitPair>`. Fields `first` and `second` hold the text on each side of the last occurrence. Either field can be empty. |
| `text.last_segment(value, separator)` | Text following the last occurrence. Returns the entire input when the separator is absent and empty text when it occurs at the end. |
| `text.contains_any(value, codepoints)` | Tests whether the text contains any Unicode scalar in the supplied `list<int>`. Invalid scalar values are ignored. |
| `text.parse_u64(value)` | Parses decimal text into `option<int>`. Accepts a leading plus and zeroes. Empty input, whitespace, a minus sign or overflow produces `none()`. |

`encoding.decode_utf16(data, little_endian, limit)` returns optional text. The limit counts decoded UTF-8 bytes. An odd input length, an unpaired surrogate or output exceeding the limit yields `none()`. Byte-order marks are preserved. `text.has_control_except(value, allowed)` detects Unicode control characters outside the supplied set.

`fs.entries(directory)` lists direct children sorted by native path. Each entry has a native `path` and a `kind` of `file`, `directory`, `link`, or `other`. It classifies symbolic links without following them.
For bounded batches in filesystem order, use [directory_reader](api/directory_reader.md).

`fs.file_stamp(path)` returns a comparable regular-file metadata snapshot with a `size` field. On Unix it includes the device, inode, and nanosecond modification and change times. It rejects a symbolic link in the final component. `fs.read_stamped(path, stamp, limit)` bounds the read, checks the opened file against the supplied snapshot, and rechecks the directory entry after reading. `fs.remove_stamped(path, stamp)` checks the regular file against the same snapshot immediately before removal and syncs the parent directory on Unix. These checks detect changes between operations. Writers still need coordination to exclude concurrent changes. `fs.entry_exists(path)` counts a dangling final symlink as present and propagates inspection errors.

For a read-only observation of any entry, including a final symlink, use
[the file_metadata package](api/file_metadata.md). It reports the kind,
byte count, modification time and age and distinguishes absence from an
I/O error. Use a stamp for subsequent checks on a regular file.

Large files can be inspected without loading their entire contents into a byte buffer.
Obtain a stamp with `fs.file_stamp(path)?` and check `stamp.size` against any
application limit before starting a scan. Each call checks the opened regular
file against that stamp and rechecks the handle and directory entry before
returning a successful result. These checks also apply to empty reads and
searches. They do not lock out writers.

| Operation | Result |
| --- | --- |
| `fs.read_range_stamped(path, stamp, offset, length)` | `result<bytes>` with exactly the requested byte range. An empty read at EOF is valid. Overflow, short reads and ranges past EOF are errors. |
| `fs.find_stamped(path, stamp, needle)` | `result<option<int>>` with the first byte offset, including matches across blocks. An empty needle matches at zero. An absent needle returns `ok(none())`. Memory use scales with the needle plus a fixed block. |
| `fs.sha256_stamped(path, stamp)` | `result<text>` containing the lowercase SHA-256 digest, computed incrementally on a blocking worker. |

[Binary file example](../tests/programs/storage/stamped_read.rv)

`fs.stage_text(path, content, expected)` writes UTF-8 text to a private temporary file in the destination directory, syncs it and returns an `fs.StagedText` handle. Pass `none()` to create a file or `some(stamp)` to replace a regular file you have already checked. The destination stays unchanged until `fs.publish_staged(handle)`. Publication refuses to overwrite a new file in create mode. Replacement checks the expected stamp again just before the rename. On Unix both modes use 0600 subject to the umask and sync the parent directory after publication. Copies share one publication attempt. Dropping the last unused handle removes the temporary file. Use a lock if writers can race on the same existing file. [Checked publication examples](../tests/programs/storage/file_stamp.rv)

Construct bytes with `b"message\n"`, `hex"00ff"` or `encoding.bytes(text)`. A byte returned as `int` has a value from 0 through 255.

A mutable buffer also supports `data[index] = value` and compound updates such as `data[0] += 1`. See [editing an element](language.md#edit-an-element) for a complete program and how copies behave.

| Byte operation | Result |
| --- | --- |
| `byte_replace(data, index, value)` | Requires a mutable byte buffer. Returns the old byte as `some(n)` or `none()` for an invalid index or value. |
| `bytes.zeroed(size)` | Allocate a byte buffer filled with zeroes. |
| `bytes.utf8_prefix(data)` | Byte count before the first malformed or incomplete UTF-8 sequence, or the entire length if valid. |
| `bytes.utf8_range(value, start, end)` | Decode a half-open byte range as UTF-8. Error offsets count from the start of the range. |
| `bytes.len(data)`, `bytes.get(data, i)`, `bytes.index(data, i)` | Length and zero-based reads. `get` returns `some(0)` for a zero byte and `none()` past the end. `index` panics past the end. |
| `bytes.get_range(data, start, end, inclusive)`, `bytes.index_range(data, start, end, inclusive)` | A half-open range uses an exclusive end, with `none()` meaning the end of the buffer. An inclusive range requires `some(last_index)`. Invalid bounds yield `none()` from `get_range` and a panic from `index_range`. A whole-buffer selection shares storage. Other selections copy the chosen bytes. |
| `bytes.valid_utf8(data)`, `bytes.plain_utf8(data)` | Both check the entire buffer for valid UTF-8. `plain_utf8` also rejects bytes 0–8, 14–31 and 127. |
| `bytes.starts_with(data, prefix)`, `bytes.ends_with(data, suffix)` | Tests the exact byte prefix or suffix, including arbitrary non-UTF-8 bytes. |
| `bytes.contains(data, octet)` | Checks for one byte. Empty input and integer values above 255 return false. |
| `bytes.find(data, needle)`, `bytes.rfind(data, needle)` | Return the first or last matching byte offset, or `none()`. An empty needle matches at either end. |
| `bytes.split_once(data, separator)`, `bytes.rsplit_once(data, separator)` | [Split a binary record](api/bytes.md#split-a-binary-record) at the first or last separator. Access the two buffers through `first` and `second`. |
| `bytes.strip_prefix(data, prefix)`, `bytes.strip_suffix(data, suffix)` | Return the remaining bytes after a match, or `none()` on a mismatch. |
| `bytes.histogram(data)` | Returns 256 unsigned counts, indexed by byte value. The count at index zero includes every NUL byte. |
| `bytes.find_byte(data, start, byte)`, `bytes.find_not(data, start, byte)` | Returns the first index at or after `start` that matches or differs from `byte`, respectively. Both return `none()` for an invalid octet, a start past the end, or no match. |
| `bytes.ascii_runs(data, encoding, minimum, min_alnum, preview, limit, require_nonblank_preview)` | Returns a fallible record containing `total` qualifying runs and at most `limit` entries. Each entry has a byte `offset`, a full byte `length` and a `text` preview. |
| `bytes.chunks(data, width)`, `bytes.chunks_exact(data, width)` | Return a repeatable `bytes.Chunks` view over consecutive blocks. `chunks` includes the final short block, and `chunks_exact` omits it. Width zero panics, even for empty input. |
| `bytes.windows(data, width)` | Returns a repeatable `bytes.Windows` view. Each window starts one byte after the previous one and contains exactly `width` bytes. Width zero panics. |
| `bytes.iter_first_lines(data, count)`, `bytes.first_lines(data, count)` | Read up to `count` lines with their original terminators. The iterator returns a `bytes.Lines` view and `first_lines` produces a list. Empty input yields zero lines. |
| `bytes.iter_line_range(data, first, last)`, `bytes.line_range(data, first, last)` | Read lines numbered `first` through `last` inclusive, starting at 1. Strip LF and CRLF and preserve a final standalone CR. A zero start or reversed range yields no lines. The iterator returns a `bytes.Lines` view and `line_range` produces a list. |
| `bytes.contains_window(data, width, needle)` | Tests consecutive, overlapping windows for equality with `needle`. A positive width different from the needle length yields false. Width zero panics. |
| `bytes.contains_any(data, set)`, `bytes.all_in_set(data, set)` | Tests whether any or every input byte belongs to the supplied byte set. For empty input, `contains_any` returns false and `all_in_set` returns true. |
| `bytes.option_in_set(value, set)` | Tests an `option<int>` for membership in a byte set. A missing or out-of-byte-range value returns false. |

`bytes.ascii_runs` scans maximal runs of printable ASCII and tabs. Use `"ascii"`, `"utf-16le"` or `"utf-16be"`. Wide encodings visit even byte offsets first, then odd offsets. The two minimums apply to the full character and alphanumeric counts. A preview includes at most `preview` characters. Set `require_nonblank_preview` to exclude runs with empty or whitespace-only previews before either counting or retaining them. Use `limit` zero to count without storing entries. [Byte examples](../tests/programs/text/byte_runs.rv)

Use `fs` to append a suffix without converting a native Unix filename to UTF-8. These operations work in memory.

| Native path operation | Result |
| --- | --- |
| `fs.file_name(p)`, `fs.file_stem(p)`, `fs.extension(p)` | Returns an `option<path>` containing the requested component. For `archive.tar.gz` these yield `archive.tar.gz`, `archive.tar` and `gz`. A leading dot alone as in `.gitignore` does not introduce an extension. |
| `fs.parent(p)`, `fs.empty(p)` | Returns the lexical parent as an `option<path>` or tests for an empty underlying name, respectively. A single relative filename has an empty parent, while a filesystem root has no parent. |
| `fs.join_path(base, child)`, `fs.with_file_name(p, name)` | Joins two native paths or replaces the final filename. Both return a `path` and follow the platform’s path rules. |
| `fs.append_os(value, suffix)`, `fs.os_equal(left, right)` | Concatenates native names without inserting a separator or compares their exact underlying spellings. On Unix, `fs.os_equal(path("a/"), path("a"))` is false. |
| `fs.to_text(p)`, `fs.display(p)` | `to_text` returns `some(text)` for valid Unicode and `none()` otherwise. `display` returns text for diagnostics, which can contain replacement characters. |

`env.process_id()` returns the current process ID as an `int`.

## Examples

`regex.find_all(pattern, text)` returns a list of non-overlapping matches in input order. Each `regex.Match` has the matched `text` and zero-based UTF-8 byte offsets `start` (inclusive) and `end` (exclusive). An empty pattern matches each character boundary, including the end. Use the byte offsets to keep punctuation between successive matches. See the [regular expression guide](api/regex.md).

This native example checks a diagnostic label before reading the system clock. RustV handles the regular expression and formats the UTC timestamp. Run it with the full or portable SDK.

```rustv
use std regex;
use std time;

fn timestamp_for(text label) -> result<text> {
    let pattern = regex.compile("^[a-z][a-z0-9_-]*$")?;
    if !regex.is_match(pattern, label) { return err("invalid label"); }
    return time.now_rfc3339();
}

fn main() -> result<unit> {
    let label = "build_42";
    let stamp = timestamp_for(label)?;
    print(f"{stamp} {label}");
    ok(())
}
```

Try changing the label to `"42_build"` to see the validation error. The pattern requires a lowercase ASCII letter at the start.

`time.format_utc(seconds, nanos)` accepts a Unix seconds count and a subsecond remainder below 1,000,000,000. It preserves fractional precision with an explicit `+00:00` offset. `time.format_rfc3339(unix_ms)` returns UTC text with three fractional digits and a trailing `Z`. `time.parse_rfc3339(text)` accepts explicit offsets and discards submillisecond precision. Both return a result. The supported UTC range runs from the Unix epoch through year 9999. Invalid dates, earlier instants and leap seconds return errors. [Named time zones](api/time.md#show-local-time-for-a-utc-instant) also support signed Unix seconds before the epoch. [RustV clock implementation](../core/time/time.rv)

[Music catalog](../examples/music_catalog.rv) decodes a typed track, resolves its media URL and writes CSV. [WAV inventory](../examples/wav_inventory.rv) walks a glob and reports channel count, sample rate and frame count. [Standard-library integration](../tests/programs/runtime/standard.rv) exercises the modules together against local files and a loopback web server.

## Git, archives and repository datasets

| Module | Repository and dataset operations |
| --- | --- |
| [`git`](api/git.md) | `open(path)` opens a local repository. `head(repo)` returns the committed tree in path order. Each entry exposes its repository-relative path, object ID and mode. `bounded_head(repo,limits)` also enforces entry, depth, path and Git tree-object budgets. `blob_size` reads the object header and `blob` returns its bytes. `clone(address,path)` publishes a staged checkout on Linux. `update(repo)` fetches the tracking branch and fast-forwards a clean checkout. `clone_public` and `update_public` use anonymous HTTP(S), with redirects disabled and the expected origin verified on update. `mirror(repo,destination)` pushes all local refs and removes refs unique to the selected backup. |
| [`archive`](api/archive.md) | `create(path)`, `file(writer,name,bytes,mode)`, `link(writer,name,target)` and `finish(writer)` stream GNU tar members through Zstandard. Finish syncs the temporary file, atomically publishes it and syncs the parent directory on Unix. |
| [`parquet`](api/parquet.md) | Build fields with `utf8`, `large_utf8`, `int64`, `boolean`, `record` and `large_list`. `write(path,fields,json_rows)` encodes compressed Arrow records. `inspect(path)` reads schema and row-group metadata. `read_page(path,offset,limit,names)` reads a bounded page of projected JSON rows. `required_text_row(path,names)` verifies a single-row file and returns the requested required UTF-8 fields in caller order. |
| [`document`](api/document.md) | `extract(sdk,extension,bytes)` returns UTF-8 converter output. The full Linux SDK provides Poppler, LibreOffice and Calibre in a read-only runtime. Each invocation receives one input file, bounded private temporary storage, a time limit and isolated network and process namespaces. |
| [`lfs`](api/lfs.md) | `sync(sdk,checkout,just_cloned,expected_public_origin)` uses the full SDK’s Git and Git LFS executables for HTTP(S) checkout hydration and clean fast-forward. An expected public origin, when supplied, must match the configured tracking remote. |
| [`streams`](api/streams.md) | Implement `Reader` and `Writer` for your own types. Buffer, pause and resume transfers between memory, files and custom endpoints. |
| [`io`](api/io.md) | [Fold a file line by line](api/io.md#process-lines-within-a-scope), [stream typed JSON Lines](api/io.md#stream-typed-json-lines) or [publish validated output](api/io.md#publish-validated-output) on native hosts. |
| [`io`](api/io.md) and [`process`](api/process.md) | `io.prompt_line(prompt)` flushes the prompt and returns an optional input line. `process.read_text(program,args,limit)` runs a named executable and bounds its output. `process.shell_text(sdk,script,limit)` uses the bundled shell on full Linux installations. |
| [`net`](api/net.md) | Resolve names, listen on a free port, send bytes over TCP or UDP and exchange text or binary WebSocket messages. Each wait takes a timeout in milliseconds. Try the three loopback examples without an external server. |
| [`http`](api/http.md) and [`url`](api/url.md) | `http.get(address,headers,byte_limit)` returns status and UTF-8 body with redirects disabled. `header` and `link` inspect response headers. `url.scoped(base,current,target)` resolves a continuation within the configured HTTP(S) origin and path. |
| [`http`](api/http.md) | `get_public_bytes(address,accept,byte_limit,timeout_ms)` returns `result<bytes>` for an anonymous HTTP(S) GET. It follows up to 50 redirects across hosts. An HTTPS starting URL requires HTTPS throughout. Each request sends the supplied Accept value. One timeout covers the redirect chain and final body. HTTP errors, credential-bearing addresses and oversized responses return an error. |
| [`fs`](api/fs.md) and [`env`](api/env.md) | [Temporary directories](api/fs.md#own-a-temporary-directory), [bounded copies](api/fs.md#copy-files-and-trees), [transactional edits](api/fs.md#edit-a-text-file-transactionally), `fs.read_bounded`, `read_regular_bounded`, `digest`, `replace_text`, `lock`, `create_text`, `create_dirs`, `checked_join`, `join`, `parent`, `exists` and `display` operate on native paths. `env.get` reads text, `env.path` reads native path values, `env.temp_dir` returns the temporary directory, `env.process_id` returns the process identifier and `env.os` returns the target OS. |

[Stream a file](api/fs.md#stream-a-file-in-the-background) with `fs.lines` or `fs.chunks`. Both return bounded task queues that you can select alongside other streams of the same type. [Watch for edits](api/fs.md#watch-for-edits) with `fs.watch_next` for individual paths or `fs.watch_change` for a single refresh signal.

Git object access, archive I/O, Parquet operations and document conversion run on blocking workers. The SDK builds these modules ahead of time. Gitbox and `std parquet` share the RustV reader and writer. Gitbox preserves one repository per row group and reads just the identity columns when rebuilding its resume index.

`git.fetch_update(repo)` fetches the tracking branch and returns a `git.FetchedUpdate`. `git.fetch_update_at(repo, address)` also verifies the origin before using selected SSH credentials. The public and credential-scoped variants are `fetch_update_public(repo, address)` and `fetch_update_https(repo, address, pair)`. When the result’s `status` is `behind`, call `git.apply_update(fetched)` to fast-forward. The SDK verifies the branch, both commit IDs and worktree state again before applying the update. You can report the fetch and the fast-forward separately.

The full Linux SDK exposes `lfs.checkout_step(sdk, checkout, phase, expected)`, `checkout_step_https(sdk, checkout, phase, expected, pair)` and `checkout_step_ssh(sdk, checkout, phase, expected)`. Use `check` for preflight and `fetch` to obtain the checkout status. If the result begins with `behind `, pass that complete value back as the next phase to fast-forward the inspected branch and commit. Use `pull` to hydrate LFS objects. The SSH operation requires the selected account’s exact clone URL and trusted host key. [Git LFS guide](api/lfs.md)

On Unix, `archive.create_with_mode(path, mode)`, `parquet.write_with_mode(path, fields, rows, mode)` and `fs.replace_text_with_mode(path, text, mode)` apply the requested permission bits at file creation, subject to the process umask. Each accepts a mode between `0o000` and `0o777`. The original operations request `0o600`. On Linux, `fs.lock_dir(path)` takes an exclusive advisory lock on an existing directory and releases it when the handle drops.

## SDK-owned Linux services

| Module | Operations and behavior |
| --- | --- |
| [`service`](api/service.md) | `install(name, entry, args, first, interval)` schedules this executable with the supplied argument list. `install_on_login(name, entry, args, first, interval, login_args)` also registers the executable and its login arguments with the user's XDG desktop. `remove` unregisters the installed entry. Delays are seconds. The application's worker entry calls `serve(name)`. `status(name)`, `start(name, entry)` and `remove(name)` manage the private timer. |
| [`system`](api/system.md) | Copy and paste text or display a desktop notification on Linux, macOS and Windows. Each request reports failure through a `result`. |
| [`vault`](api/vault.md) | `set(directory, name, value)`, `get(directory, name)`, `names(directory)` and `delete(directory, name)` access an authenticated local vault. `merge(directory, entries)` writes a map of names to secrets atomically and returns the number of newly added names. Missing names return an option from `get` and false from `delete`. |
| [`io`](api/io.md), [`process`](api/process.md) | `secret_line(prompt)` reads a bounded line with terminal echo disabled. `start_self(args)` starts the current executable. `start_program(path, args)` streams a specified executable with the same API. Invalid UTF-8 and embedded NULs in a display line become U+FFFD. Read merged stdout and stderr with `next_line(job)` through EOF, then collect its exit status with `finish(job)`. Each line retains at most 64 KiB plus a truncation marker. |
| [`desktop`](api/desktop.md) | `virtual(sdk, form, new_directory)` opens a private display server. `open(sdk, form, framebuffer, keyboard, pointer)` uses a dedicated Linux framebuffer. `snapshot(sdk, form, output)` writes a PNG. `next(session)` returns an action as JSON or EOF. `update(session, kind, first, second)` updates a log line, keyed table row, folder chooser or completion status. |
| [`http`](api/http.md) | `get_retry(address, headers, byte_limit)` permits three retries for connection failures, timeouts, interrupted bodies and selected transient HTTP statuses. It honors numeric Retry-After and rate-limit reset waits of up to 30 seconds per retry. A longer or unrecognized wait returns the response for the caller to handle. |
| [`http`](api/http.md) | `get_retry_all(address, headers, byte_limit, retries, delay_seconds, timeout_seconds)` retries transport failures and HTTP errors (status 400 or higher). Each attempt has its own timeout. For 408, 429, 500, 502, 503 and 504, the wait is the greater of the requested delay and the server's numeric or HTTP-date `Retry-After`. The server can extend the wait by specifying up to six hours. Other failures use the requested delay. Setting `retries` to zero makes a single attempt. HTTP errors return their status and headers with an empty body. Successful responses enforce the byte limit and UTF-8 decoding. |

For authenticated HTTPS Git operations, create a scoped handle with `git.https_credentials(origin, username, password)`. Use it with `git.clone_https(address, path, credentials)`, `git.update_https(repo, address, credentials)` or `lfs.sync_https(sdk, path, cloned, address, credentials)`. Each operation checks the remote against the credential origin.

A desktop form is JSON with a title, two column labels, text fields with initial values, checkboxes, and action buttons. See how to [handle display events](api/desktop.md#respond-to-virtual-display-events).

## Streaming protocols and local Git reads

`io.read_line()` returns `result<option<text>>`. It waits for a complete UTF-8 stdin line, and returns `none()` at EOF. `io.write_line(text)` writes a line and flushes stdout. Separate the reader from the dispatcher so a program can send notifications while a request is running. A JSON-RPC reader can use `task.signals()` with `task.mark`, `task.marked`, and `task.take_mark` to track cancellations by request ID. `json.value(record)` turns a serializable record into a JSON value. Use `let row: Row = json.from_value(value)?;` to deserialize an existing JSON value directly into a typed record. A mismatched shape returns an error. `json.keys(value)` returns the keys of an object, and `json.with_field(object, key, value)` returns an updated object.

`git.status_report(checkout, byte_limit)` returns the branch description and bounded status entries. Each entry carries a two-column status code, its path, and an optional previous path for a rename. Paths with invalid UTF-8 are represented by `none()` so callers can count and omit them. The full Linux SDK also provides `git.history_paths`, `git.history_commits`, `git.changed_paths`, `git.show_commit`, `git.show_file`, `git.blame_file`, `git.pickaxe`, `git.diff_paths`, and `git.diff_patch`. These operations accept the SDK path and checkout as their first two arguments. They use the SDK Git executable in a read-only filesystem view of the repository with a 20-second deadline and a 96 KiB output limit. Results carry a truncation flag. [Git query examples](api/git.md)


`git.numstat_history(sdk, checkout, revision, paths, limit)` reads complete NUL-delimited commit and line-change records for the selected file histories, with a 768 KiB output bound. `git.path_commits`, `git.commit_files`, and `git.files_between` provide commit IDs and filenames for history or revision comparisons. Use these results to count contributors or identify files that change together.

For a projection onto a fixed number of dimensions, `encoding.sha1_bucket(text, dimensions)` reads the first two digest bytes as an unsigned big-endian integer and reduces it modulo the dimension count. `text.char_windows(text, width, limit)` returns at most `limit` overlapping windows of `width` Unicode scalar values.
