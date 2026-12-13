# First-party standard API

Import a module once at the top of a native program, for example `use std csv;`. Qualified calls such as `csv.row(cells)` follow normal RustV call semantics. A program can combine multiple standard modules, Lantern and explicit Rust imports. Each input namespace has a single meaning per source file.

The compatibility boundary is the RustV spelling, value types, error behavior and observable results of the documented operations. Applications can keep these calls when their implementation moves from a Rust crate into RustV. The CSV row encoder and glob result collector already live in [core/csv.rv](../core/csv.rv) and [core/glob.rv](../core/glob.rv). The initial native backend represents RustV values with Rust types. Rebuild the SDK and consumer executables together when the underlying toolchain changes.

| Module | Public operations and behavior |
| --- | --- |
| `json` | `parse(text)` yields a fallible JSON value. `get`, `at`, `text` and `int` return options. `encode` writes JSON. Declare a `json struct` and call `decode` with a known result type or `encode_record` for typed JSON. Field names match the RustV declaration. Typed maps decode both JSON objects and arrays of key/value pairs. Pair arrays reject duplicate keys. |
| `csv` | `row(list<text>)` quotes a single record, without a trailing newline. `parse(text)` reads records including the first. `open(path)` and `next(reader)` stream rows as `result<option<list<text>>>`. Unequal record widths produce errors by default. Use `open_flexible(path)` for variable-width rows. |
| `glob` | `open(pattern)` and `next(paths)` iterate native paths. `paths(pattern)` collects all matches. Invalid patterns and traversal failures propagate as errors. |
| `xml` | `open(path)` and `next(stream)` stream UTF-8 events with `kind` and `value`. Kinds include start, end, empty, text, cdata and reference. Names retain prefixes. Declarations, comments, attributes and namespace resolution are outside this event API. `elements(text)` collects start and empty element names. |
| `url` | `parse(text)` and `resolve(base, relative)` return results. `host(url)` returns optional text. `text(url)` serializes the parsed address. |
| `http` | `get_text(url)` performs an async GET using a shared client, checks HTTP error status and returns `result<text>`. HTTPS uses platform TLS. |
| `task` | `channel(capacity)` creates a bounded text channel with sender and receiver handles. `send` waits for capacity, and `receive` returns an option. `parallel_map(list, function)` schedules bounded concurrent calls and preserves input order. |
| `time`, `random` | `time.sleep(ms)` suspends a task. `time.monotonic_ms()` measures process-local elapsed time. `time.unix_ms()` returns a fallible wall-clock timestamp. `random.int()` produces a random unsigned 64-bit value. |
| `log`, `error` | `debug`, `info`, `warn` and `error` write leveled messages to stderr with task identity. `error.new`, `context`, `cause`, `message` and `report` build and inspect error chains. Use `result<T,error.Error>` for typed errors. |
| `text` | `trim` removes surrounding whitespace, `lower` applies Unicode lowercasing and `alphanumeric` keeps Unicode letters and numbers. `char_count(value)` counts Unicode scalar values. For example, `"雪"` has one scalar and three UTF-8 bytes. `repeat(value, count)` concatenates the complete value `count` times. Empty input or zero repetitions yield empty text. A result exceeding platform string capacity panics. |
| `regex` | `compile(pattern)` returns `result<regex.Pattern>`. Reuse the compiled pattern with `is_match(pattern, text)`, `find(pattern, text)` or `captures(pattern, text)`. Matching searches anywhere unless the pattern has anchors. `find` returns the first matching substring as optional text. `captures` returns an optional list of optional strings for the first match. Index zero holds the whole match. An unmatched group yields `none()` and a group that matched zero characters yields `some("")`. |
| `encoding` | `bytes(text)` encodes UTF-8. `text(bytes)` decodes it fallibly. `base64`, `decode64` and `sha256` operate on bytes. Hashes are lowercase hexadecimal. `hex(bytes)` writes two lowercase digits for each byte. `hex_int(value)` writes an unsigned integer in lowercase hexadecimal without padding or a prefix. `unhex(text)` decodes hexadecimal input. `open_aes256_gcm(key, nonce, sealed, associated_data)` authenticates and decrypts a message with a 32-byte key, a 12-byte nonce and a 16-byte tag appended to the ciphertext. |
| `bytes` | Immutable byte buffers support length, indexed and ranged reads, UTF-8 validation and searches by literal or byte set. |
| `math` | `real(n)` converts an unsigned integer to `f64`. `integer(x)` returns an `option<int>` for integral values in [0, 2⁶⁴). Negative, fractional, infinite and NaN values return `none()`. Use `integer(round64(x))` for explicit rounding. `log2_64(x)` and `ln64(x)` return negative infinity for zero and NaN for negative inputs. |
| `wav` | `info(path)` returns channels, rate, frames and bits. `read_pcm16(path)` returns interleaved normalized floats. `encode_pcm16(rate, channels, samples)` returns WAV bytes, with samples scaled to signed 16-bit PCM. Read and encode are fallible. |
| `audio` | `play_wav(path)` opens the default audio output and waits for playback. File, decode and device errors return to the caller. |

