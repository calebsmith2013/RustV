# API types and fields

Find a type from a [call signature](api.md#read-a-signature) to see how to create, inspect or pass the value. A field written `int count` is read as `value.count`. A handle gives access to a resource through its module’s functions. Copies of a handle can share a cursor, queue or close operation.

Letters such as `T` and `U` are placeholders. In `list<text>` the element type is `text`. In `fn(int) -> text` the argument is an integer and the callback returns text. See the [language guide](language.md) for declarations, record syntax and pattern matching.

## Values and control flow

### `unit`

The single value `()` marks completion without data. A fallible write often returns `result<unit>`. Return `ok(())` once all required writes succeed.

### `bool`

A condition with values `true` and `false`. Use `!` to negate it, `&&` to require both conditions and `||` to accept either. Both operators short-circuit.

### `int`

An unsigned 64-bit integer from 0 through 18,446,744,073,709,551,615. Counts, byte offsets and list indices use this type. For calculations near the limits, use `math.checked_add` or `math.checked_mul` and handle `none()`.

### `i64`

A signed 64-bit integer. Use a suffix such as `-4i64` for negative coordinates or offsets. `to_i64` can fail for a large unsigned value. Use `i64_text` to display a signed value.

### `u8`

An unsigned 8-bit integer from 0 through 255. Use a suffix such as `42u8` or check the range with [`to_u8`](api/core.md#convert-fixed-width-integers).

### `i8`

A signed 8-bit integer from −128 through 127. Use a suffix such as `-4i8` or check the range with [`to_i8`](api/core.md#convert-fixed-width-integers).

### `u16`

An unsigned 16-bit integer from 0 through 65,535. Use a suffix such as `42u16` or check the range with [`to_u16`](api/core.md#convert-fixed-width-integers).

### `i16`

A signed 16-bit integer from −32,768 through 32,767. Use a suffix such as `-4i16` or check the range with [`to_i16`](api/core.md#convert-fixed-width-integers).

### `u32`

An unsigned 32-bit integer from 0 through 4,294,967,295. Use a suffix such as `42u32` or check the range with [`to_u32`](api/core.md#convert-fixed-width-integers).

### `i32`

A signed 32-bit integer from −2,147,483,648 through 2,147,483,647. Use a suffix such as `-4i32` or check the range with [`to_i32`](api/core.md#convert-fixed-width-integers).

### `f32`

A single-precision floating-point value, used for movement, geometry and audio. Write a decimal literal such as `0.25`. Use `math.widen` before a calculation that expects `f64`.

### `f64`

A double-precision floating-point value, used for statistics, decimal formatting and color conversion. Write `0.25f64` and pass the result to `text.fixed` for a chosen number of decimal places.

### `text`

An immutable UTF-8 string value. Reassign a mutable binding or use `text_append` to update it. Byte ranges must fall on UTF-8 boundaries. Use `text.char_count` for scalar counts and `text.byte_len` for storage length.

### `bytes`

A sequence of octets. A mutable binding supports indexed writes and `byte_replace`. Earlier copies keep their contents. A literal such as `b"OK"` holds UTF-8 bytes and `hex"00ff"` holds two arbitrary octets. Check `bytes.valid_utf8` before treating binary content as text, or opt into replacement with `bytes.utf8_lossy`.

### `path`

A native filesystem name. Construct one with `path("data.csv")` or read one from `args()`. Keep this value for file operations, since `fs.display` can replace non-Unicode parts of the name.

### `box`

A `box<T>` stores one `T` separately so a recursive record or enum can have a fixed size. [`box(value)` and `unbox(link)`](api/core.md#store-one-recursive-child) create and read boxes. Copies share immutable storage.

### `option`

A value that can be present or absent. Match `some(value)` to read a `T` from `option<T>`. Use `none()` for absence and `option_ok_or` to turn missing data into a failure. The [option guide](api/option.md) shows how to transform a present value or compute a fallback only when needed.

### `result`

An operation’s success or failure. `result<T>` has a text error, and `result<T, E>` names another error type. Handle both `ok(value)` and `err(problem)`, or use `?` in a function with compatible errors. See the [result guide](api/result.md) for chaining operations and recovering from an error.

### `fn`

A callback signature in the reference. For `fn(T) -> U`, pass a function
that takes a `T` and returns a `U`. Many calls, such as `seq.map`, also
accept an [inline callback](language.md#inline-callbacks). The spelling
`mut fn(T) -> U` means that the callback can update a captured mutable
binding between calls. See [mutable callbacks](language.md#mutable-callbacks).

### `Future`

An asynchronous Rust result from an imported crate or SDK package. `await_rust` yields the eventual value. A future that resolves to a result still needs error handling after the await.

## Collections and views

### `array`

An [inline fixed-size sequence](language.md#fixed-size-arrays). In `array<T, N>`, `T` denotes the element type and `N` denotes the compile-time length. For example, `array[1u8, 2u8]` has type `array<u8, 2>`.

### `list`

An ordered sequence with one element type and zero-based indices. Build an empty `list<int>()` or use a literal such as `[2, 4]`. Use `list_get` for a checked read and `push` to append to a mutable list.

### `map`

A key-ordered collection with a single value per key. Start with `map<text, int>()`. Use `map_get` for optional lookups and `map_set` when the previous value matters. Keys need a total order.

### `set`

A collection of distinct values kept in sorted order. Start with `set<text>()` or deduplicate a list with `set_from`. `set_insert` reports whether the set changed.

### `map_key_view`

A snapshot returned by `map_iter_keys`. It retains the map’s key and value types, and a loop yields keys in order. For a separate list use `map_keys`.

### `map_value_view`

The values of a map snapshot in key order. Iterate the result of `map_iter_values` directly or use `map_values` for an indexable list.

### `storage.Save`

A [versioned save](api/storage.md#upgrade-a-save). Use the version to select a decoder for the JSON text.

`int version` · `text data`

### `seq.Partition`

Two lists from a [single pass](api/seq.md#split-a-team-and-pair-the-players) in input order.

`list<T> matched` · `list<T> rest`

### `collections.Stack`

A [last-in, first-out stack](api/collections.md#save-and-restore-a-stack). The last item is on top.

`list<T> items`

### `collections.MultiMap`

An [ordered multimap](api/collections.md#keep-several-values-per-key). Keys need a total order. Each list follows insertion order.

`map<K, list<V>> groups`

### `graph.Graph`

An [unweighted graph](api/graph.md). Each ordered key maps to a set of outgoing neighbors.

`map<K, set<K>> links`

### `graph.Routes`

A [breadth-first search](api/graph.md#reuse-a-shortest-path-search) from one starting node. Distances count edges.

`K start` · `list<K> order` · `map<K, K> previous` · `map<K, int> distances`

### `ranges.Span`

A [half-open interval](api/ranges.md#describe-a-span) of unsigned positions. It includes the start and excludes the end. A span is empty when its end is at or before its start.

`int start` · `int end`

### `ranges.Band`

A [region of constant coverage](api/ranges.md#measure-simultaneous-use). The count tells how many input spans include each position in the region.

`int start` · `int end` · `int count`

### `ranges.Index`

An [index over a sparse selection](api/ranges.md#index-a-sparse-selection). Build it with `ranges.index`. Each offset counts selected positions before the matching normalized span.

`list<ranges.Span> spans` · `list<int> offsets`

### `collections.Ring`

A [bounded sequence](api/collections.md#keep-the-newest-samples). The oldest item is at `head`. Unoccupied slots hold `none()`. Use `ring_values` for chronological order.

`int capacity` · `int head` · `int count` · `list<option<T>> slots`

### `collections.BitSet`

[Packed flags](api/collections.md#pack-flags-into-words) in groups of 64. The final word can contain unused high bits.

`int size` · `list<int> words`

### `collections.HashMap`

A [hash table](api/collections.md#keep-keys-in-insertion-order) with insertion-ordered rows. Use `hash_entries` to read live pairs. The bucket and link indices are process-local.

`int count` · `list<int> heads` · `list<int> links` · `list<option<(K, V)>> rows`

### `collections.HashSet`

A [set of hashable values](api/collections.md#combine-hash-sets). Its backing map stores one unit value for each live key.

`collections.HashMap<K, unit> entries`

### `collections.Deque`

A [double-ended queue](api/collections.md). The front half is stored in
reverse order. Use `collections.values` to read everything in order.

`list<T> left` · `list<T> right`

### `collections.Popped`

The item taken from one end and the remaining deque.

`T value` · [`collections.Deque<T> rest`](#collectionsdeque)

### `collections.PriorityQueue`

A [queue ordered by priority](api/collections.md#keep-equal-priorities-in-arrival-order).
Each group keeps its items in arrival order.

`map<int, collections.Deque<T>> groups`

### `collections.Job`

The next job and all remaining work after taking it from the queue.

`int priority` · `T value` · [`collections.PriorityQueue<T> rest`](#collectionspriorityqueue)

### `numeric.Complex`

A [complex number](api/numeric.md#calculate-with-complex-numbers) in rectangular coordinates. Both components use double precision.

`f64 real` · `f64 imag`

### `numeric.Polynomial`

A [polynomial](api/numeric.md#work-with-polynomials) with the constant term first. `numeric.polynomial` removes trailing zeros.

`list<f64> coefficients`

### `numeric.Integral`

An [adaptive integration result](api/numeric.md#integrate-a-function). The absolute error is an estimate based on the sampled function.

`f64 value` · `f64 error` · `int evaluations`

### `matrix.Matrix`

A [rectangular matrix](api/matrix.md) of finite numbers in row-major order. The first value of row `i` is `data[i * columns]`. Use `matrix.from_rows` to check the shape and entries.

`int rows` · `int columns` · `list<f64> data`

### `matrix.LU`

A [factorization](api/matrix.md#solve-for-unknowns) with row pivoting. For each permuted row `i`, `permutation[i]` gives the original row. The diagonal and upper triangle store U. The strict lower triangle stores the entries below the implicit unit diagonal of L. An odd number of row exchanges sets `odd`.

`matrix.Matrix combined` · `list<int> permutation` · `bool odd`

### `grid.Cell`

A column and row in a [grid](api/grid.md). Coordinates start at zero in
the upper left. Moving right increases `x` and moving down increases `y`.

`int x` · `int y`

### `grid.Grid`

A [rectangular grid](api/grid.md) of values of type `T`. The list holds
the first row, then the second and so on. Start with `grid.from_rows`
or `grid.filled` to check the dimensions.

`int width` · `int height` · `list<T> cells`

### `grid.Routes`

The [shortest distances to one destination](api/grid.md#find-a-path-around-walls).
Use `grid.routes_for` for a grid of values or `grid.routes_to` for a grid of walls.

[`grid.Cell goal`](#gridcell) · [`grid.Grid<int> distances`](#gridgrid)

### `music.Step`

One [note, chord or rest](api/music.md#follow-a-score). The list holds
the keys that start together. An empty list is a rest. The second
field counts the beats until the next step.

`list<int> keys` · `int beats`

### `pcm.Bin`

One complex value in a [Fourier transform](api/pcm.md#recover-the-original-samples).

`f64 real` · `f64 imaginary`

### `unicode.Graphemes`

A [view of extended grapheme clusters](api/unicode.md#walk-visible-characters). Each pass yields text one cluster at a time. The indexed loop gives the cluster number.

### `history.Timeline`

A [bounded undo history](api/history.md) for a value of type `T`. The next
step in either direction is at the end of its list. The limit counts
saved states in addition to the current value.

`list<T> past` · `T current` · `list<T> future` · `int limit`

### `iter.Iter`

A [lazy source](api/iter.md) of values of type `T`. A step produces either an item and a new source, or `none()`. Copies can be traversed independently.

`fn() -> option<(T, iter.Iter<T>)> next`

### `iter.Mapper`

An [owned function](language.md#function-values) of type `fn(T) -> U`. A lazy transform keeps this function between steps.

### `iter.Reducer`

An owned function of type `fn(A, T) -> A`. A [running calculation](api/iter.md#accumulate-results) combines the previous state with one item.

### `editing.Line`

The contents of a [single-line field](api/editing.md) and its selection. The anchor stays in place when the caret extends the selection.

`text value` · `int anchor` · `int caret`

### `editing.Motion`

A movement for [`editing.navigate`](api/editing.md#move-by-words-and-extend-a-selection). Choose `Start`, `End`, `Left`, `Right`, `WordLeft` or `WordRight`. For example, `editing.Motion::End` moves to the end of the field.

### `resample.Filter`

Choose `Nearest`, `Linear`, `Cubic` or `Lanczos3` to [sample a signal](api/resample.md). For example, `resample.Filter::Cubic` uses Catmull–Rom interpolation.

### `resample.Window`

The input interval for one output index, returned by [resample.window](api/resample.md#reuse-an-axis-across-channels). The first sample position can lie outside the input.

`int extent` · `int count` · `f64 center` · `f64 first` · `f64 step` · [`resample.Filter filter`](#resamplefilter)

### `resample.Tap`

An input index and its unnormalized contribution to an output sample. [resample.tap](api/resample.md#reuse-an-axis-across-channels) clamps the index to the nearest edge.

`int index` · `f64 weight`

### `text.TrimmedLines`

A reusable [line view](api/text.md#lay-out-a-dialogue-box) that trims Unicode whitespace and skips blank lines as you iterate.

### `text.Builder`

A [reusable output buffer](api/text.md#reuse-a-text-builder) for UTF-8 text. Updates preserve prior snapshots. A builder that owns its buffer exclusively can reuse reserved space.

### `text.View`

An immutable [UTF-8 range](api/text.md#share-a-slice-of-text) with shared backing storage. Views compare by their selected text. Subview offsets count from the start of the current view.

### `text.Lines`

A reusable, lazy view from `text.iter_lines`. A loop yields text without LF or CRLF terminators. An empty input has no lines, and a trailing newline adds no final empty item.

### `text.Split`

A view over the exact separator matches selected by `text.iter_split`. Adjacent, leading and trailing separators can yield empty pieces. Each loop begins at the start.

### `text.SplitPair`

The two pieces of text returned by `text.rsplit_once` or [`text.split_at_char`](api/text.md#edit-a-name-at-a-cursor). A split at a separator omits the separator. A split at a cursor keeps every scalar. Check for `some(pair)` before reading either field.

`text first` · `text second`

### `text.Codepoints`

A reusable view from `text.iter_codepoints`. Each loop starts at the first
Unicode scalar of the original string. Two loop variables give the zero-based
scalar index and its integer value. Editing the source after creating a view
does not change the view.

### `text.Lowercase`

A reusable view from `text.iter_lowercase`. Each loop yields integer code
points in the lowercase mapping of each input scalar. The index counts
output scalars, including expansions.

### `text.Uppercase`

A reusable view from `text.iter_uppercase`. Each loop yields integer code
points in the uppercase mapping of each input scalar. The letter `ß` yields
two successive values of 83.

### `text.Words`

A reusable view created by `text.iter_words`. It yields nonempty runs separated by Unicode whitespace, so a whitespace-only string produces no words.

### `binary.Reader`

A [bounded region of a byte buffer](api/binary.md#limit-a-nested-record). The next byte is at `offset` and `end` is exclusive. Both count from the start of the original buffer, even in nested sections.

`bytes data` · `int offset` · `int end`

### `binary.Read`

A [decoded value](api/binary.md#read-a-packet) and a reader for the next field. For `binary.Read<int>`, `value` holds the integer and `rest.offset` points past it.

`T value` · `binary.Reader rest`

### `binary.Error`

The absolute byte position and a [short error code](api/binary.md#locate-a-malformed-value). A `short` error points to the first missing byte.

`int offset` · `text code`

### `binary.Layout`

A [fixed representation](api/binary.md#describe-a-fixed-record) of a value of type `T`. A layout owns the loader and store function used to convert the value.

`int width` · `fn(binary.Reader) -> result<binary.Read<T>, binary.Error> load` · `fn(T) -> result<bytes, binary.Error> store`

### `binary.Mapping`

A [pair of conversions](api/binary.md#describe-a-fixed-record) between the original field type and an application type.

`fn(A) -> B unpack` · `fn(B) -> A pack`

### `binary.Pending`

[Stream state](api/binary.md#feed-chunks-to-a-decoder) between input chunks. `offset` is absolute and `filled` counts the payload bytes already received.

`int offset` · `int shift` · `int size` · `int filled` · `list<bytes> parts` · `option<binary.Error> error`

### `binary.Decoder`

An [incremental reader](api/binary.md#feed-chunks-to-a-decoder) for fixed records or length-prefixed frames. `items` holds only the values completed by the latest call to `feed`.

`int width` · `int limit` · `fn(binary.Reader) -> result<binary.Read<T>, binary.Error> load` · `binary.Pending pending` · `list<T> items`

### `bytes.Chunks`

A view over nonoverlapping pieces of a byte buffer. `bytes.chunks` includes a short final piece and `bytes.chunks_exact` discards it. Choose a positive chunk size.

### `bytes.Lines`

A bounded view from `bytes.iter_first_lines` or `bytes.iter_line_range`. Each iteration yields byte strings, allowing inspection of a file that may contain invalid UTF-8.

### `bytes.Windows`

A view of overlapping slices with a fixed positive width. A loop over `bytes.windows` advances one byte at a time and yields only complete windows.

### `bytes.SplitPair`

The two buffers returned by [splitting around a marker](api/bytes.md#split-a-binary-record).
Neither side contains the matched separator. Either side can be empty.

`bytes first` · `bytes second`

### `bytes.AsciiRuns`

The result of `bytes.ascii_runs`. The total includes all qualifying runs, even when the preview list reaches its limit. Use the total to decide whether to request more entries.

`int total` · [`list<bytes.AsciiRun> entries`](#bytesasciirun)

### `bytes.AsciiRun`

One entry in `bytes.AsciiRuns`. Offset and length count bytes in the original buffer, while the text is a bounded preview. A UTF-16 run can span twice as many bytes as characters.

`int offset` · `int length` · `text text`

## Errors, tasks and random numbers

### `error.Error`

A failure with a message, optional code and location, and an optional chain of causes. Start with `error.new` or `error.capture`. Add an outer layer with [`error.trace`](api/error.md#follow-an-error-through-a-program) and use `error.report` to display the chain.

### `error.Location`

A source name and one-based coordinates. `error.here()` uses the RustV filename and counts Unicode scalars for the column. `error.position` also accepts zero for an unknown line or column.

`text source` · `int line` · `int column`

### `task.Channel`

The two endpoints of a bounded queue. Use `task.channel` for text or `task.channel_of` for `task.Channel<T>`. Keeping the whole channel alive also keeps a sender alive. Use `task.close` to finish even when copies are still in scope.

[`task.Sender<T> sender`](#tasksender) · [`task.Receiver<T> receiver`](#taskreceiver)

### `task.Sender`

An endpoint that enqueues messages of type `T` with `task.send`. Copies write to the same queue. A send waits for capacity and can fail when the queue closes. A bare `task.Sender` sends text.

### `task.Receiver`

A shared read endpoint for `task.receive` and `task.receive_timeout`. Each message is consumed once across all copies. A closed, drained queue has no next item. A bare `task.Receiver` receives text.

### `task.Selected`

One message returned by `task.select`. The index refers to the position of the receiver in the original list, starting at zero.

`int index` · `T value`

### `task.Cancellation`

A shared stop signal created with `task.cancellation` or `task.child`. A call to `task.cancel` wakes all current waiters and stays visible to future callers. A child observes its ancestors. Cancelling the child leaves the parent and siblings running.

### `task.Group`

A collection of submitted jobs with a common result type. `task.next` yields completed jobs as they finish. A group can be empty even when you intend to submit more work later.

### `task.Pool`

A fixed number of [worker tasks](api/task.md#reuse-a-worker-pool) on the native runtime. All copies submit to the same bounded queue. Calling `task.close_pool` affects every copy.

### `task.Scope`

An admission handle passed to the body of `task.scope`. Submit children with `task.fork`. A scope collects results of one type `T` in submission order. Keep the handle inside the body that owns it.

### `task.Signals`

A shared set of text flags created by `task.signals`. `task.marked` inspects a flag and `task.take_mark` consumes it. Duplicate marks for a name coalesce.

### `task.Cache`

A shared, capacity-bounded store from text keys to values of one type. `task.cache_get` refreshes the key’s position in the eviction order. Use `task.cache_peek` to read without touching it.

### `task.Slot`

A shared, versioned location for a single optional value. Read it with `task.slot_read`, then use the observed revision when calling `task.slot_publish` to detect competing writes.

### `task.ReadSlot`

A snapshot of a `task.Slot` at a particular revision. The value is absent initially. Keep the revision with the value when preparing an update.

`int revision` · `option<T> value`

### `test.Counterexample`

A [failed generated case](api/test.md#reduce-a-counterexample). Use `trial` to regenerate `original`. The `reason` belongs to the final reduced `value`. The attempt count excludes the initial check.

`int seed` · `int index` · `int trial` · `T original` · `T value` · `text reason` · `int attempts`

### `random.Generator`

A seeded stream produced by `random.hc128`. Use `random.below` for bounded draws. Copies advance the same stream. Recreate it from the same seed to replay a sequence.

## Patterns, syntax and structured documents

### `regex.Pattern`

A compiled Unicode pattern produced by `regex.compile`. Reuse it across many text searches or calls to `regex.find_all`. To search arbitrary bytes, compile a `regex.BytePattern`.

### `regex.BytePattern`

A pattern built with `regex.compile_bytes`. Pass it to `regex.matches_bytes` for a test or `regex.replace_records` for a stream rewrite. Flags are fixed when compiling.

### `regex.Match`

One occurrence in the result of `regex.find_all`. The matched text occupies the half-open range from `start` to `end` in the original UTF-8 buffer. These are byte offsets.

`text text` · `int start` · `int end`

### `syntax.Tree`

A parsed source snapshot retained by `syntax.parse`. Use `syntax.nodes` to select nodes by grammar kind. A successful parse can include incomplete syntax.

### `syntax.Node`

A named piece of a syntax tree. The index identifies this node in preorder and `after` marks the first position beyond its subtree. Lines are one-based. Use `syntax.text` for a bounded source excerpt and `syntax.field` for a named child.

`int index` · `int after` · `int start_line` · `int end_line` · `text kind` · `option<text> field`

### `json.Stream`

An immutable [cursor over JSON records](api/json.md). Read one value with `json.next` or `json.next_record` and keep the returned cursor to advance. A cursor created with `json.buffer` accepts chunks until you call `json.finish`. Positions count bytes from zero and clones share the input.

### `json.Value`

A dynamic JSON value. Start with `json.parse` or convert a typed record using `json.value`. A present JSON null can be distinguished from a missing member by combining `json.get` with `json.is_null`.

### `toml.Document`

A parsed configuration with its formatting retained. Start with `toml.document`. Keep the document returned by each edit and pass the final one to `toml.render` to preserve comments and layout.

### `toml.Query`

A sequence of table keys and array indices used to address part of a document. Parse the path with `toml.query` or build it stepwise with `toml.key` and `toml.index`.

### `xml.Stream`

A shared XML event cursor over a buffered file. Open it with `xml.open`. Copies advance the same cursor, so use one loop to collect all events in order.

### `xml.Item`

One event from `xml.next`. Kinds `start`, `end` and `empty` carry a tag name. The other kinds carry text, CDATA or reference content. End of input is represented by an absent item.

`text kind` · `text value`

## Tables and measurements

### `csv.Dialect`

Delimiters, quoting and record boundaries for a byte-oriented CSV reader or writer. Begin with `csv.dialect` and change fields on a mutable copy before opening a stream. Control characters use byte values such as 9 for a tab.

`int delimiter` · `bool headers` · `bool flexible` · `int quote` · `bool quoting` · `bool double_quote` · `option<int> escape` · `text quote_style` · `option<int> record_end` · `bool crlf`

### `csv.Reader`

A shared UTF-8 record cursor from `csv.open` or `csv.open_flexible`. The first call to `csv.next` reads the first record, even if it contains column names.

### `csv.Input`

A dialect-aware byte reader from `csv.reader` or `csv.indexed`. Use `csv.headers` to inspect names, `csv.read_many` for batches and an index for direct row lookup. Copies share position.

### `csv.Output`

A byte writer opened by `csv.writer`. Write records in the configured dialect with `csv.write` or `csv.write_many`. Use `csv.finish` to flush and publish a staged file.

### `parquet.Field`

One column definition in a Parquet schema. Use `parquet.utf8`, `parquet.int64` or `parquet.boolean` for simple fields. Compose child fields with `parquet.record` and `parquet.large_list`. Field order must agree with the encoded rows.

### `parquet.FileInfo`

The row count, top-level schema and row groups reported by `parquet.inspect`. Use this metadata to choose columns and page sizes before reading the rows. See [Inspect and page through a dataset](api/parquet.md#inspect-and-page-through-a-dataset).

`int rows` · [`list<parquet.Column> columns`](#parquetcolumn) · [`list<parquet.RowGroup> groups`](#parquetrowgroup)

### `parquet.Column`

One field in the file schema. Use `name` when selecting columns for `parquet.read_page`. The Arrow data type is displayed as text. A nullable field can contain a JSON null.

`text name` · `text data_type` · `bool nullable`

### `parquet.RowGroup`

A group of rows in storage order. The group's first row has zero-based index `start`. Use the two sizes to compare compressed and uncompressed storage.

`int start` · `int rows` · `int compressed_bytes` · `int uncompressed_bytes`

### `parquet.Page`

The result of `parquet.read_page`. Each entry in `rows` is one JSON object encoded as text. `total` counts rows in the file. Pass `previous` or `next` back as the offset for another read when present. At the end of the file, `next` is `none()`.

`int offset` · `int total` · `list<text> rows` · `option<int> previous` · `option<int> next`

### `stats.Line`

A [linear fit](api/stats.md#fit-a-trend-line) for `y = intercept + slope * x`. The optional coefficient of determination is absent for a constant response or a model entered without a fit statistic.

`f64 intercept` · `f64 slope` · `option<f64> r_squared`

### `stats.Series`

A running numeric summary. Keep the value returned by `stats.add` after each observation or combine two series using `stats.combine`. The series does not retain the original list.

### `stats.Summary`

A snapshot of a nonempty population. Use `stats.summarize` on a list or unwrap the result of `stats.summary` on a running series. Both variance and standard deviation use the population denominator.

`int count` · `f64 minimum` · `f64 maximum` · `f64 mean` · `f64 variance` · `f64 stddev`

### `stats.Table`

A shared accumulator for selected columns of byte records. `stats.accumulate` updates the table in place. Choose whether to retain values for medians and frequencies when calling `stats.table`.

### `stats.Column`

A summary returned by `stats.describe` in column selection order. Check `kind` and the optional fields before using a statistic. Extremes and modes are raw bytes. Numeric summaries and retained frequencies depend on the data and table settings.

`text kind` · `int count` · `int missing` · `option<int> min_length` · `option<int> max_length` · `option<bytes> minimum` · `option<bytes> maximum` · `option<text> sum` · `option<f64> mean` · `option<f64> variance` · `option<f64> stddev` · `option<f64> median` · `option<bytes> mode` · `option<int> distinct`

### `stats.Frequency`

A raw field value and its occurrence count from `stats.ranked`. Decode the bytes for display only if needed, since distinct byte strings can have identical lossy text.

`bytes value` · `int count`

## Commands and terminal output

### `cli.Argument`

One argument declaration. Create a flag, value option or positional argument with a builder such as `cli.flag`. Builders like `cli.required` return an updated declaration for `cli.command`.

### `cli.Command`

A reusable command specification with a name, version, description, arguments and optional subcommands. Build it up before calling `cli.parse` on a list of paths or `cli.parse_args` on the current invocation.

### `cli.Matches`

The successful result of parsing a command. Read values by their declared names using `cli.get`, `cli.get_int` or `cli.get_path`. Check a selected subcommand with `cli.child`.

### `cli.Diagnostic`

A command-line message, destination and exit status. Help and version requests also return a diagnostic. Use `cli.report` to choose the stream and return the status from `main`.

`text message` · `int status` · `bool stderr`

### `docopt.Matches`

The option and operand values matched against a usage string by `docopt.parse`. Query the appropriate shape with `docopt.flag`, `docopt.count`, `docopt.value` or `docopt.values`.

### `terminal.Colors`

A snapshot of color support for one output stream. Read it with `terminal.stdout_colors` or `terminal.stderr_colors`. Check the available modes before choosing escape sequences or plain text.

`bool basic` · `bool palette` · `bool truecolor`

### `terminal.Size`

Terminal dimensions in character cells from `terminal.size`. Use the column count for wrapping or truncation. Prepare a fallback for output without a terminal.

`int columns` · `int rows`

### `process.CapturedOutput`

The outcome and captured text streams of `process.capture_command`. A child can exit unsuccessfully even when the process call itself succeeds. Check `success` before consuming stdout as a valid result.

`bool success` · `text stdout` · `text stderr`

### `process.Invocation`

A child process with readable output from `process.start_program` or `process.start_self`. Read lines with `process.next_line` and collect the exit result using `process.finish`.

### `process.Duplex`

A child with writable input and readable output. `process.pipe_self` opens the connection. Follow the child’s protocol using `process.pipe_write` and `process.pipe_read`, then call `process.pipe_wait`.

### `desktop.Session`

A shared running desktop form. `desktop.open` and `desktop.virtual` create sessions for different display environments. Read events with `desktop.next` and send revised layouts with `desktop.update`.

## Files, archives and streams

### `archive.Writer`

A temporary compressed tar archive created by `archive.create` or `archive.create_with_mode`. Use the same writer for `archive.file` and `archive.link`, then call `archive.finish` once. Copies share the pending output. Dropping the last unfinished handle discards it.

### `fs.Directory`

A directory listing for a text-based picker from `fs.directory`. The location is canonical, the parent is empty at a root and the children are sorted UTF-8 directory names. Use `fs.entries` to retain native paths.

`text location` · `text parent` · `list<text> children`

### `fs.DirectoryEntry`

An immediate child in the result of `fs.entries`. The kind distinguishes `file`, `directory`, `link` and `other`. Keep the native path when processing names that might not be valid Unicode.

`path path` · `text kind`

### `fs.Digest`

The size in bytes and lowercase SHA-1 digest of a regular file read by `fs.digest`. The function streams the entire file. A file can change after the read.

`int size` · `text sha1`

### `fs.TempDir`

An owned [temporary directory](api/fs.md#own-a-temporary-directory). Copies of the handle share the same lifetime. A path by itself does not keep the directory alive. Use `fs.keep_dir`, `fs.publish_dir` or `fs.discard_dir` to end that ownership explicitly.

`path path`

### `fs.CopyReport`

Counts for a completed [recursive copy](api/fs.md#copy-files-and-trees). Directories exclude the source root and include empty subdirectories. Bytes count file contents.

`int files` · `int directories` · `int bytes`

### `fs.FileStamp`

A snapshot of a regular file’s identity and modification metadata. Only the byte size is public. Keep the whole stamp for `fs.read_stamped`, `fs.stage_text` or `fs.remove_stamped`.

`int size`

### `fs.ScopedFileInfo`

Information about a regular file below a chosen root, returned by `fs.scoped_file_info`. The size counts bytes. The two stamps reflect file metadata and can change even when the bytes stay the same.

`int size` · `text stamp` · `int change_stamp`

### `fs.StagedText`

A prepared text replacement from `fs.stage_text`. Keep the handle until the decision to call `fs.publish_staged`. Dropping the last unpublished handle cleans up the staged file.

### `fs.Lock`

An exclusive lock held by a shared file or directory handle. Keep a copy alive throughout the critical section. Releasing the last handle unlocks the resource and leaves the lock file on disk.

### `fs.Watcher`

A native source of change notifications. Create one with `fs.watcher`, register locations using `fs.watch_paths` and wait using `fs.watch_change` or `fs.watch_next`. Copies share the queue.

### `fs.Change`

An edit from `fs.watch_next`. The kind is `create`, `modify`, `remove`, `rename`, `other` or `rescan`. A rename may include both old and new paths. The paths depend on the platform. For `rescan` the message describes why the listing should be refreshed.

`text kind` · `list<path> paths` · `text message`

### `glob.Paths`

A filesystem traversal opened with `glob.open`. Each `glob.next` consumes one path from the shared cursor. A traversal error is separate from a normal end of results.

### `Mount`

A Linux mount entry from `mounts()`. The IDs describe the hierarchy and the major and minor numbers identify the backing device. `root` is the mounted subtree and `target` is its visible mount point.

`int id` · `int parent` · `path root` · `path target` · `path source` · `text kind` · `int major` · `int minor`

### `Space`

Filesystem statistics from `space()` or `space_with_timeout`. Multiply a block count by `unit` to obtain bytes. `available` is the block count available to an unprivileged process. The three file counts refer to inodes.

`int unit` · `int blocks` · `int free` · `int available` · `int files` · `int files_free` · `int files_available`

### `io.Reader`

A byte stream returned by `io.stdin` or `io.open`. Copies advance the same position. Use `io.read_chunk` for bounded reads. Positioning calls such as `io.seek` require a seekable input.

### `io.TextReader`

A buffered cursor created by `io.open_text_file`. Decode as text with `io.read_remaining`. Keeping a second handle shares the current position.

### `io.Writer`

A destination for bytes. `io.stdout` writes to the process output and `io.stage` creates a pending file. For a staged file, finish with `io.commit` or abandon it with `io.discard`.

### `streams.Reader`

A [byte source](api/streams.md#write-a-custom-reader-and-writer). Implement `read(self, int size) -> result<(bytes, Self)>`. Pass the advanced reader to the next call. An empty chunk marks the end of input.

### `streams.Writer`

A destination accepting complete byte chunks. Implement `write(self, bytes data) -> result<Self>`. The default `flush(self) -> result<Self>` returns the current value.

### `streams.Input`

A reader over a shared file or standard input cursor.

`io.Reader handle`

### `streams.Output`

A writer over a staged file or standard output. Flush sends pending bytes through. Commit a staged file separately.

`io.Writer handle`

### `streams.Memory`

A byte buffer and the index of the next byte.

`bytes data` · `int offset`

### `streams.Sink`

An ordered list of accepted chunks. Use `streams.contents` to get the concatenated bytes.

`list<bytes> parts`

### `streams.BufferedReader`

A reader with bytes already fetched from its source. Read from `offset` within `pending` before fetching the next chunk.

`R source` · `int capacity` · `bytes pending` · `int offset`

### `streams.BufferedWriter`

A writer with a threshold in bytes. The total pending size is `count`.

`W output` · `int capacity` · `list<bytes> parts` · `int count`

### `streams.Transfer`

The states to resume after a [partial copy](api/streams.md#read-a-header-and-copy-the-body), together with the number of bytes copied in that operation.

`R source` · `W output` · `int count`

### `io.LocalListener`

A Unix socket listening for local connections. `io.local_bind` can yield no listener if one already exists. Use `io.local_accept` for new connections. The final handle removes its socket on drop.

### `io.LocalStream`

A connected Unix socket from `io.local_connect` or `io.local_accept`. Use `io.local_read_line` and `io.local_write_line` for a line-oriented protocol, with a timeout chosen through `io.local_timeout`.

## Hashes, identifiers and requests

### `crypto.Sealed`

An AES-256-GCM message returned by `crypto.seal`. Keep both the 12-byte nonce and the ciphertext with its appended 16-byte tag. The associated data is supplied separately when opening the message.

`bytes nonce` · `bytes data`

### `crypto.SigningKey`

An Ed25519 signing key. Copies share the same handle. `crypto.public_key` returns its public verification key.

### `hash.Blake3`

An incremental BLAKE3 state. Keep the result of each `hash.update`, `hash.read` or `hash.mapped` call. Use `hash.digest` for the default bytes, or `hash.output` for an explicit range.

### `hash.Pool`

A set of worker threads for parallel hashing. Create it once with `hash.pool` and reuse it across files with `hash.mapped`. Zero threads selects the default configuration.

### `ids.ObjectId`

A 12-byte BSON identifier created by `ids.object_id` or decoded with `ids.parse_object`. Get the timestamp using `ids.object_ms` and the textual representation with `ids.object_text`.

### `ids.Ulid`

A sortable identifier containing a 48-bit millisecond timestamp and 80 bits of entropy. Convert between text and bytes with `ids.ulid_text` and `ids.ulid_bytes`. Use `ids.ulid_ms` to inspect time.

### `ids.Sequence`

A shared source of monotonically increasing ULIDs. Create it with `ids.sequence` and call `ids.next` for each value. Handle a generation error before using the ID.

### `uuid.Value`

A 16-byte UUID. Produce one using a version-specific constructor or `uuid.parse`, then choose a representation such as `uuid.hyphenated` or `uuid.bytes`. `uuid.version` and `uuid.variant` inspect the encoded format.

### `uuid.Timestamp`

The optional time information returned by `uuid.timestamp`. Seconds use the Unix epoch. Nanoseconds give the fraction of the second. For a whole millisecond value, use `uuid.unix_ms`.

`int seconds` · `int nanos`

### `url.Ip`

A numeric address from [`url.ip`](api/url.md#read-a-numeric-address). The fields are `text text` for the canonical spelling, `int version` for 4 or 6 and `bytes octets` for the 4 or 16 bytes in network order.

### `url.Value`

An address parsed with `url.parse`. Keep the value to resolve relative links with `url.resolve` or inspect its host with `url.host`. Use `url.text` for the serialized address.

### `net.Listener`

A TCP listening socket opened by `net.tcp_listen`. Accept raw TCP or plain WebSocket connections with `net.tcp_accept` or `net.ws_accept`.

`text address` · `int port`

### `net.Connection`

One TCP stream. The address is the local end of the stream. The peer is the remote address. Each includes a port.

`text address` · `text peer`

### `net.DatagramSocket`

A UDP endpoint returned by `net.udp_bind`. Share copies between tasks to send and receive through one port.

`text address` · `int port`

### `net.Datagram`

One UDP packet. Send a reply to `peer` with `net.udp_send`.

`text peer` · `bytes data`

### `net.WebSocket`

A shared WebSocket endpoint from `net.ws_connect` or `net.ws_accept`. It preserves message boundaries and allows a read and write to progress concurrently.

### `net.Message`

One WebSocket message. For `"text"` use `text`, for `"binary"` use `data` and for `"close"` use `code` and the optional reason in `text`. Unused text and byte fields are empty. A code of zero means no close status was provided.

`text kind` · `text text` · `bytes data` · `int code`

### `http.Client`

A shared native connection pool with a limit on concurrent requests and a request timeout. Construct one with [http.client](api/http.md#reuse-a-client) and reuse it across tasks.

### `http.Call`

A reusable outgoing request created with `http.request`. Changing a header, a query parameter or the body returns a new call. Pass it to `http.send` or `http.open`.

### `http.Stream`

A shared response from `http.open`. The optional length is the expected body size in bytes. Each read advances the same cursor. Finish reading or call `http.close` to release the slot.

`int status` · `option<int> length`

### `http.Response`

A bounded text response from `http.send`, `http.get` or its retry variants. Check the HTTP status even when the call succeeded. Use `http.header` for individual header values and `http.link` for a related URL.

`int status` · `text body`

### `http.Listener`

A bound socket returned by `http.listen`. Use port zero to let the system choose a free port, then read `address` to tell a client where to connect. Pass the listener to `http.serve` with a request handler.

`text address`

### `http.Request`

One incoming HTTP request. A request for `/hello?name=Sam` has the path `/hello` and the query `name=Sam`. Read the body as bytes and use `http.request_header` for individual headers. See the [local server example](api/http.md#serve-a-local-route).

`text method` · `text path` · `text query` · `bytes body`

### `http.Reply`

The outgoing message a request handler returns to `http.serve`. Use `http.plain` for text, `http.reply` for bytes or `http.redirect` to send the client elsewhere. To add a header, return the updated message from `http.with_header`.

## Precompiled packages

### `windows_metrics.Performance`

[Windows performance counters](api/windows_metrics.md) share one sampling
interval. Read `option<f64> cpu_percent`, `option<f64> queue_length`,
`option<f64> available_mb`, `option<f64> pages_per_second`,
`option<f64> reads_per_second`, `option<f64> writes_per_second`
and `option<f64> seconds_per_transfer` independently.

### `pressure_metrics.Pressure`

[Pressure stall records](api/pressure_metrics.md) in the kernel's text format.
Read `option<text> cpu`, `option<text> memory` and `option<text> io`
independently. An absent file provides no measurement.

### `pressure_metrics.Group`

The verified process group has `pressure_metrics.Pressure pressure` and
`bool non_root`. The latter distinguishes a membership path below the
visible root. Read `option<text> memory_current`, `option<text> memory_max`,
`option<text> cpu_max` and `option<text> cpu_stat` for the available
cgroup v2 controller files.

### `volume_metrics.Listing`

A [local volume listing](api/volume_metrics.md) has `list<volume_metrics.Volume> volumes`
and `bool filtered`. A filtered result omits at least one table entry.

### `volume_metrics.Volume`

Pass `path root` directly to a space query. Display `option<text> filesystem`
when the platform supplies it. A path need not be valid UTF-8.

### `directory_reader.Reader`

An opaque [directory cursor](api/directory_reader.md). Copies share a position.

### `directory_reader.Batch`

A batch holds `list<directory_reader.Entry> entries`, the number of failed
observations in `int skipped`, and `bool finished` indicating end of directory.

### `directory_reader.Entry`

An entry has a native `path path`, `text kind` (`file`, `directory`, `symlink`
or `other`), `int size` in bytes and `option<int> age_seconds` since modification.
An unavailable or future modification time has no age.

### `directory_reader.Paths`

A path batch holds `list<path> paths`, `int skipped` and `bool finished`.
Each path includes the supplied directory. No file metadata is queried.

### `directory_reader.Sample`

A regular file read returns `bytes data` and `option<int> age_seconds`
observed on the open file in whole seconds.

### `file_metadata.Entry`

A [file entry](api/file_metadata.md) has `text kind`, `int size`,
`option<text> modified_at` and `option<int> age_seconds`. A final symlink
reports its own metadata. The age is absent for future timestamps.

### `clock_metrics.Discipline`

A [Linux clock observation](api/clock_metrics.md) has `int state`,
`int status_flags` and `bool synchronized`. A reported fault preserves
the kernel state and flags.

### `host_metrics.Memory`

A [physical memory sample](api/host_metrics.md) in bytes. Read `int total` and `int available` for RAM. The fields `option<int> swap_total` and `option<int> swap_available` are absent when the system has no reliable measurement.

### `host_metrics.Topology`

A [processor summary](api/host_metrics.md) with `option<text> model`,
`option<int> physical_cores` and `option<int> logical_processors`.
A missing value leaves the other fields available.

### `host_metrics.Ticks`

Cumulative CPU counters. Compare two samples of `int total` and `int idle` from the same machine. The optional counters `option<int> iowait` and `option<int> steal` depend on the operating system.

### `host_metrics.Load`

The load averages over the past one, five and fifteen minutes are `f64 one`, `f64 five` and `f64 fifteen`.

### `sqlite.Snapshot`

A [read-only query result](api/sqlite.md) and the header values read in the same transaction. Check `int application_id` and `int user_version` before interpreting `list<json.Value> rows`. Each row is an object keyed by the result column names.

### `sqlite_store.Change`

One [parameterized change](api/sqlite_store.md) and its required number of affected rows. Create it with `sqlite_store.change`.

### `sqlite_store.Receipt`

The result of a [committed batch](api/sqlite_store.md). The fields `list<int> changes` and `list<json.Value> last_insert_ids` record the direct row counts and SQLite last insert IDs after each change. Use an ID only for an insert known to create a row in a rowid table. The field `int total_changes` also counts foreign key cascades.

### `zip_writer.Entry`

A named byte buffer for an [in-memory ZIP archive](api/zip_writer.md). Make an entry with `zip_writer.entry` and pass the ordered list to `zip_writer.create`.

### `local_http.Listener`

A handle to a [loopback listener](api/local_http.md). Its `int port` contains the bound port, including when the program requested an automatic assignment.

### `local_http.Request`

A request awaiting one response. Read `text method` for GET or HEAD. The fields `text path` and `text query` preserve percent escapes. Pass the request to `local_http.reply` once.

### `local_http.Page`

A response prepared with `local_http.page`. Reuse a page across requests. For HEAD the server sends the headers and omits the body.

## Repositories and history

### `git.Repository`

An open repository handle for queries such as `git.head` and `git.blob`. Obtain it from `git.open`. A snapshot contains object identifiers and still needs the repository to read their contents.

### `git.TreeLimits`

Traversal budgets for `git.bounded_head`. Build them with `git.limits` to cap entry counts, nesting depth, path lengths and tree sizes before inspecting a large repository.

### `git.Snapshot`

A committed tree from `git.head` or `git.bounded_head`. The commit identifies the revision. Iterate the entries to inspect paths and object IDs before loading any blobs.

`text commit` · [`list<git.Entry> entries`](#gitentry)

### `git.Entry`

An item in `git.Snapshot`. Check `valid` before using the UTF-8 path. The object ID identifies content and the numeric Git mode distinguishes entry kinds and permissions.

`text path` · `bool valid` · `text oid` · `int mode`

### `git.WorktreeInfo`

One working tree from `git.worktrees`. Keep the native root path for file operations. A worktree can lack a named branch, so unwrap that field separately.

`path root` · `text label` · `option<text> branch`

### `git.StatusReport`

A bounded account of the worktree and index from `git.status_report`. Inspect `truncated` before assuming that the list contains all changes.

`text branch` · [`list<git.StatusPath> changes`](#gitstatuspath) · `bool truncated`

### `git.StatusPath`

A change in `git.StatusReport` with a status code, a current name and, where applicable, a previous name. The two text fields are optional. Preserve the distinction between an unavailable path and an empty string.

`text code` · `option<text> path` · `option<text> previous`

### `git.HistoryPaths`

A bounded set of names returned by path queries such as `git.tracked_paths`. A name that cannot be represented as UTF-8 can be absent. Check the truncation flag independently.

`list<option<text>> names` · `bool truncated`

### `git.HistoryCommits`

A commit log returned by `git.history_commits`. Use a narrower query or adjust the requested limit if the result is truncated.

[`list<git.HistoryEntry> entries`](#githistoryentry) · `bool truncated`

### `git.HistoryEntry`

A single log entry with commit ID, display date, author and subject. Use its full hash when passing the revision to a subsequent query.

`text hash` · `text date` · `text author` · `text subject`

### `git.GitText`

Bounded text such as a patch, blame report or file contents. A true `truncated` flag means the text is only a preview. Avoid treating such content as the complete file.

`text content` · `bool truncated`

### `git.GrepResult`

A bounded list of matches from `git.grep_tree` or `git.grep_worktree`. Each entry describes one line. Check `truncated` before drawing conclusions from the match count.

[`list<git.GrepLine> entries`](#gitgrepline) · `bool truncated`

### `git.GrepLine`

A line in a Git text search result. Use the path and line number for navigation, and the matching content for display.

`text path` · `int line` · `text content`

### `git.VersionRefs`

A description and tags at HEAD from `git.version_refs`. The description can be missing. The list contains up to 100 tags and may be empty if the query is unavailable.

`option<text> description` · `list<text> tags`

### `git.FetchedUpdate`

The outcome of fetching and comparing a branch with its upstream. Review the status before using `git.apply_update`. An update can be refused or unnecessary even after a successful fetch.

`text status`

### `git.HttpsCredentials`

An origin-bound handle for the Git HTTPS operations. Construct it with `git.https_credentials` for the selected endpoint. Keep sensitive values out of URLs, logs and example source.

## Images, color and sound

### `image`

An immutable two-dimensional RGBA image. Use `image_from_pixels` to build one from packed `0xRRGGBBAA` values, `image_pixel` for one pixel or `image_bytes` for the uncompressed byte buffer. See the [raster guide](api/raster.md) for codecs.

### `model`

A loaded binary glTF model. Use `lantern.model_load_glb` to open it, inspect mesh and primitive counts, then choose valid indices for vertex attributes, faces and textures.

### `color.Value`

A color with an alpha component. Construct it with `color.parse` or `color.rgb`, convert it through `color.components` and choose an output format with `color.format`. `color.packed` omits alpha and `color.packed_rgba` includes it.

### `color.Components`

Three ordered coordinates in the space requested from `color.components`, plus opacity. Keep the space name with these numbers. Use the same order when passing values to `color.make`.

`f64 first` · `f64 second` · `f64 third` · `f64 alpha`

### `color.Gradient`

A set of color stops and an interpolation space built with `color.gradient`. Pass it to `color.sample` at positions between 0 and 1 to obtain colors along the ramp.

### `color.Named`

A named swatch from `color.named` or `color.nearest`. Use the name for display and the value for subsequent color calculations.

`text name` · [`color.Value value`](#colorvalue)

### `color.Palette`

The result of `color.distinct`. Its minimum is the closest pair’s distance under the chosen metric. History is available when requested and when the search actually took steps.

[`list<color.Value> colors`](#colorvalue) · `f64 minimum` · [`list<color.Iteration> history`](#coloriteration)

### `color.Iteration`

One optimization snapshot in `color.Palette`. The two indices identify the closest pair of colors at that step. The mean and minimum describe nearest-neighbor distances in the chosen metric.

`int index` · `f64 temperature` · `f64 mean` · `f64 minimum` · `int first` · `int second` · [`list<color.Value> colors`](#colorvalue)

### `qr.Code`

An encoded QR grid from `qr.encode`. Inspect the version, side length and individual modules with `qr.version`, `qr.size` and `qr.dark`. Choose `qr.image`, `qr.svg` or `qr.unicode` for output.

### `sdl.AudioSpec`

A sample format, channel count and sample rate in Hz. Create it with `sdl.audio_spec`. Supply the correct description for the input bytes and a second one for the desired output when using `sdl.convert_audio`.

`text format` · `int channels` · `int rate`

### `sdl.AudioStream`

A converter for a sequence of interleaved audio blocks. Create one with `sdl.audio_stream`. Copies share the same filter history and cursor. Read the remaining bytes with `sdl.finish_audio` before starting the next recording.

### `sdl.DateTime`

A Gregorian date and clock time from `sdl.date` or `sdl.utc`. The offset counts seconds east of UTC. Use `sdl.timestamp` to convert the local fields to an instant.

- **Date** · `i64 year` · `int month` · `int day`
- **Time** · `int hour` · `int minute` · `int second` · `int nanosecond`
- **Offset** · `i64 utc_offset`

### `sdl.DayInfo`

Calendar facts from `sdl.day_info`. Sunday and January 1 have index zero. Day zero in the signed count is January 1, 1970.

`i64 days_since_epoch` · `int weekday` · `int day_of_year` · `int days_in_month`

### `sdl.Stream`

A shared cursor over a file in memory. Open existing bytes with `sdl.memory` or start empty with `sdl.writer`. Copies share a position and contents. To read independently, take a snapshot with `sdl.contents` and open it as a new stream.

### `sdl.Wave`

A recording decoded by `sdl.load_wav`. The codec and bit depth belong to the file. The sample format in `spec` describes the interleaved bytes returned in `samples`.

[`sdl.AudioSpec spec`](#sdlaudiospec) · `int frames` · `text encoding` · `int bits` · `bytes samples`

### `sdl.IndexSpec`

The bit depth and bit order for an indexed image. Use `sdl.index_spec` to choose 1, 2, 4 or 8 bits and `"msb"` or `"lsb"` order.

`int bits` · `text order`

### `sdl.PixelSpec`

The channel layout and color space of a raw image. Create one with `sdl.pixel_spec`. Keep it with the buffer, since raw rows have no header.

`text format` · `text space`

### `sdl.Roll`

One result of `sdl.roll`. Keep the returned state as the seed for the next step and use the value as this step’s draw.

`int state` · `int value`

### `sdl.Point`

A position in pixels for a dot or a line strip. Create one with `sdl.point`. The drawing calls round the position and clip it to the image.

`f32 x` · `f32 y`

### `sdl.Rect`

The top-left position and two unsigned pixel counts of a box. Create one with `sdl.rect`. You can place the top left outside the canvas to draw part of a rectangle.

`f32 x` · `f32 y` · `int width` · `int height`

### `sdl.Vertex`

One corner of a textured face. Coordinates `x` and `y` are canvas pixels. `u` and `v` are normalized texture coordinates. The tint uses `0xRRGGBBAA`. Create one with `sdl.vertex` or `lantern.vertex` and draw with `sdl.geometry` or `lantern.draw_mesh`.

`f32 x` · `f32 y` · `f32 u` · `f32 v` · `int rgba`

### `wav.Info`

Header metadata from `wav.info`. The sample rate is in Hz, frames count samples per channel and bits describe the width of one sample. Divide frames by rate to obtain duration in seconds.

`int channels` · `int rate` · `int frames` · `int bits`

## Maps and coordinates

### `geo.Point`

A location in degrees. Pass latitude first and longitude second, as in `geo.Point(40f64, -74f64)`. Use `geo.project` to find the pixel for a point or `geo.tile` to find its Web Mercator tile.

`f64 lat` · `f64 lon`

### `geo.Pixel`

A position measured from the top left of a viewport, or a displacement for `geo.pan`. Positive x goes right and positive y goes down. Use `geo.unproject` to turn a position into a geographic point.

`f64 x` · `f64 y`

### `geo.View`

A map centered on a point. `span_lat` gives the full vertical extent in degrees. The viewport’s width and height determine the horizontal extent. Use `geo.zoom_at` to keep a chosen pixel over the same location while zooming.

[`geo.Point center`](#geopoint) · `f64 span_lat`

### `geo.Bounds`

The limits of a region in degrees. South and north are latitudes. West and east are longitudes. Use `geo.bounds` for a linear viewport and `geo.tile_bounds` for a Web Mercator tile.

`f64 south` · `f64 west` · `f64 north` · `f64 east`

### `geo.Tile`

A column, row and zoom level in the XYZ grid. `geo.tile` counts columns eastward and rows southward from the top left. At zoom zero the entire map fits in `geo.Tile(0, 0, 0)`. Each further level doubles both dimensions, up to zoom 31.

`int x` · `int y` · `int zoom`

## Lantern programs

### `lantern.Vec2`

A two-dimensional floating-point vector or position. Construct it with `lantern.Vec2(3.0, 4.0)`. `lantern.length` gives its magnitude and `lantern.scale` changes both components.

`f32 x` · `f32 y`

### `lantern.Burst`

Settings for a [particle burst](api/lantern.md#draw-a-burst-of-light).
Start with `lantern.burst(origin, color, seed)` and edit a copy. The
position and radius are in pixels. Speed is in pixels per second. Positive
gravity accelerates the sparks downwards in pixels per second squared.
Direction and spread are clockwise radians, measured from the right.

[`lantern.Vec2 origin`](#lanternvec2) · `int color` · `int seed` · `int count` · `f32 duration` · `f32 speed` · `f32 gravity` · `f32 direction` · `f32 spread` · `f32 radius`

### `lantern.Spark`

One [sampled particle](api/lantern.md#sample-a-burst). Draw a short
line from its tail to its position and a circle of the given radius at
its head, or use the position to place a sprite.

[`lantern.Vec2 position`](#lanternvec2) · [`lantern.Vec2 tail`](#lanternvec2) · `f32 radius`

### `lantern.Emitter`

Settings for a [continuous particle stream](api/lantern.md#float-embers-over-a-campfire).
The origin is the center of the spawning rectangle. Position, size and radius
use pixels. Velocity and scatter use pixels per second. Gravity adds vertical
speed in pixels per second squared. Duration gives one particle's lifetime
in seconds. Each particle blends from `color` to `end_color` over that time.

[`lantern.Vec2 origin`](#lanternvec2) · [`lantern.Vec2 area`](#lanternvec2) · [`lantern.Vec2 velocity`](#lanternvec2) · [`lantern.Vec2 scatter`](#lanternvec2) · `f32 gravity` · `f32 duration` · `f32 radius` · `int color` · `int end_color` · `int count` · `int seed`

### `lantern.Particle`

One [sample from an emitter](api/lantern.md#sample-a-continuous-stream).
The head and tail use frame coordinates. The radius is in pixels, the color
is RGB and phase is the fraction of the current lifetime already elapsed.

[`lantern.Vec2 position`](#lanternvec2) · [`lantern.Vec2 tail`](#lanternvec2) · `f32 radius` · `int color` · `f32 phase`

### `lantern.Camera2`

A [2D camera](api/lantern.md#keep-a-map-under-the-pointer) maps its world target to an anchor in frame pixels. Zoom sets pixels per world unit. Positive angles rotate the image clockwise in radians.

[`lantern.Vec2 target`](#lanternvec2) · [`lantern.Vec2 anchor`](#lanternvec2) · `f32 zoom` · `f32 angle`

### `lantern.Rect2`

A screen rectangle in floating-point coordinates. Its origin is the top left. A button includes its top and left edges. See [picking a button](api/lantern.md#pick-a-button-on-a-shared-edge).

`f32 x` · `f32 y` · `f32 width` · `f32 height`

### `lantern.SweepHit2`

The [first blocking contact](api/lantern.md#stop-a-sprite-at-a-thin-wall) between a moving rectangle and a wall. A zero normal indicates an initial overlap.

`f32 fraction` · [`lantern.Vec2 normal`](#lanternvec2)

### `lantern.Motion2`

The [result of moving a rectangle](api/lantern.md#slide-or-bounce-through-a-frame).
Use the returned body and velocity on the next update. A simultaneous
corner contact can block both axes. The last normal then has two nonzero
components. Remaining time is in seconds.

[`lantern.Rect2 body`](#lanternrect2) · [`lantern.Vec2 velocity`](#lanternvec2) · [`lantern.Vec2 normal`](#lanternvec2) · `int contacts` · `bool grounded` · `f32 remaining`

### `lantern.Vec3`

A spatial vector or point with three single-precision components. Use `lantern.sub3` for a displacement, `lantern.dot3` for alignment and `lantern.cross` for a perpendicular vector.

`f32 x` · `f32 y` · `f32 z`

### `lantern.GridPoint`

A column and row in a grid, both starting at zero. Pass `lantern.GridPoint(0, 0)` for the top-left cell. The [routing example](api/lantern.md#route-around-a-blocked-cell) turns a start and goal into a list of points.

`int x` · `int y`

### `lantern.TileGrid`

A layout for a rectangular board. The [tile drawing example](api/lantern.md#pick-and-paint-a-tile)
uses one layout to find the cell under a pointer and draw its sprite.
`origin` is the upper-left corner. `width` and `height` are the size of
one tile in pixels.

[`lantern.Vec2 origin`](#lanternvec2) · `int columns` · `int rows` · `int width` · `int height`

### `lantern.TileMap`

A [tile map](api/lantern.md#paint-a-tile-map) keeps its layout, a grid of
sprite IDs and the sprites together. Zero leaves a tile empty. ID 1 draws
`tiles[0]`.

[`lantern.TileGrid layout`](#lanterntilegrid) · [`grid.Grid<int> board`](#gridgrid) · `list<lantern.Sprite> tiles`

### `lantern.Tile`

One [cell on the canvas](api/lantern.md#draw-and-pick-a-grid-of-values).
Its column and row are `x` and `y`. Its two screen positions use pixels.
The value has the same type as a cell in the original [grid](#gridgrid).

`int index` · `int x` · `int y` · [`lantern.Vec2 origin`](#lanternvec2) · [`lantern.Vec2 center`](#lanternvec2) · `T value`

### `lantern.Route`

A path with one distance in pixels for each point. Build it once with `lantern.route` or `lantern.bezier` and move along it with `lantern.follow`.

`list<lantern.Vec2> points` · `list<f32> stops` · `f32 length`

### `lantern.GridRoutes`

A map of distances towards one goal. Obtain it with `lantern.routes_to` or [`lantern.routes_for`](api/lantern.md#trace-a-walk-on-a-board). The cells are stored one row at a time. Use `lantern.grid_distance` to distinguish a reachable cell from a wall or an isolated region.

`int width` · `int height` · [`lantern.GridPoint goal`](#lanterngridpoint) · `list<int> distances`

### `lantern.Aabb`

An axis-aligned box. Each component of `min` is a lower bound and the corresponding component of `max` is an upper bound. Check the corners with `lantern.aabb_valid`. See [Test a point against a box](api/lantern.md#test-a-point-against-a-box).

[`lantern.Vec3 min`](#lanternvec3) · [`lantern.Vec3 max`](#lanternvec3)

### `lantern.SweepHit`

The first blocking contact returned by `lantern.sweep_aabb`. Multiply the requested displacement by `fraction` to stop at the contact. The [motion example](api/lantern.md#stop-a-moving-box-at-a-wall) checks the contact direction in `normal`.

`f32 fraction` · [`lantern.Vec3 normal`](#lanternvec3)

### `lantern.Animation`

A [named clip](api/lantern.md#queue-a-landing-animation) selects poses by sheet index.

`text name` · `list<int> frames` · `f32 fps` · `bool repeat`

### `lantern.Animator`

The [animation controller](api/lantern.md#queue-a-landing-animation) stores the
current sheet index in `frame` and the fractional place within the clip in `position`.

`map<text, lantern.Animation> clips` · [`lantern.Animation clip`](#lanternanimation) · `int frame` · `f64 position` · `option<text> next` · `bool finished` · `bool looped`

### `lantern.SceneStack`

A [pause stack](api/lantern.md#pause-a-sliding-scene) keeps the most recently paused clock last.

[`lantern.Scene current`](#lanternscene) · `list<lantern.Scene> paused`

### `lantern.PlatformSettings`

[Platform movement](api/lantern.md#jump-from-a-ledge) uses positive speeds,
downward acceleration and two jump allowances in seconds.

`f32 speed` · `f32 jump` · `f32 gravity` · `f32 fall_speed` · `f32 grace` · `f32 buffer`

### `lantern.Platformer`

A [platform character](api/lantern.md#jump-from-a-ledge) keeps its collision
box, motion and timers between ticks. The last two flags describe the latest step.

[`lantern.Rect2 body`](#lanternrect2) · [`lantern.Vec2 velocity`](#lanternvec2) · `bool grounded` · `f32 grace` · `f32 buffered` · `bool jumped` · `bool landed`

### `lantern.Scene`

A [scene clock](api/lantern.md#switch-scenes-during-a-fade) with a
current name and a destination. Age, duration and elapsed time use seconds.
During a transition, the name changes at the midpoint. Check `entered`
once per update to start the new scene.

`text name` · `text next` · `f32 age` · `f32 duration` · `f32 elapsed` · `bool entered`

### `lantern.BeatClock`

Start a [metronome](api/lantern.md#keep-time-through-a-long-frame) at a positive tempo.
The beat number starts at zero. The phase is the fraction of that beat already played.
The first sample has one pulse. Later samples report how many new beats began.

`int bpm` · `int beat` · `f64 phase` · `int pulses`

### `lantern.WorldClockConfig`

A [daylight schedule](api/lantern.md#cross-midnight-and-sample-dawn). The day length is measured in real seconds. All other fields use world hours.

`f32 real_seconds_per_day` · `f32 start_hour` · `f32 sunrise_hour` · `f32 sunset_hour` · `f32 twilight_hours`

### `lantern.WorldClock`

A [calendar position](api/lantern.md#save-a-calendar-position) and its schedule. Keep the day and hour together when saving a long-running world.

[`lantern.WorldClockConfig config`](#lanternworldclockconfig) · `int day_index` · `f64 hour`

### `lantern.DayPhase`

The current lighting interval. Match `lantern.DayPhase::Dawn`, `lantern.DayPhase::Day`, `lantern.DayPhase::Dusk` or `lantern.DayPhase::Night`.

### `lantern.DayCycleSample`

The time and lighting sampled from a world clock. Daylight and night add to one. Twilight peaks at the midpoint of dawn and dusk.

`int day_index` · `f32 hour` · `f32 day_fraction` · [`lantern.DayPhase phase`](#lanterndayphase) · `f32 daylight` · `f32 night` · `f32 twilight`

### `lantern.TerrainCell`

Four vertex heights on a [rectangular terrain cell](api/lantern.md#place-an-object-on-a-terrain-triangle) in the x/z plane. The first two heights form the row at minimum z.

[`lantern.Vec2 min`](#lanternvec2) · [`lantern.Vec2 max`](#lanternvec2) · `f32 a` · `f32 b` · `f32 c` · `f32 d`

### `lantern.TerrainSurface`

An exact mesh sample. The triangle at the minimum corner has index zero.

[`lantern.Vec3 point`](#lanternvec3) · [`lantern.Vec3 normal`](#lanternvec3) · `int triangle`

### `lantern.RayInterval`

A [closed interval](api/lantern.md#pick-the-near-side-of-a-ridge) along a ray. Pass a unit direction to measure world distance.

`f64 enter` · `f64 leave`

### `lantern.TerrainRayHit`

The closest triangle hit and the ray parameter at contact.

`f32 distance` · [`lantern.TerrainSurface surface`](#lanternterrainsurface)

### `lantern.WalkMotion`

The velocity and floor contact at the start of one movement step. The y component of `velocity` points up. When `grounded` is true, `lantern.walk_velocity` uses ground acceleration and can start a jump. Use `lantern.walk_support` after moving to prepare the next step.

[`lantern.Vec3 velocity`](#lanternvec3) · `bool grounded`

### `lantern.WalkSettings`

The [ledge example](api/lantern.md#walk-off-a-ledge) uses a lower acceleration in the air so the walker steers more slowly after losing contact. Measure `speed` and `jump_speed` in units per second. Use units per second squared for the two accelerations and `gravity`. Positive gravity reduces upward velocity.

`f32 speed` · `f32 ground_acceleration` · `f32 air_acceleration` · `f32 jump_speed` · `f32 gravity`

### `lantern.Plane`

A plane represented by a normal and scalar offset. Use `lantern.plane_new` to normalize suitable coefficients before reading signed distances with `lantern.plane_distance`.

[`lantern.Vec3 normal`](#lanternvec3) · `f32 d`

### `lantern.Triangle`

Three positions in vertex order. Read them from a model with `lantern.model_triangle` or build the record directly from three `lantern.Vec3` values.

[`lantern.Vec3 a`](#lanternvec3) · [`lantern.Vec3 b`](#lanternvec3) · [`lantern.Vec3 c`](#lanternvec3)

### `lantern.MeshTriangle`

Three vertex indices in winding order. Use `lantern.mesh_triangle` to resolve a face number against an index buffer. The [mesh selection example](api/lantern.md#select-connected-triangles) shows how two faces share vertices.

`int a` · `int b` · `int c`

### `lantern.ClipPoint`

A homogeneous point in clip space, before perspective division.

`f32 x` · `f32 y` · `f32 z` · `f32 w`

### `lantern.ScreenPick`

The normalized screen coordinates returned by `lantern.screen_pick`. See
[triangle picking](api/lantern.md#pick-a-visible-triangle).

`f64 x` · `f64 y`

### `lantern.ProjectedTriangleHit`

A visible sample with depth and interpolation weights. The x, y and z
components of the weights correspond to the three vertices in order.

`f32 depth` · `lantern.Vec3 weights`

### `lantern.VertexColor`

A vertex’s floating-point red, green, blue and alpha components. Use `lantern.model_color` for model data. Keep fractional components until converting to a packed pixel.

`f32 r` · `f32 g` · `f32 b` · `f32 a`

### `lantern.Frame`

A mutable drawing surface shared by its handles. Create it with `lantern.frame` or receive the active frame in a `lantern.run` callback. `lantern.snapshot` makes an independent image of the current pixels.

### `lantern.Sprite`

A prepared image for repeated drawing. Use `lantern.sprite` for decoded images, `lantern.pixel_art` for a grid or `lantern.sheet` for a sequence. `lantern.sprite_size` reports the dimensions.

### `lantern.Font`

A shared font face loaded from bytes with `lantern.font` in the Lantern SDK. Keep the face and reuse it for measurement and drawing. The [table label example](api/lantern.md#draw-a-proportional-label-in-a-cell) clips the text to one cell. For built-in bitmap fonts, use [`lantern.TextStyle`](#lanterntextstyle).

### `lantern.TextStyle`

A font and layout configuration returned by `lantern.typeface`. Measure with `lantern.measure_label` and draw with `lantern.label` using the same style, width and spacing.

`text font` · `int scale` · `int letter_spacing` · `int line_spacing` · `text align` · `option<int> shadow` · `int width`

### `lantern.Window`

The initial configuration for `lantern.run`. Use `lantern.window` to set a title and logical dimensions. Adjust scale, frame rate, input and audio on a mutable copy before starting the loop.

- **Presentation** · `text title` · `int width` · `int height` · `int scale` · `int fps` · `bool fullscreen`
- **Input and sound** · `bool text_input` · `bool capture_mouse` · `bool audio` · `f32 volume`
- **Desktop layout** · `bool adaptive` · `bool borderless` · `int min_width` · `int min_height`
- **Drag and resize** · `int drag_width` · `int drag_height` · `int resize_border`

### `lantern.Menu`

The [menu](api/lantern.md#choose-from-a-menu) shares a one-column layout
between drawing and input. `selected` follows navigation. `choice` is
present only on the update that activates a row.

[`lantern.TileGrid layout`](#lanterntilegrid) · `list<text> labels` · `int selected` · `option<int> choice`

### `lantern.Button`

An action or control during one update. `down` reports whether it is held. A press and release can both be true during a short tap. Create a snapshot with `lantern.Button` or combine bindings with `lantern.action`.

`bool down` · `bool pressed` · `bool released`

### `lantern.Contact`

One finger, pen tip or primary mouse stroke. Match `id` across frames. Only the mouse uses ID zero. The last sample has `released` set, including a canceled stroke. [Field guide](lantern.md#read-individual-contacts)

`int id` · `text kind` · `f32 x` · `f32 y` · `f32 dx` · `f32 dy` · `f32 pressure` · `f32 tilt_x` · `f32 tilt_y` · `bool eraser` · `bool barrel` · `bool down` · `bool pressed` · `bool released` · `bool canceled`

### `lantern.Gesture`

All active contacts for one update. The center and movement are in frame pixels. Zoom is a ratio. Rotation is in radians, increasing clockwise. [Pinch and twist](lantern.md#pan-pinch-and-twist)

`int count` · `f32 x` · `f32 y` · `f32 dx` · `f32 dy` · `f32 zoom` · `f32 rotation`

### `lantern.Light`

A radial light for [lighting or glow](api/lantern.md#light-a-night-garden).
The center and radius are in logical pixels. Color is `0xRRGGBB`.

`lantern.Vec2 center` · `f32 radius` · `int color` · `f32 intensity`

### `lantern.LineLayout`

The visible part of a single-line field from `lantern.line_layout`. The
starting index counts Unicode scalars in the full value. The caret position
and the ordered left and right selection edges count logical pixels from
the beginning of the visible text.

`text visible` · `int start` · `int caret_x` · `int left` · `int right`

### `lantern.MoveBindings`

[Customize movement](api/lantern.md#adapt-movement-to-a-player) with one
list of digital controls per direction, an analog stick and a radial dead
zone. Start with `lantern.move_bindings()` for the standard layout.

`list<text> left` · `list<text> right` · `list<text> up` · `list<text> down` · `text stick` · `f32 dead_zone`

### `lantern.TextEntry`

One line of text and a caret measured in Unicode scalars. A cursor of zero sits before the first character. Pass the entry to [`lantern.edit_text`](api/lantern.md#edit-a-name) on each update while the field has focus.

`text value` · `int cursor`

### `lantern.Input`

The current update’s time, mouse, device and text state. `dt` is the step in seconds. `elapsed` starts at zero and counts the seconds in all earlier updates, including replay steps. Read button edges once per update. Issue commands such as `lantern.set_text_input` during that same callback.

Browser games and recordings accept steps from 0 to 60 seconds. A long frame
can move the [beat clock](#lanternbeatclock) by several beats. The browser
mixes up to a quarter second of audio per update.

Use `mouse_x` and `mouse_y` for a hover effect. When `clicked` is true, use `click_x` and `click_y` to decide which button received the click. The pointer may already have moved away by the time `lantern.run` calls your update.

- **Timing** · `int frame` · `f32 dt` · `f32 elapsed`
- **Pointer** · `f32 mouse_x` · `f32 mouse_y` · `f32 mouse_dx` · `f32 mouse_dy` · `f32 wheel` · `bool captured`
- **Click** · `bool clicked` · `f32 click_x` · `f32 click_y`
- **Mouse buttons** · `bool left` · `bool right` · `bool left_pressed` · `bool left_released` · `bool right_pressed` · `bool right_released`
- **Devices and text** · `bool gamepad` · `bool audio` · `text text`
- **Window** · `bool fullscreen` · `bool maximized` · `bool minimized` · `bool resized`
- **[Focus](lantern.md#pause-when-the-player-leaves)** · `bool focused` · `bool focus_lost` · `bool focus_gained`

### `lantern.Sound`

Reusable audio data with playback settings. Load a WAV with `lantern.sound` or synthesize a clip with `lantern.note` or `lantern.melody`. Adjust gain, stereo pan, playback rate and looping before calling `lantern.play`.

`f32 gain` · `f32 pan` · `f32 rate` · `bool looping`

### `lantern.SoundInfo`

The original rate, length and signal levels from `lantern.sound_info`. Each frame has a left and a right sample. The peak and root mean square include both channels before playback gain, pan and rate.

`int sample_rate` · `int frames` · `f32 seconds` · `f32 peak` · `f32 rms`

### `lantern.Voice`

A handle to one playback of a `lantern.Sound`. Copies refer to that same playback. Test it with `lantern.playing` and stop it with `lantern.stop`. Playing the clip again creates an independent voice.

## Synchronous engine callbacks

### `engine.Canvas`

A borrowed view of the host’s current drawing frame. The Rust host supplies it through `rustv::engine::with_canvas`. Use signed logical coordinates and finish drawing inside the callback.

### `engine.Color`

An engine RGB value returned by `engine.rgb` or `engine.rgb24`. Use `engine.pixel` to recover packed RGB. Opacity is a separate argument to blending functions.

### `engine.TextSize`

The logical dimensions returned by `engine.measure` for a given string and scale. The signed values can be subtracted from canvas dimensions to center the label.

`i64 width` · `i64 height`

### `engine.Input`

The host’s borrowed input snapshot. Read keys, pointer motion and gamepad state in the current callback. Return ordinary values to keep a decision or direction across ticks.

### `engine.Key`

A keyboard key from the selected host engine. Pass a variant such as `engine.Key::Return` to `engine.pressed`. Use `engine.text_input` to obtain the characters the user typed.

### `engine.MouseButton`

A mouse button selector such as `engine.MouseButton::Left`. Pass it to `engine.mouse_pressed`, `engine.mouse_down` or `engine.mouse_released` depending on the phase of a drag.

### `engine.GamepadAxis`

An analog input selector such as `engine.GamepadAxis::LeftX` or `engine.GamepadAxis::RightY`. Read it with `engine.gamepad_axis`. Interpret both axes of a stick together for a direction.

### `engine.GamepadButton`

A physical button position such as `engine.GamepadButton::South`. Use `engine.gamepad_down` to test a hold or `engine.gamepad_pressed` for a one-time action. Check the connection before showing controller prompts.

### `engine.Quat`

A rotation quaternion built with `engine.axis_angle`. Interpolate it with `engine.slerp`, then use `engine.rotation` or `engine.transform` to build a matrix.

### `engine.Mat4`

A four-by-four transform matrix. Start with `engine.identity` or a constructor for a particular transform. `engine.compose` applies its right operand first. Choose a transform function appropriate to a point, vector or normal.

### `engine.Camera`

A perspective camera with a world-space position, yaw, pitch, vertical field of view and clipping distances. Angles use radians. `engine.look` returns a changed camera and `engine.view_projection` produces its combined matrix.

[`lantern.Vec3 position`](#lanternvec3) · `f32 yaw` · `f32 pitch` · `f32 fov` · `f32 near` · `f32 far`

### `engine.Projected`

The result of projecting a world position. Pixel coordinates start at the viewport’s top left and signed depth runs from −1 at the near plane to 1 at the far plane. Inspect `inside` before showing a label.

[`lantern.Vec2 pixel`](#lanternvec2) · `f32 depth` · `bool inside`

### `engine.Aabb`

An axis-aligned bounding box. Construct it from two corners with `engine.bounds` or a center and full dimensions with `engine.centered_bounds`. Use `engine.transform_bounds` to enclose a placed instance.

### `engine.Frustum`

The viewing volume built from a view-projection matrix with `engine.frustum`. Reuse it to test world boxes and transformed instances. An intersecting box may still be obscured.

### `engine.Ray`

A world-space origin and direction from `engine.screen_ray`. Use `engine.ray_distance` to intersect a box and `engine.ray_at` to evaluate the position at a chosen distance.

[`lantern.Vec3 origin`](#lanternvec3) · [`lantern.Vec3 direction`](#lanternvec3)

### `engine.Controller`

Movement state associated with a camera. Initialize with `engine.controller` and retain each result of `engine.move`. The speed, acceleration, eye height and gravity fields can be adjusted on a mutable copy.

[`engine.Camera camera`](#enginecamera) · [`lantern.Vec3 velocity`](#lanternvec3) · `f32 walk_speed` · `f32 sprint_speed` · `f32 jump_speed` · `f32 gravity` · `f32 eye_height` · `f32 ground_acceleration` · `f32 air_acceleration` · `bool grounded`

## Native byte buffers

### `native.View`

A borrowed read-only span of initialized bytes. The host owns the memory. Use `native.length` before reading and `native.slice` to narrow the range. With `use native;`, byte literals are also views.

### `native.Buffer`

A writable range borrowed for a single synchronous call. Use `native.capacity` to check space and `native.view` to read the same storage. The C host must uphold the [native memory contract](native.md) for the entire call.

## Borrowed numeric arrays

### `native.F32View`

Read-only single-precision elements. A Rust caller passes `&[f32]`. Use `native.f32_length` for the element count.

### `native.F32Buffer`

Writable single-precision elements borrowed for a call. A Rust caller passes `&mut [f32]`. Read them with `native.f32_view`.

### `native.F64View`

Read-only double-precision elements. A Rust caller passes `&[f64]`. Use `native.f64_length` for the element count.

### `native.F64Buffer`

Writable double-precision elements borrowed for a call. A Rust caller passes `&mut [f64]`. Read them with `native.f64_view`.

### `native.U32View`

Read-only unsigned 32-bit elements exposed to RustV as `int`. A Rust caller passes `&[u32]`.

### `native.U32Buffer`

Writable unsigned 32-bit elements borrowed for a call. A Rust caller passes `&mut [u32]`. `native.u32_set` checks the value before writing it.