Stream and channel handles share state across copies. Concurrent reads consume from the same stream. A receiver yields `none()` after all senders have been dropped and queued messages are drained. The channel record itself holds a sender.

`task.group()` creates a `task.Group<T>` that collects results as jobs finish. Use `task.submit(group, value, function)` to start a call that returns `T`. Use `task.next(group)` to wait for a result. It returns `ok(some(value))` on completion, `ok(none())` when the group is empty, and an error if a job panics. The last handle cancels unfinished jobs when dropped. The caller controls concurrency by limiting outstanding submissions. Gitbox submits up to eight page requests and replaces each as a result arrives.

`task.next_timeout(group, milliseconds)` limits the wait for a completion. After propagating errors with `?`, the outer option is `none()` on timeout. A completed wait yields `some(some(value))` for a job or `some(none())` for an empty group. Pending jobs remain available for a later receive.

`json.encode_pretty(value)` returns a fallible UTF-8 JSON string with sorted object keys, two-space indentation and no trailing newline. Gitbox uses this representation for checksum manifests.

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

## Built-in collections

These operations are available in every native source file.

| Operation | Result |
| --- | --- |
| `list_last(items)` | Optional final element. The list keeps its contents. |
| `list_pop(items)` | Removes and returns the final element of a mutable list. Both `list_last` and `list_pop` yield `none()` on empty input. |
| `list_contains(items, value)` | Scans for an equal element and stops at the first match. |
| `list_sort(items)` | Stably sorts a mutable list in ascending order and returns `unit`. Elements must have a total order. |
| `list_is_sorted(items)` | Checks that elements are in nondecreasing order. Empty and one-element lists return true. Requires the same element order as `list_sort`. |
| `sorted_by(items, key)`, `sorted_by(items, key, limit)` | Returns a new list ordered by ascending key, keeping input order for ties. The optional unsigned limit caps the output length. Both forms call the named key function once per element in input order, including when the limit is zero. A limit smaller than the input length uses auxiliary space proportional to the limit. |
| `list_extend(items, more)` | Appends all elements of `more` to a mutable list of the same element type, preserving order. Returns `unit`. |
| `list_truncate(items, limit)` | Shortens a mutable list to at most `limit` elements. Zero clears the list. Returns `unit`. |
| `list_get_range(items, start, end, inclusive)` | Returns `option<list<T>>`. Pass `some(index)` for an explicit end or `none()` for the list length with an exclusive end. An inclusive end selects through that index. After conversion to exclusive bounds, a valid range satisfies `start <= end <= length`. Invalid bounds and inclusive-end overflow yield `none()`. A whole-list result shares storage. |
| `map_len(table)` | Number of distinct keys, available in constant time. |
| `map_contains(table, key)` | Checks key presence in the ordered map without copying the stored value. A key mapped to `none()` is present. |
| `map_get_before(table, bound)` | Returns the value at the greatest key strictly less than `bound`, or `none()` when the map has no such key. |
| `map_values(table)` | Collects the values in ascending key order, retaining duplicate values. |
| `map_iter_keys(table)`, `map_iter_values(table)` | Reusable snapshot views in ascending key order. A loop copies only the visited keys or values. In `for i, value in map_iter_values(table)`, `i` counts from zero. |

Collection copies preserve their values across updates. [Language guide](language.md#typed-lists)

## Source syntax trees

`use std syntax;` exposes the SDK's precompiled tree-sitter grammars for Rust, C, C++, Go, Java, JavaScript, Python, TypeScript and TSX. Supply the lowercase grammar name to `syntax.parse(language, source)`, using `cpp` for C++. Parsing returns a `result<syntax.Tree>`. The tree owns the UTF-8 source and retains incomplete syntax for editor workloads.

| Operation | Returned data |
| --- | --- |
| `syntax.nodes(tree, kinds, limit)` | Named nodes in source traversal order. An empty list of kinds selects all named nodes. |
| `syntax.within(node, kinds, limit)` | Matching nodes in the subtree, including its root when its kind matches. |
| `syntax.children(node)` | Immediate named children in source order. |
| `syntax.field(node, field)` | The immediate named child assigned to that grammar field, if present. |
| `syntax.text(node, max_bytes)` | Source text for the node, bounded at a UTF-8 character boundary. |

Nodes expose the grammar's `kind`, optional `field`, and one-based `start_line` and `end_line`. A node's half-open preorder range runs from `index` up to `after`. Gitbox uses these intervals to attach parsed calls and definitions to their enclosing declarations. [Gitbox syntax analysis](../ports/gitbox/mcp_index_syntax.rv)

## Text, bytes and native paths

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

Gitbox validates digest text, recognizes file signatures in arbitrary bytes and builds sidecar names from native paths. [Imported export helpers](../ports/gitbox/imported_export.rv) · [Manifest path helper](../ports/gitbox/export_manifest.rv)

| Text operation | Result |
| --- | --- |
| `text.byte_len(value)` | UTF-8 byte count. For example, `"é"` occupies two bytes. |
| `text.ascii_digits(value)`, `text.ascii_hex(value)` | True when every byte is an ASCII decimal digit or hexadecimal digit, respectively. Both accept empty text. |
| `text.ascii_lower(value)` | Converts ASCII `A` through `Z` to lowercase and preserves every other character. |
| `text.starts_with(value, prefix)`, `text.ends_with(value, suffix)` | Tests the exact prefix or suffix. An empty prefix or suffix matches. |
| `text.strip_prefix(value, prefix)`, `text.strip_suffix(value, suffix)` | Returns the remaining text inside `some` on a match. Returns `none()` when the affix is absent. |
| `text.rsplit_once(value, separator)` | Returns `option<text.SplitPair>`. Fields `first` and `second` hold the text on each side of the last occurrence. Either field can be empty. |
| `text.last_segment(value, separator)` | Text following the last occurrence. Returns the entire input when the separator is absent and empty text when it occurs at the end. |
| `text.contains_any(value, codepoints)` | Tests whether the text contains any Unicode scalar in the supplied `list<int>`. Invalid scalar values are ignored. |
| `text.parse_u64(value)` | Parses decimal text into `option<int>`. Accepts a leading plus and zeroes. Empty input, whitespace, a minus sign or overflow produces `none()`. |

`encoding.decode_utf16(data, little_endian, limit)` returns optional text. The limit counts decoded UTF-8 bytes. An odd input length, an unpaired surrogate or output exceeding the limit yields `none()`. Byte-order marks are preserved. `text.has_control_except(value, allowed)` detects Unicode control characters outside the supplied set.

`fs.entries(directory)` lists direct children in native path order. Each entry has a native `path` and a `kind` of `file`, `directory`, `link`, or `other`. It classifies symbolic links without following them.

`fs.file_stamp(path)` returns a comparable regular-file metadata snapshot with a `size` field. On Unix it includes the device, inode, and nanosecond modification and change times. It rejects a symbolic link in the final component. `fs.read_stamped(path, stamp, limit)` bounds the read, checks the opened file against the supplied snapshot, and rechecks the directory entry after reading. `fs.remove_stamped(path, stamp)` checks the regular file against the same snapshot immediately before removal and syncs the parent directory on Unix. These checks detect changes between operations. Writers still need coordination to exclude concurrent changes. `fs.entry_exists(path)` counts a dangling final symlink as present and propagates inspection errors.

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

[Binary file example](../tests/stamped_read.rv)

`fs.stage_text(path, content, expected)` writes UTF-8 text to a private temporary file in the destination directory, syncs it and returns an `fs.StagedText` handle. Pass `none()` to create a file or `some(stamp)` to replace a regular file you have already checked. The destination stays unchanged until `fs.publish_staged(handle)`. Publication refuses to overwrite a new file in create mode. Replacement checks the expected stamp again just before the rename. On Unix both modes use 0600 subject to the umask and sync the parent directory after publication. Copies share one publication attempt. Dropping the last unused handle removes the temporary file. Use a lock if writers can race on the same existing file. [Checked publication examples](../tests/file_stamp.rv)

Construct bytes with `b"message\n"`, `hex"00ff"` or `encoding.bytes(text)`. A byte returned as `int` has a value from 0 through 255.

| Byte operation | Result |
| --- | --- |
| `bytes.len(data)`, `bytes.get(data, i)`, `bytes.index(data, i)` | Length and zero-based reads. `get` returns `some(0)` for a zero byte and `none()` past the end. `index` panics past the end. |
| `bytes.get_range(data, start, end, inclusive)`, `bytes.index_range(data, start, end, inclusive)` | A half-open range uses an exclusive end, with `none()` meaning the end of the buffer. An inclusive range requires `some(last_index)`. Invalid bounds yield `none()` from `get_range` and a panic from `index_range`. A whole-buffer selection shares storage. Other selections copy the chosen bytes. |
| `bytes.valid_utf8(data)`, `bytes.plain_utf8(data)` | Both check the entire buffer for valid UTF-8. `plain_utf8` also rejects bytes 0–8, 14–31 and 127. |
| `bytes.starts_with(data, prefix)`, `bytes.ends_with(data, suffix)` | Tests the exact byte prefix or suffix, including arbitrary non-UTF-8 bytes. |
| `bytes.contains(data, octet)` | Checks for one byte. Empty input and integer values above 255 return false. |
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

`bytes.ascii_runs` scans maximal runs of printable ASCII and tabs. Use `"ascii"`, `"utf-16le"` or `"utf-16be"`. Wide encodings visit even byte offsets first, then odd offsets. The two minimums apply to the full character and alphanumeric counts. A preview includes at most `preview` characters. Set `require_nonblank_preview` to exclude runs with empty or whitespace-only previews before either counting or retaining them. Use `limit` zero to count without storing entries. [Byte examples](../tests/byte_runs.rv)

Gitbox can append a manifest suffix to a non-UTF-8 Unix filename because `fs` exposes the native components as `path` values. These operations work in memory.

| Native path operation | Result |
| --- | --- |
| `fs.file_name(p)`, `fs.file_stem(p)`, `fs.extension(p)` | Returns an `option<path>` containing the requested component. For `archive.tar.gz` these yield `archive.tar.gz`, `archive.tar` and `gz`. A leading dot alone as in `.gitignore` does not introduce an extension. |
| `fs.parent(p)`, `fs.empty(p)` | Returns the lexical parent as an `option<path>` or tests for an empty underlying name, respectively. A single relative filename has an empty parent, while a filesystem root has no parent. |
| `fs.join_path(base, child)`, `fs.with_file_name(p, name)` | Joins two native paths or replaces the final filename. Both return a `path` and follow the platform’s path rules. |
| `fs.append_os(value, suffix)`, `fs.os_equal(left, right)` | Concatenates native names without inserting a separator or compares their exact underlying spellings. On Unix, `fs.os_equal(path("a/"), path("a"))` is false. |
| `fs.to_text(p)`, `fs.display(p)` | `to_text` returns `some(text)` for valid Unicode and `none()` otherwise. `display` returns text for diagnostics, which can contain replacement characters. |

`env.process_id()` returns the current process ID as an `int`. Gitbox uses it when constructing a partial export filename.

## Examples

`regex.find_all(pattern, text)` returns a list of non-overlapping matches in input order. Each `regex.Match` has the matched `text` and zero-based UTF-8 byte offsets `start` (inclusive) and `end` (exclusive). An empty pattern matches each character boundary, including the end. The Kokoro phonemizer uses these spans to preserve punctuation between spoken sections. [Kokoro punctuation splitter](https://github.com/ktheindifferent/osf-kokoro/blob/f52a24b3aced0012ba888007edafbc835686c955/src/g2p/phonemize_js.rs#L93-L120)

Sam validates text against configurable patterns, and music records UTC timestamps in its diagnostics. The SDK builds their underlying `regex` and `chrono` crates once. Applications use the following RustV functions without a Cargo manifest. [Sam validation](https://github.com/ktheindifferent/Sam/blob/8a8102fc4e3ca829a02c6140c7f95884def9f11b/src/lib/services/validation.rs#L119-L128) · [Music diagnostics](https://github.com/ktheindifferent/music/blob/b4701e909039cd20f2da0cf7e5b1d935162dbce4/crates/ohm-core/src/diagnostics.rs#L97)

```rust
use std regex;
use std time;

fn timestamp_for(text label) -> result<text> {
    let pattern = regex.compile("^[a-z][a-z0-9_-]*$")?;
    if !regex.is_match(pattern, label) { return err("invalid label"); }
    return time.now_rfc3339();
}
```

`time.format_rfc3339(unix_ms)` returns UTC text with three fractional digits and a trailing `Z`. `time.parse_rfc3339(text)` accepts explicit offsets and discards submillisecond precision. Both return a result. The supported UTC range runs from the Unix epoch through year 9999. Invalid dates, earlier instants and leap seconds return errors. [RustV clock implementation](../core/time.rv)

[Music catalog](../examples/music_catalog.rv) decodes a typed track, resolves its media URL and writes CSV. [WAV inventory](../examples/wav_inventory.rv) walks a glob and reports channel count, sample rate and frame count. [Standard-library integration](../tests/standard.rv) exercises the modules together against local files and a loopback web server.

## Port priorities from the GitHub survey

A [follow-up survey of mixed-language projects](cargo-survey.md) adds 309 manifests from 13 repositories and traces candidate APIs to their call sites.

The baseline survey covered 227 manifests across 64 repositories classified by GitHub as primarily Rust. The priority counts use 204 manifests across 49 non-fork repositories and count each direct dependency once per repository. Optional and target-specific normal dependencies were included. Dev/build dependency tables, vendored sources and mixed-language repositories outside the primary-Rust filter were excluded.

| Area | Repositories declaring the crate |
| --- | --- |
| Data | serde_json 35, serde 32, csv 7, quick-xml 3, xml-rs 1 |
| Concurrency and network | tokio 24, reqwest 23, futures 10, rayon 8, url 8, threadpool 1 |
| Diagnostics | log 20, anyhow 15, thiserror 14, tracing 9, error-chain 6 |
| Files and media | hound 5, rodio 3, wav 2, glob 2 |
| Utilities | rand 23, chrono 18, sha2 17, base64 16 |

The music project resolves columns by name when importing Spotify CSV, and Sam ships spoken setup prompts as WAV assets. These workloads give future ports concrete requirements such as flexible CSV column counts and device-independent audio inspection. The inventory example can read Sam's setup prompts directly. [Spotify title extraction](../ports/spotify_titles.rv) ports the header selection and title extraction portion of the importer, including quoted fields, Unicode and variable-width rows. [Music importer](https://github.com/ktheindifferent/music/blob/main/crates/ohm-core/src/lib.rs) · [Sam audio assets](https://github.com/ktheindifferent/Sam/tree/master/www/assets/audio/setup)

## Git, archives and repository datasets

| Module | Operations used by Gitbox |
| --- | --- |
| `git` | `open(path)` opens a local repository. `head(repo)` returns the committed tree in path order. Each entry exposes its repository-relative path, object ID and mode. `bounded_head(repo,limits)` also enforces entry, depth, path and Git tree-object budgets. `blob_size` reads the object header and `blob` returns its bytes. `clone(address,path)` publishes a staged checkout on Linux. `update(repo)` fetches the tracking branch and fast-forwards a clean checkout. `clone_public` and `update_public` use anonymous HTTP(S), with redirects disabled and the expected origin verified on update. `mirror(repo,destination)` pushes all local refs and removes refs unique to the selected backup. |
| `archive` | `create(path)`, `file(writer,name,bytes,mode)`, `link(writer,name,target)` and `finish(writer)` stream GNU tar members through Zstandard. Finish syncs the temporary file, atomically publishes it and syncs the parent directory on Unix. |
| `parquet` | Construct schema fields with `utf8`, `large_utf8`, `int64`, `boolean`, `record` and `large_list`. `write(path,fields,json_rows)` encodes nested Arrow records as compressed Parquet. `required_text_row(path,names)` verifies a single-row file and projects the requested required UTF-8 columns in caller order. |
| `document` | `extract(sdk,extension,bytes)` returns UTF-8 converter output. The full Linux SDK provides Poppler, LibreOffice and Calibre in a read-only runtime. Each invocation receives one input file, bounded private temporary storage, a time limit and isolated network and process namespaces. |
| `lfs` | `sync(sdk,checkout,just_cloned,expected_public_origin)` uses the full SDK’s Git and Git LFS executables for HTTP(S) checkout hydration and clean fast-forward. An expected public origin, when supplied, must match the configured tracking remote. |
| `io` and `process` | `io.prompt_line(prompt)` flushes the prompt and returns an optional input line. `process.read_text(program,args,limit)` runs a named executable and bounds its output. `process.shell_text(sdk,script,limit)` uses the bundled shell on full Linux installations. |
| `http` and `url` | `http.get(address,headers,byte_limit)` returns status and UTF-8 body with redirects disabled. `header` and `link` inspect response headers. `url.scoped(base,current,target)` resolves a continuation within the configured HTTP(S) origin and path. |
| `http` | `get_public_bytes(address,accept,byte_limit,timeout_ms)` returns `result<bytes>` for an anonymous HTTP(S) GET. It follows up to 50 redirects across hosts. An HTTPS starting URL requires HTTPS throughout. Each request sends the supplied Accept value. One timeout covers the redirect chain and final body. HTTP errors, credential-bearing addresses and oversized responses return an error. |
| `fs` and `env` | `fs.read_bounded`, `read_regular_bounded`, `digest`, `replace_text`, `lock`, `create_text`, `create_dirs`, `checked_join`, `join`, `parent`, `exists` and `display` operate on native paths. `env.get` reads text, `env.path` reads native path values and `env.os` returns the target OS. |

Git object access, archive I/O, Parquet operations and document conversion run on blocking workers. The underlying crates compile during SDK construction. See the [Gitbox port](gitbox.md) for a multi-file application using these interfaces.

`git.fetch_update(repo)` fetches the tracking branch and returns a `git.FetchedUpdate`. `git.fetch_update_at(repo, address)` also verifies the origin before using selected SSH credentials. The public and credential-scoped variants are `fetch_update_public(repo, address)` and `fetch_update_https(repo, address, pair)`. When the result’s `status` is `behind`, call `git.apply_update(fetched)` to fast-forward. The SDK verifies the branch, both commit IDs and worktree state again before applying the update. Gitbox uses these steps to report fetch and fast-forward progress separately.

The full Linux SDK exposes `lfs.checkout_step(sdk, checkout, phase, expected)`, `checkout_step_https(sdk, checkout, phase, expected, pair)` and `checkout_step_ssh(sdk, checkout, phase, expected)`. Use `check` for preflight and `fetch` to obtain the checkout status. If the result begins with `behind `, pass that complete value back as the next phase to fast-forward the inspected branch and commit. Use `pull` to hydrate LFS objects. The SSH operation requires the selected account’s exact clone URL and trusted host key. [Gitbox transport and fixture](gitbox.md#bundled-engines)

On Unix, `archive.create_with_mode(path, mode)`, `parquet.write_with_mode(path, fields, rows, mode)` and `fs.replace_text_with_mode(path, text, mode)` apply the requested permission bits at file creation, subject to the process umask. Each accepts a mode between `0o000` and `0o777`. The original operations request `0o600`. Gitbox requests `0o666` for shareable exports. On Linux, `fs.lock_dir(path)` takes an exclusive advisory lock on an existing directory and releases it when the handle drops.

## SDK-owned Linux services

| Module | Operations and behavior |
| --- | --- |
| `service` | `install(name, entry, args, first, interval)` schedules this executable with the supplied argument list. `install_on_login(name, entry, args, first, interval, login_args)` also registers the executable and its login arguments with the user's XDG desktop. `remove` unregisters the installed entry. Delays are seconds. The application's worker entry calls `serve(name)`. `status(name)`, `start(name, entry)` and `remove(name)` manage the private timer. |
| `vault` | `set(directory, name, value)`, `get(directory, name)`, `names(directory)` and `delete(directory, name)` access an authenticated local vault. `merge(directory, entries)` writes a map of names to secrets atomically and returns the number of newly added names. Missing names return an option from `get` and false from `delete`. |
| `io`, `process` | `secret_line(prompt)` reads a bounded line with terminal echo disabled. `start_self(args)` starts the current executable. `start_program(path, args)` streams a specified executable with the same API. Invalid UTF-8 and embedded NULs in a display line become U+FFFD. Read merged stdout and stderr with `next_line(job)` through EOF, then collect its exit status with `finish(job)`. Each line retains at most 64 KiB plus a truncation marker. |
| `desktop` | `virtual(sdk, form, new_directory)` opens a private display server. `open(sdk, form, framebuffer, keyboard, pointer)` uses a dedicated Linux framebuffer. `snapshot(sdk, form, output)` writes a PNG. `next(session)` returns an action as JSON or EOF. `update(session, kind, first, second)` updates a log line, keyed table row, folder chooser or completion status. |
| `http` | `get_retry(address, headers, byte_limit)` permits three retries for connection failures, timeouts, interrupted bodies and selected transient HTTP statuses. It honors numeric Retry-After and rate-limit reset waits of up to 30 seconds per retry. A longer or unrecognized wait returns the response for the caller to handle. |
| `http` | `get_retry_all(address, headers, byte_limit, retries, delay_seconds, timeout_seconds)` retries transport failures and HTTP errors (status 400 or higher). Each attempt has its own timeout. For 408, 429, 500, 502, 503 and 504, the wait is the greater of the requested delay and the server's numeric or HTTP-date `Retry-After`. The server can extend the wait by specifying up to six hours. Other failures use the requested delay. Setting `retries` to zero makes a single attempt. HTTP errors return their status and headers with an empty body. Successful responses enforce the byte limit and UTF-8 decoding. |

For authenticated HTTPS Git operations, create a scoped handle with `git.https_credentials(origin, username, password)`. Use it with `git.clone_https(address, path, credentials)`, `git.update_https(repo, address, credentials)` or `lfs.sync_https(sdk, path, cloned, address, credentials)`. Each operation checks the remote against the credential origin.

A desktop form is JSON with a title, two column labels, text fields with initial values, checkboxes, and action buttons. The RustV Gitbox source defines the form and handles its actions. [Gitbox desktop](../ports/gitbox/desktop.rv)

## Streaming protocols and local Git reads

`io.read_line()` returns `result<option<text>>`. It waits for a complete UTF-8 stdin line, and returns `none()` at EOF. `io.write_line(text)` writes a line and flushes stdout. Gitbox uses separate reader and dispatcher tasks so notifications can travel while a request is running. Its JSON-RPC reader uses `task.signals()` with `task.mark`, `task.marked`, and `task.take_mark` to track cancellations by request ID. `json.value(record)` turns a serializable record into a JSON value. Use `let row: Row = json.from_value(value)?;` to deserialize an existing JSON value directly into a typed record. A mismatched shape returns an error. `json.keys(value)` returns the keys of an object, and `json.with_field(object, key, value)` returns an updated object. [Protocol implementation](../ports/gitbox/mcp_protocol.rv)

`git.status_report(checkout, byte_limit)` returns the branch description and bounded status entries. Each entry carries a two-column status code, its path, and an optional previous path for a rename. Paths with invalid UTF-8 are represented by `none()` so callers can count and omit them. The full Linux SDK also provides `git.history_paths`, `git.history_commits`, `git.changed_paths`, `git.show_commit`, `git.show_file`, `git.blame_file`, `git.pickaxe`, `git.diff_paths`, and `git.diff_patch`. These operations accept the SDK path and checkout as their first two arguments. They use the SDK Git executable in a read-only filesystem view of the repository with a 20-second deadline and a 96 KiB output limit. Results carry a truncation flag. Gitbox filters enumerated paths against collection policy before requesting patches or commit history. [Git queries](../stdlib/modules/git_history.rs) · [Gitbox tool implementations](../ports/gitbox/mcp_git_tools.rv)


`git.numstat_history(sdk, checkout, revision, paths, limit)` reads complete NUL-delimited commit and line-change records for the selected file histories, with a 768 KiB output bound. `git.path_commits`, `git.commit_files`, and `git.files_between` provide commit IDs and filenames for history or revision comparisons. Gitbox combines these read operations to compute contributor counts, co-change ratios, and test-file suggestions. [Ownership and test recommendations](../ports/gitbox/mcp_ownership.rv)

For a projection onto a fixed number of dimensions, `encoding.sha1_bucket(text, dimensions)` reads the first two digest bytes as an unsigned big-endian integer and reduces it modulo the dimension count. `text.char_windows(text, width, limit)` returns at most `limit` overlapping windows of `width` Unicode scalar values. Gitbox builds its lexical and semantic ranking algorithms from these primitives in RustV. [Ranking implementation](../ports/gitbox/mcp_ranking.rv)
