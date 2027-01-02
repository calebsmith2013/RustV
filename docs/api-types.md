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

### `cron.Schedule`

A parsed [cron expression](api/cron.md): the allowed minutes, hours, days, months and weekdays, and whether each day field starts with `*`. Spellings of the same fields, such as names, macros or `7` for Sunday, compare equal.

### `calendar.Date`

A validated [Gregorian calendar date](api/calendar.md) with year, month and day in the supported range 1–9999. Its fields are private; use the calendar operations to inspect and convert it.

### `numeric.Complex`

A [complex number](api/numeric.md#calculate-with-complex-numbers) in rectangular coordinates. Both components use double precision.

`f64 real` · `f64 imag`

### `numeric.Polynomial`

A [polynomial](api/numeric.md#work-with-polynomials) with the constant term first. `numeric.polynomial` removes trailing zeros.

`list<f64> coefficients`

### `numeric.Integral`

An [adaptive integration result](api/numeric.md#integrate-a-function). The absolute error is an estimate based on the sampled function.

`f64 value` · `f64 error` · `int evaluations`

### `bigdecimal.Decimal`

An [exact decimal number](api/bigdecimal.md#add-exact-amounts) with any number of digits and a count of decimal places. Create one with `bigdecimal.parse`, `bigdecimal.from_int` or `bigdecimal.from_units`. `==` compares the value and the places, so use `bigdecimal.compare` to compare values alone.

### `bigdecimal.Rounding`

How [`bigdecimal.round` and `bigdecimal.divide`](api/bigdecimal.md#round-and-divide) treat discarded digits: `bigdecimal.Rounding::HalfEven`, `HalfUp`, `HalfDown`, `Up`, `Down`, `Ceiling` or `Floor`, as in Python's `decimal` module.

### `physics.Point`

A position or vector in the plane. Use the same scale as the body’s dimensions.

`f64 x` · `f64 y`

### `physics.Shape`

Choose `physics.Shape::Disc` or `physics.Shape::Box`. The disc and block builders supply this field.

### `physics.Motion`

A `physics.Motion::Static` body stays still. `Kinematic` bodies follow the given velocity and spin. `Dynamic` bodies also receive impulses, drag and gravity. A static or kinematic body has mass zero.

### `physics.Body`

A [disc or box](api/physics.md) at a center position. The half sizes are the radius of a disc or half the dimensions of a box. Angles and spin use radians and radians per second. Locking rotation requires zero spin.

`int id` · `physics.Shape shape` · `physics.Point position` · `physics.Point half` · `f64 angle` · `physics.Point velocity` · `f64 spin` · `physics.Motion motion` · `f64 mass` · `bool lock_rotation` · `f64 friction` · `f64 bounce` · `f64 drag` · `f64 gravity_scale` · `int layer` · `int mask` · `bool sensor`

Each half size must be 0.001 to 100,000. Dynamic mass ranges from 0.000001 to 1,000,000. Position, velocity, angle and world gravity components are limited to magnitude 10,000,000 and spin to 10,000. Values must be finite.

Friction ranges from zero to four and combines by geometric mean. The larger bounce coefficient (zero through one) applies when closing faster than 0.5 units per second. Drag ranges from zero to 10,000. Each tick divides velocity and spin by one plus drag times tick duration. Gravity scale can be −1,000 through 1,000. The default layer is one and the default mask selects every layer.

### `physics.Joint`

A distance constraint between two bodies. Anchors are local offsets. Zero length gives a pin and positive frequency gives a spring.

`int id` · `int a` · `int b` · `physics.Point anchor_a` · `physics.Point anchor_b` · `f64 length` · `f64 frequency` · `f64 damping`

### `physics.Contact`

The point, normal, penetration and normal impulse of a touching pair. A sensor contact has no response.

`int a` · `int b` · `physics.Point normal` · `physics.Point point` · `f64 depth` · `f64 impulse` · `bool sensor`

### `physics.Phase`

`physics.Phase::Begin` marks a new contact. `physics.Phase::End` marks a separation.

### `physics.Event`

A contact transition during a numbered simulation tick.

`int tick` · `physics.Phase phase` · `physics.Contact contact`

### `physics.Hit`

The earliest segment hit. The center is the position of the swept disc, the point lies on the hit body and the normal points out of that body.

`int id` · `f64 fraction` · `physics.Point center` · `physics.Point normal` · `physics.Point point`

### `physics.World`

A fixed simulation clock, bodies, constraints and contact history. Use `physics.world` and keep the world returned by each change.

### `navigation.Terrain`

A [weighted tile map](api/navigation.md) created with `navigation.terrain`. Zero cells are walls. Use `navigation.clearance` to allow for an actor's width.

### `navigation.Field`

Costs and next steps toward a set of goals. Use `navigation.distance`, `navigation.next_step` and `navigation.route` on the same field for different actors.

### `navigation.Route`

The minimum `int cost` and `list<grid.Cell> cells` from the starting cell through the destination.

### `forms.Kind`

Control types `Input`, `Memo`, `Integer`, `Slider`, `Choice`, `Toggle` and `Date`. Use names such as `forms.Kind::Input`.

### `forms.Field`

A [field description](api/forms.md) with `text name`, `text label`, `forms.Kind kind`, `text initial`, `bool required`, `int minimum`, `int maximum`, `int step`, `list<(text, text)> choices` and `text hint`. Each choice pairs a stored value with its caption.

### `forms.Issue`

A field's `text name` and its `text message`. See `forms.issues` for validation in declaration order.

### `forms.Form`

An editable snapshot with validated field definitions, saved and draft values, disabled controls, visited fields and application errors. Use `forms.create`.

### `forms.Relation`

Compare two [fields](api/forms.md#validate-related-fields-and-ignore-late-replies) with `Equal` or `Different` for exact text and `Before` or `AtMost` for numeric and date order.

### `forms.Rule`

The source `text first`, `forms.Relation relation`, destination `text second` and `text message` to show on the destination when the comparison fails.

### `forms.Design`

A [form definition](api/forms.md#design-a-reusable-form) with a title, submit label, ordered fields, defaults, page breaks and validation rules. Use `forms.instantiate` for each new draft. Only defaults appear in a saved design.

### `forms.PageStep`

The result of [navigating a form](api/forms.md#split-a-form-into-steps).
Read `forms.Form data` for the whole draft, `int page` for the zero-based
page to display, `option<text> invalid` for the first failing field key
and `bool complete` for a successful final submission. An intermediate
step and Back both return `complete` set to false.

### `forms.Draft`

An opaque record of an unfinished form, its record scope, its original
values and a bounded undo history. Use [`forms.draft_form`](api/forms.md#recover-unfinished-edits)
to get a form snapshot for the UI.

### `forms.Conflict`

A disagreement on the field identified by `text name`. Compare the last
shared value in `text original` with the user's edit in `text local` and
the latest saved value in `text current`. Pass the whole item and the
user's choice to `forms.merge_draft`.

### `forms.Review`

An editor's form snapshot and current request state. Only use a ticket with its original review sequence. Start once with `forms.review` and advance with `forms.recheck`.

### `layout.Rect`

A [rectangle](api/layout.md) with `int x`, `int y`, `int width` and `int height` in logical pixels. Right and bottom edges are exclusive.

### `layout.Size`

An item's `int width` and `int height`.

### `layout.Track`

A row or column with `int minimum`, `int maximum` and `int weight`. Weight zero keeps the minimum.

### `layout.Align`

Position an item at `layout.Align::Start`, `Center` or `End` on either axis.

### `layout.Scroll`

The clamped `int offset`, `int maximum`, half-open visible range `int first` to `int end` and `int clipped` pixels above the viewport in the first row.

### `layout.Row`

The source `int index`, visible `layout.Rect bounds` and `int clipped` pixels to skip at the top of this item.

### `decimal.Value`

An [exact amount](api/decimal.md) with up to 38 coefficient digits. The scale is part of equality. Use `decimal.compare` to compare numbers independently of the scale. Construct values with `decimal.parse` or `decimal.from_units`.

### `decimal.Rounding`

One of `Exact`, `TowardZero`, `AwayFromZero`, `Floor`, `Ceiling`, `HalfEven`, `HalfUp` and `HalfDown`. See the [rounding table](api/decimal.md#choose-a-rounding-rule) for positive and negative ties.

### `datagrid.Draft`

A stable `text row` key, zero-based `int column`, baseline `text original`, proposed `text value`, optional `option<text> issue` and `int revision`. Retrieve it from [the edit store](api/datagrid.md#edit-a-row-across-a-sort) and keep the revision that initiated a validation or commit.

### `datagrid.Edits`

A bounded set of outstanding cell revisions for one column layout. Retain this state across sorts and pass the latest state to each handler.

### `datagrid.CellValue`

A stored cell with `text row`, `int column` and `text value`. The row key identifies the underlying record across changes in display order.

### `datagrid.Change`

A change to one cell. `text row` and `int column` identify the cell. `text before` and `text after` describe the replacement. See [Review a batch of changes](api/datagrid.md#review-a-batch-of-changes).

### `datagrid.Batch`

An opaque review of one edit state. Call `datagrid.changes` to inspect it. After a successful application, retain the new state and inverse batch together for undo.

### `datagrid.Merge`

An opaque comparison of a reviewed batch and the latest values of its changed cells. Use [`datagrid.conflicts`](api/datagrid.md#compare-concurrent-edits) to find decisions that still need input.

### `datagrid.Conflict`

One competing edit. `text row` and `int column` identify the cell. `text original` is the value at the start of the edit, `text proposed` is the local change and `text saved` is the value read during comparison. Keep the whole record with its decision.

### `datagrid.Resolution`

A `datagrid.Conflict cell` and a `bool keep_local`. Choosing the local value allows undo to restore the displaced saved value. See [Compare concurrent edits](api/datagrid.md#compare-concurrent-edits).

### `datagrid.Grid`

The state of a [virtual table](api/datagrid.md). Keeps column definitions and geometry, row count, scroll position, sort request, selection, focus and pointer state. The application owns the data.

### `datagrid.Column`

One `text title`, a `layout.Track size` and a `bool sortable` flag. Display order is declaration order.

### `datagrid.Cell`

An `int row` and `int column` in the currently displayed sequence. Both start at zero.

### `datagrid.Region`

A rectangular selection. Rows run from `int first_row` up to `int end_row` and columns from `int first_column` up to `int end_column`. End positions are exclusive.

### `datagrid.Window`

The outer `layout.Rect bounds`, row `int height`, number of complete body rows `int capacity`, source `int count` and visible interval from `int first` up to `int end` (exclusive). Scrollbar rectangles `layout.Rect track` and `layout.Rect thumb` use the same pixel coordinates as the headers.

### `datagrid.Sort`

A request to sort by `int column` in ascending or `bool descending` order. The application chooses the comparison keys.

### `ui.Role`

Choose a form `Field`, ordinary `Action` button, validating `Submit` button or `Reset` button. Qualify the name as in `ui.Role::Field`.

### `ui.Key`

Keyboard commands `Idle`, `Tab`, `Enter`, `Escape`, `Space`, `Home`, `End`, `Left`, `Right`, `Up`, `Down`, `Backspace`, `Delete` and `All`. Use `ui.Key::All` to select the entire text.

### `ui.Control`

A control has `text name`, `ui.Role role`, `text caption` and `layout.Rect bounds`. A field reads its label and state from the form.

### `ui.Event`

A pointer sample has `bool pointer`, `bool inside`, `int x`, `int y`, `bool pressed`, `bool down`, `bool released` and optional scalar index `option<int> caret`. The same event can carry `ui.Key key`, modifiers `bool shift` and `bool word`, and `text committed` from the input method.

### `ui.Composition`

An input method's [provisional text](api/ui.md#compose-a-word-and-undo-it-once), original selection and form snapshot. Discard the value to cancel.

### `ui.AccessNode`

A [control description](api/ui.md#describe-a-panel-to-assistive-technology) with stable `text name`, `ui.Role role`, optional `option<forms.Kind> kind`, `text label`, `text hint`, display `text value`, `bool enabled`, `bool required`, `bool focused`, visible `option<text> issue` and `layout.Rect bounds` in panel coordinates.

### `ui.Panel`

A [panel snapshot](api/ui.md) holds the form, controls, interaction state and one-step action. Use `ui.panel`.

### `ui.Line`

The visible `text value` begins at `int start` in the original value. Selection extends from `int left` to `int right`, exclusive. The optional `option<int> caret` is relative to the visible text. Positions count Unicode scalars.

### `ui.Canvas`

An opaque [pan and zoom state](api/ui.md#pan-and-zoom-a-canvas) for one window, source size, scale, offset and pointer capture.

### `ui.Projection`

The `layout.Rect window` encloses the visible `layout.Rect screen`. The original `layout.Size source` scales to `layout.Size extent` by `int numerator` over `int denominator`. Read `int left` and `int top` as scaled offsets and `bool dragging` as the capture flag.

### `ui.Split`

An opaque [divider](api/ui.md#resize-two-panes) with bounds, orientation, thickness, minimum pane sizes, desired proportion and pointer capture.

### `ui.Panes`

Three screen rectangles named `layout.Rect first`, `layout.Rect divider` and `layout.Rect second`, plus `bool dragging`.

### `ui.Pane`

A [scroll container](api/ui.md#scroll-a-form) with a unique `text name`. Its `text parent` names an earlier pane, `layout.Rect bounds` gives the frame, `layout.Size extent` sizes the content and `list<text> controls` assigns panel controls by name.

### `ui.View`

An immutable snapshot of a panel, its panes, scroll offsets and drag state. Construct it with `ui.view` and keep the result of each input step.

### `ui.Theme`

Choose `ui.Theme::Light`, `ui.Theme::Dark` or `ui.Theme::HighContrast` for a [display](api/ui.md#scale-a-form).

### `ui.Display`

A checked mapping from a logical grid to a physical screen rectangle. Create it with `ui.display`. Use the same value for input and drawing.

### `ui.DisplayInfo`

Read `layout.Rect screen`, `layout.Rect area`, `ui.Theme theme`, `int percent` and `bool reduced_motion` with `ui.display_info`. Changing the returned description leaves the display unchanged.

### `ui.Viewport`

The `layout.Rect window` gives the pane's current offset and usable content size. The `layout.Size limit` gives the largest horizontal and vertical offsets. The `layout.Rect visible` gives the screen area after parent clipping.

### `ui.Placement`

Draw `ui.Control item` inside `layout.Rect visible` using source offsets `int left` and `int top`. Control geometry stays in its original content space.

### `ui.Target`

The pressed or captured `ui.Control item` and the pointer pixel `int x`, `int y` relative to that control.

### `ui.Scrollbar`

The `text pane` and `bool horizontal` identify a scrollbar. Both `layout.Rect track` and `option<layout.Rect> thumb` are clipped to the screen area of enclosing panes. The `bool dragging` flag marks a held thumb.

### `ui.Desktop`

A root form, optional dialogs and a popup. Keep the returned snapshot after each [input step](api/ui.md#open-a-menu-or-dialog).

### `ui.Layer`

A dialog's `text name` and `ui.View view`. The root uses an empty name. Read the top layer with `ui.front`.

### `ui.Command`

The `text name` identifies the command, `text label` gives the visible caption and `text hint` holds optional shortcut text. Only an item with `bool enabled` set can be chosen. Use `bool checked` to mark a setting already in effect.

### `ui.MenuRow`

A visible command's zero-based `int index` in the full list, its `layout.Rect bounds` and its `ui.Command item`. The `bool active` flag tracks the keyboard highlight. The `bool pressed` flag marks the command which captured the pointer.

### `ui.Menu`

A popup's `layout.Rect bounds` enclose `list<ui.MenuRow> rows`. The `int first` field gives the first visible index in a list of `int total` entries. Read `option<text> field` for a choice list's field name.

### `http_stream.Decoder`

Opaque state for one [HTTP request](api/http_stream.md#read-a-request). After a successful feed, keep the returned decoder.

### `http_stream.Incoming`

Opaque state for [one streaming request](api/http_stream.md#read-a-request-in-blocks). Continue with the returned cursor after each read.

### `http_stream.RequestBlock`

Each block supplies `http_stream.Incoming next`, `option<http_stream.Request> head`, `int offset`, `bytes data`, `bool complete` and `bool send_continue`. The offset counts earlier payload bytes. Read trailers with `http_stream.end_request`.

### `http_stream.UploadHandler`

A callback `fn(http_stream.Request) -> result<http_stream.UploadSink, int> accept` for [http.serve_uploads](api/http.md#stream-an-upload).

### `http_stream.UploadSink`

Use `fn(bytes) -> result<unit, int> write` for body blocks and `fn(http_stream.Request) -> result<http_stream.Content> finish` to prepare the final reply. See [accepting a body](api/http_stream.md#accept-a-body).

### `http_stream.Rejections`

A callback `fn(http_stream.Request, int) -> result<http_stream.Reply> respond` that prepares a fixed error response for [serve_uploads_with](api/http.md#store-resumable-uploads).

### `http_stream.Upload`

A [resumable upload](api/http_stream.md#resume-an-upload) snapshot has `int limit`, `int offset`, `option<int> length` and `text metadata`. The offset counts committed bytes. An absent length represents a deferred declaration.

### `http_stream.Patch`

Opaque provisional state for one [upload request](api/http_stream.md#resume-an-upload). Advance with `tus_write` and validate with `tus_finish` before committing.

### `http_stream.Request`

A decoded `text method`, `text path`, `text query` and `bytes body`. Read fields through `http_stream.header`, `http_stream.headers` and `http_stream.trailers`.

### `http_stream.ResponseHead`

An interim or final [response](api/http_stream.md#read-a-response) has `text version`, `int status`, `text reason` and `list<(text, text)> fields` with lowercase names in arrival order. Use the status code for decisions.

### `http_stream.Receiver`

A response in progress exposes `list<http_stream.ResponseHead> interim`, `option<http_stream.ResponseHead> head`, `int received`, `list<(text, text)> trailers`, `bool complete`, `bool switched` and `bool reusable`. Keep this state between reads.

### `http_stream.Received`

One step returns `http_stream.Receiver state`, `bytes data` from the body and `bytes rest` after the message.

### `http_stream.Response`

A complete buffered response has `http_stream.ResponseHead head`, `list<http_stream.ResponseHead> interim`, `bytes body` and `list<(text, text)> trailers`.

### `http_stream.Reply`

A checked [fixed or streaming response](api/http_stream.md#write-replies). Add custom fields with `http_stream.with_header`.

### `http_stream.Service`

Two callbacks serve each request. Use `fn(http_stream.Request) -> result<http_stream.Reply> respond` to choose the response and `fn(http_stream.Request, int) -> result<option<bytes>> produce` to supply successive chunks.

### `http_stream.Resource`

Metadata for a [download](api/http_stream.md#resume-a-download). Use whole Unix seconds for the modification time. Set `unique_second` only if the representation can change at most once per second.

`text media` · `int size` · `text tag` · `option<int> modified` · `bool unique_second`

### `http_stream.Reader`

A random-access source. The `fn(int, int) -> result<bytes> read` callback receives a byte offset and an exact count.

### `http_stream.Subscription`

The callback `fn(text, int) -> result<option<sse.History>> read`
takes this subscriber's cursor and read index. Return the latest
snapshot or finish a [live feed](api/http_stream.md#follow-a-live-publisher)
with `ok(none())`.

### `http_stream.Producer`

One stream's `fn(int) -> result<option<bytes>> produce` callback. It receives a zero-based chunk index.

### `http_stream.Handler`

An application callback `fn(http_stream.Request) -> result<http_stream.Content> respond` for [http.serve_content](api/http.md#serve-a-file).

### `http_stream.Content`

A prepared response with a fixed body, bounded reader or producer. Add headers with `http_stream.field`. Start transmission with `http_stream.begin`.

### `http_stream.Frame`

One write of `bytes data` and private continuation state. Pass the whole frame to `http_stream.next` after the write succeeds.

### `http_stream.Limits`

Set `int workers` and `int max_body` to bound concurrent exchanges and request content. The three deadlines in milliseconds are `int read_ms` per request, `int write_ms` per write and `int total_ms` per exchange.

### `http_stream.Summary`

The [streaming server](api/http.md#stream-a-response) returns `int accepted` and outcome counts `int completed`, `int rejected`, `int failed` and `int cancelled`.

### `multipart.Part`

One [form entry](api/multipart.md) has `text name`, `option<text> filename`, `text content_type` and `bytes data`. A present filename distinguishes a file from a text field.

### `multipart.Message`

A `text content_type` including its boundary and the encoded `bytes body`.

### `multipart.Decoder`

Opaque parser state created by [multipart.decoder](api/multipart.md#process-a-body-in-chunks).

### `multipart.Piece`

The zero-based `int index` counts parts. The `int offset` counts preceding bytes in this part. A `bool last` marks the final piece. The `multipart.Part part` repeats the metadata and carries this piece's bytes.

### `multipart.Batch`

The `multipart.Decoder next` and `list<multipart.Piece> pieces` produced by this read.

### `sse.Event`

A [server-sent event](api/sse.md) contains `text kind`, `text data` and `text id`. A decoded event carries the most recently committed ID.

### `sse.Decoder`

Opaque incremental event state. Read the committed ID and retry interval with `sse.last_id` and `sse.retry_ms`.

### `sse.Batch`

The `sse.Decoder next` and all complete `list<sse.Event> events` from the read, in order.

### `sse.History`

Opaque [bounded event history](api/sse.md#keep-a-bounded-history) with
a publisher name, count and byte limits. Keep the result of each
successful `sse.publish`.

### `sse.Retention`

The oldest starting position is `text before` and the newest event ID
is `text latest`. Current usage is `int events` and `int bytes_used`.

### `sse.Replay`

The encoded `bytes data` contains `int count` ordinary events or a
single reset when `bool reset` is true. Use `text cursor` after processing
the whole page. A true `bool more` means the snapshot has another page.

### `webapp.Location`

A parameter comes from a `Path` segment, `Query` pair, URL-encoded `Form` field or `Json` object member. Use one location per name.

### `webapp.Format`

Parse a bounded `String`, a decimal `Unsigned` integer, or a `Boolean` spelled `true` or `false`.

### `webapp.Param`

A unique `text name`, `webapp.Location location`, `webapp.Format format`, `bool required` and inclusive `int minimum` and `int maximum`. For strings the bounds count Unicode scalars.

### `webapp.Endpoint`

A `webapp.Route route` and `list<webapp.Param> params` share an encoded `int body_limit` in bytes. Set the limit to zero for endpoints without a body. Choose one body format per endpoint.

### `webapp.Schema`

A checked [JSON shape](api/webapp.md#send-nested-records-and-lists) for a scalar, array or closed object. Build one with `webapp.json_scalar`, `webapp.json_array` or `webapp.json_object`.

### `webapp.Member`

A `text name`, a `bool required` flag and a `webapp.Schema schema` for a child in a closed JSON object.

### `webapp.Document`

A `text argument` names the string holding one JSON body. The `webapp.Schema schema`, `int byte_limit` and `int value_limit` govern validation on both sides.

### `webapp.Room`

An ordered [message history](api/webapp.md#resume-a-shared-document) with one cursor per live connection. Keep the new state returned by each change.

### `webapp.RoomLimits`

Bound live connections with `int readers`, retained messages with `int messages`, unacknowledged edits per connection with `int pending` and retained payload bytes with `int bytes_limit`.

### `webapp.RoomCursor`

The generation name `text stream` and last applied edit `int sequence` identify a position. Zero comes before the first message.

### `webapp.RoomState`

The oldest valid resume position is `webapp.RoomCursor before`. The end of the history is `webapp.RoomCursor latest`. The counters `int messages`, `int bytes_used` and `int readers` describe retained edits, retained payload bytes and live connections.

### `webapp.RoomReader`

The public `text name` identifies a subscriber. Keep its handle to distinguish a reconnect from an older connection with the same name.

### `webapp.RoomUpdate`

A publication returns the next `webapp.Room state`, the new message's `webapp.RoomCursor cursor` and the retired connections in `list<webapp.RoomReader> dropped`.

### `webapp.RoomPage`

Read `list<text> messages` starting immediately after `webapp.RoomCursor after` and resume at `webapp.RoomCursor cursor`. The flag `bool more` reports whether the current history contains another page.

### `webapp.RoomDelivery`

The `webapp.RoomPage page` is the offered batch. After the client confirms the batch, pass the entire delivery to `room_ack` on the server.

### `webapp.Service`

A checked set of [endpoints](api/webapp.md#share-a-typed-endpoint-with-a-client) for constructing requests, matching routes and producing a description.

### `webapp.Arguments`

Three name-indexed collections hold the values for one call. Use `map<text, text> strings`, `map<text, int> numbers` and `map<text, bool> flags`. Absence differs from a supplied empty string, zero or false.

### `webapp.Request`

A transport-independent `text method`, `text path`, raw `text query`, content type `text media` and encoded `text body`. The path omits the query. Both omit the separating question mark.

### `webapp.Call`

A resolved endpoint's `text name` and typed `webapp.Arguments args`. Obtain a validated call with `webapp.receive` or `http.bind_service`.

### `webapp.Response`

A [response schema](api/webapp.md#validate-json-requests-and-responses) pairs a final `int status` with a nonblank `text description`, an ordered `list<webapp.Param> fields` and an encoded `int body_limit` in bytes. Use an empty field list and zero limit for an empty reply or to attach a [document](api/webapp.md#send-nested-records-and-lists) to this status.

### `webapp.Reply`

A final `int status`, content type `text media` and UTF-8 `text body` carry a response before transport or after reading it. Use `webapp.reply` to validate outgoing arguments and `webapp.decode_reply` to check incoming data.

### `webapp.Route`

A route has a unique `text name`, an uppercase `text method` and a `text pattern` such as `/items/:id`.

### `webapp.Router`

A checked [routing table](api/webapp.md) containing the patterns and a reverse index by name.

### `webapp.Status`

Dispatch returns `webapp.Status::Found`, `NotFound`, `MethodNotAllowed` or `Options`. An explicit OPTIONS route returns `Found`.

### `webapp.Match`

A `webapp.Status status`, `text name`, decoded `map<text, text> params` and sorted `list<text> allowed`. Only `Found` has a name and parameters.

### `webapp.RangeKind`

Select `webapp.RangeKind::Whole`, `Partial` or `Unsatisfiable` for the response to a byte range request.

### `webapp.ByteRange`

A `webapp.RangeKind kind` and byte offsets `int start` and `int end`. The end is exclusive.

### `html.Captions`

One [WebVTT track](api/html.md#play-a-recording) has a `text language` tag, `text label`, local `text address` and `bool selected` for the default track.

### `html.Markup`

A fragment built with [HTML functions](api/html.md). Use `html.render` when writing its contents to a file or HTTP response.

### `devices.Timer`

A one-shot or periodic timer on a wrapping 32-bit clock.

### `devices.Poll`

The updated `devices.Timer timer`, elapsed period `int count` and `option<int> remaining` ticks to the next deadline. A completed one-shot has no deadline.

### `devices.Button`

A debouncer with an active level and a candidate transition. Supply the next electrical sample with `devices.sample`.

### `devices.Press`

The next `devices.Button button`, stable `bool down`, edge flags `bool pressed` and `bool released`, and `int duration` of the current or just-released press in ticks.

### `devices.Turn`

A rotary encoder reports `devices.Turn::Still`, `Forward` or `Reverse`.

### `devices.Encoder`

Current phase and accumulated partial steps for two quadrature lines.

### `devices.Rotation`

The next `devices.Encoder encoder`, resulting `devices.Turn turn` and `bool missed` for an ambiguous two-bit jump.

### `devices.Calibration`

A checked list of raw sensor readings and corresponding output values in increasing input order.

### `devices.Filter`

A bounded rolling sample window with a running sum.

### `devices.Summary`

Window statistics with `int count`, `int minimum`, `int maximum`, `int mean` and `int median`. The mean and median round to the nearest integer, with ties rounded up.

### `sensors.Precision`

Choose `Low`, `Medium` or `High` when planning a single SHT3x or SHT4x reading.

### `sensors.Plan`

Send the commands in `list<bytes> writes` in order. Wait `int wait_us` microseconds. If the `bytes select` register pointer is present, send it before the burst read of `int size` bytes.

### `sensors.Climate`

A checked reading with `f64 celsius` and relative humidity in percent as `f64 humidity`.

### `sensors.Probe`

A 1-Wire thermometer returns `f64 celsius`, the resolution in `int bits` and signed alarm thresholds `f64 low` and `f64 high` in degrees Celsius.

### `sensors.Calibration`

Opaque factory coefficients from a particular BMP280 or BME280. Keep these with the device that supplied them.

### `sensors.Environment`

A compensated temperature `f64 celsius` with `option<f64> pascals` for pressure and `option<f64> humidity` in percent. Skipped channels have no value.

### `sensors.SamplePair`

The board tags each pair with `int sequence` and `int millis`. The inputs are `int a` and `int b`. Acquisition takes `int micros` microseconds and the period is `int interval` milliseconds. The flags are `bool late`, `bool resumed`, `bool demo` and `bool input_error`. See the [board packet layout](boards.md#capture-two-channels).

### `sensors.Observation`

`sensors.SamplePair sample` contains the raw pair. `bool start` marks the first reading of a run and `int run_ms` counts milliseconds from that point. `option<int> missing` gives the number of skipped readings since the previous pair when the forward distance is known. `none` means the reader cannot infer the gap.

### `sensors.TraceReader`

Opaque state for one serial input. Pass `next` to the next [streaming call](api/sensors.md#process-a-serial-stream).

### `sensors.TraceBatch`

Keep `sensors.TraceReader next` and inspect `list<sensors.Observation> readings`. Each call reports four counts. `int invalid` counts bad framing or fields, `int oversized` counts packets beyond the configured size, `int corrupt` counts checksum mismatches and `int duplicates` counts adjacent repeats of an identical pair.

### `wire.Format`

Use `wire.Format::Cobs` for zero-delimited packets or `wire.Format::Slip` for SLIP with an END marker.

### `wire.Decoder`

A serial frame reader with a format, maximum payload size, optional checksum and bounded pending bytes.

### `wire.Batch`

One read returns `wire.Decoder next`, `list<bytes> frames` in receive order, and the counts `int invalid`, `int oversized` and `int corrupt` for the current chunk.

### `packet.Ethernet`

An [Ethernet II frame](api/packet.md#send-and-receive-a-datagram) with `bytes destination`, `bytes source`, `option<int> vlan` for an 802.1Q tag, `int ethertype` and `bytes payload`.

### `packet.Arp`

An [ARP message](api/packet.md#answer-arp-and-ping) for IPv4 over Ethernet with `int operation`, `bytes sender_mac`, `bytes sender_ip`, `bytes target_mac` and `bytes target_ip`.

### `packet.Ipv4`

An [IPv4 packet](api/packet.md#send-and-receive-a-datagram) with `int dscp`, `int ecn`, `int identification`, `bool dont_fragment`, `bool more_fragments`, `int fragment_offset` in bytes, `int ttl`, `int protocol`, `bytes source`, `bytes destination`, `bytes options` and `bytes payload`.

### `packet.Ipv6`

An [IPv6 packet](api/packet.md#inspect-a-tcp-handshake) with `int traffic_class`, `int flow_label`, `int next_header`, `int hop_limit`, `bytes source`, `bytes destination` and `bytes payload`.

### `packet.Udp`

A [UDP datagram](api/packet.md#send-and-receive-a-datagram) with `int source_port`, `int destination_port` and `bytes payload`.

### `packet.Tcp`

A [TCP segment](api/packet.md#inspect-a-tcp-handshake) with `int source_port`, `int destination_port`, `int sequence`, `int acknowledgment`, the 12-bit `int flags`, `int window`, `int urgent`, `bytes options` and `bytes payload`.

### `packet.TcpOption`

A [TCP option](api/packet.md#inspect-a-tcp-handshake) with `int kind` and its `bytes data`.

### `packet.Icmp`

An [ICMP or ICMPv6 message](api/packet.md#answer-arp-and-ping) with `int kind`, `int code`, the 32-bit `int rest` of the header and `bytes payload`.

### `packet.Record`

One frame in a [pcap capture](api/packet.md#split-and-capture-fragments) with `int seconds`, `int fraction`, `int original_length` and `bytes data`.

### `packet.Capture`

A [pcap capture](api/packet.md#split-and-capture-fragments) with `int link_type`, `int snap_length`, `bool nanoseconds` and `list<packet.Record> records`.

### `modbus.Table`

Choose `modbus.Table::Coils` for writable bits, `Discrete` for input bits, `Holding` for writable registers or `Inputs` for input registers.

### `modbus.Query`

A request has `int code`, `modbus.Table table`, `int first`, `int count`, `int target` and `list<int> values`. A combined operation has a separate write target and read span. The values of a mask query are the keep and replacement masks.

### `modbus.Reply`

A response carries `int code`, `option<int> exception` and `list<int> values`. The code is the original function, including when the device reports a fault.

### `modbus.Bank`

The four zero-based tables are `list<int> coils`, `list<int> discrete`, `list<int> holding` and `list<int> inputs`. Each word is an unsigned 16-bit value. Each bit is 0 or 1.

### `modbus.Change`

A simulation step returns `modbus.Bank next` and the outgoing `bytes response` without a transport header.

### `modbus.Frame`

Both transports carry `int unit_id` and `bytes pdu`. The `option<int> transaction` is present for TCP and absent for RTU.

### `modbus.Decoder`

Opaque state for a TCP stream. Keep one per connection.

### `modbus.Batch`

A TCP read yields `modbus.Decoder next` and `list<modbus.Frame> frames` in arrival order.

### `modbus.Serial`

Opaque state for an RTU receiver. Keep one per serial line.

### `modbus.SerialStep`

Use `modbus.Serial next` for the following bytes. The previous packet appears as `option<modbus.Frame> frame` at a separator. The flag `bool discarded` reports a malformed packet at that boundary.

### `modbus.Gateway`

Opaque queue and RTU receiver for one line. Keep one current state and advance it using [the gateway operations](api/modbus.md#share-a-serial-line).

### `modbus.GatewayStatus`

`int queued` excludes the active exchange. `option<int> active` holds its ticket. `bool waiting` means the UART finished transmitting. `bool paused` requires explicit recovery. `int quiet_us` and `int remaining_us` count the outstanding silence and response budgets.

### `modbus.Dispatch`

Send `bytes wire` once on the RTU port. Report completion or failure with `int ticket`. Tickets belong to one gateway lifetime.

### `modbus.Delivery`

Write the entire Modbus TCP message in `bytes wire` to session `int client`.

### `modbus.GatewayStep`

Keep `modbus.Gateway next`. At most one of `option<modbus.Dispatch> send` and `option<modbus.Delivery> reply` contains work. `bool discarded` reports ignored bytes or a rejected serial frame.

### `mqtt.Kind`

One of `mqtt.Kind::Connect`, `ConnAck`, `Publish`, `PubAck`, `PubRec`, `PubRel`, `PubComp`, `Subscribe`, `SubAck`, `Unsubscribe`, `UnsubAck`, `PingReq`, `PingResp` and `Disconnect`.

### `mqtt.Message`

A publication has `text topic`, `bytes payload`, `int qos` and `bool retain`.

### `mqtt.Options`

Connection settings have `text client_id`, `bool clean`, `int keep_alive` in seconds, `option<text> username`, `option<bytes> password` and `option<mqtt.Message> will`.

### `mqtt.Packet`

A decoded packet has `mqtt.Kind kind`, `int id`, `bool duplicate`, `bool session_present`, `option<mqtt.Options> connection`, `option<mqtt.Message> message`, `list<(text, int)> filters` and `list<int> codes`. Unused fields hold zero, false, an empty list or no value. Each subscription pairs its filter with the requested QoS. Unsubscriptions use zero. Connection and subscription results appear in `codes`.

### `mqtt.Decoder`

A packet reader with a maximum remaining length and any incomplete header or body from previous reads.

### `mqtt.Batch`

The next `mqtt.Decoder next` and `list<mqtt.Packet> packets` in wire order.

### `mqtt.Phase`

A client can be `mqtt.Phase::Connecting`, `Online` or `Closed`.

### `mqtt.Client`

An in-memory MQTT 3.1.1 session. Keep its snapshots private because they can hold credentials and pending publications.

### `mqtt.Step`

Use `mqtt.Client client` for the next operation. Send `list<bytes> writes` in order. Consume `list<mqtt.Message> deliveries`, `int issued` for a new outgoing request and `int completed` for a completed request. Zero means no identifier.

### `packed.Layout`

An opaque validated record description. Use `packed.name`, `packed.size` and `packed.fields` to inspect it. Nested layouts include their dependencies so `packed.emit` can generate a complete source file.

### `packed.Field`

Read `text name` (including the path for a nested field), `int offset` in bytes from the outer record, `int first` within the first byte, `int width` in bits per element, `bool little` for low-bit-first order, `bool signed` for two's complement, `int count` and `bool repeated` for a declared array. A one-element array keeps `repeated` true.

### `source.Kind`

`Name`, `Integer`, `Real`, `Quoted` or `Symbol`. The numeric variants describe a candidate spelling before range checking.

### `source.Token`

Read `source.Kind kind`, `text word`, `int start`, `int end`, `int line` and `int column`. The byte range is half open. Locations start at one.

### `source.Section`

Read `int first` and `int end`. These are token indices with an exclusive end.

### `source.Change`

`int start` and `int end` select a byte range. `text replacement` supplies the new text.

### `firmware.Region`

`int address` selects the first byte. `bytes data` contains the consecutive payload.

### `firmware.Memory`

A checked collection of disjoint address ranges, optionally with a start address. Inspect with `firmware.regions`, `firmware.entry` and `firmware.size`.

### `firmware.Uf2`

Read `firmware.Memory image` and `option<int> family` after decoding a UF2 file.

### `arduino.Board`

`Uno`, `Nano`, `Duemilanove168` and `Mega2560` select classic 16 MHz AVR boards.

### `arduino.Profile`

Read `text chip`, `int clock_hz`, `int flash`, `int ram`, `int eeprom`, `int digital` and `int analog`. Capacities are in bytes and pin counts include digital aliases for analog pins.

### `arduino.Pin`

Read `int input` for the PIN register's data-space address, `int bit` for its bit number and `bool pwm` for timer support.

### `arduino.PinUse`

Read `text pad` for the physical name such as `D14/A0` or `A6`. The clock leaves this field empty. Read `text role` for the function of the pin, `text timer` for the timer name or empty text and `text operation` for the host function. The integers `int source`, `int line` and `int column` identify the first site starting at one.

### `arduino.Serial`

Read `int divider` for the UART baud register, `bool double_speed` for the U2X bit and `int actual` for the rounded baud rate.

### `arduino.Program`

Read `arduino.Board target`, `bytes flash`, `int static_ram` and `int stack`. The stack estimate includes return addresses and saved expression values.

### `arduino.Wiring`

Read `arduino.Board target`, `list<arduino.PinUse> uses` in source order, `list<text> conflicts` for possible sharing and `list<int> free_pwm` for available digital PWM pin numbers in ascending order. Construct a report with [`arduino.plan_pins`](api/arduino.md#plan-a-wiring-layout).

### `buffer.Patch`

An `int offset` and `bytes data` to store beginning at that byte. An empty patch needs a valid offset.

### `buffer.Writer`

A sequence of immutable byte chunks and a total size limit. Obtain one with `buffer.writer`. Each successful append returns the updated writer.

### `elf.Member`

An archive entry has a `text name` and its `bytes data`, without name prefixes or alignment bytes.

### `elf.Part`

An object section with `text name`, `int flags`, `int alignment`, `bytes data` and `int zero_fill`. Use either stored bytes or a zero-filled reservation.

### `elf.Object`

An ELF file with checked header and table extents. Inspect section contents and decode symbols and relocations on demand.

### `elf.Header`

Identification fields `int bits`, `bool little` and `int abi`, followed by `int kind`, `int machine`, `int entry` and `int flags`.

### `elf.Segment`

A program header supplies `int kind`, `int flags`, `int offset`, virtual `int address`, `int physical`, `int file_size`, `int memory_size` and `int alignment`.

### `elf.Section`

A `text name` and the section header fields `int kind`, `int flags`, `int address`, `int offset`, `int size`, `int link`, `int info`, `int alignment` and `int stride`. The stride is the entry size for tables.

### `elf.Symbol`

A `text name` with `int binding`, `int kind`, `int visibility`, `int section`, `int value` and `int size`. A zero section index denotes an undefined symbol.

### `elf.Relocation`

A section index `int target`, `int offset`, symbol index `int symbol`, machine-specific `int kind` and `option<i64> addend`. REL stores the addend in the target bytes. RELA supplies it explicitly.

### `elf.Mapping`

A virtual `int address`, program `int flags`, `bytes initialized` and trailing `int zero_fill`. Count the tail in bytes.

### `elf.Plan`

An `int entry` address, total mapped `int size` and `list<elf.Mapping> mappings` in ascending virtual address order. Gaps do not count towards size.

### `pe.Section`

An input section with `text name`, relative `int address`, virtual `int size`, `bool executable`, `bool writable` and initial `bytes data`.

### `pe.Region`

An output section gives the `text name`, relative `int address`, in-memory `int size`, file `int offset`, `int stored` bytes and `int flags`.

### `pe.Header`

The `int machine`, `int bits`, `int subsystem`, preferred `int base`, relative `int entry`, `int image_size`, `int header_size`, section `int alignment` and `int file_alignment`.

### `pe.Executable`

A checked PE32 or PE32+ image. Resolve initialized ranges with `pe.offset`.

### `uefi.Options`

Sizes in bytes for `int workspace`, `int stack` and `int map_capacity`, plus `bool emulator` to enable the QEMU debug and exit ports. Start with `uefi.defaults`.

### `uefi.Devices`

The [exception linker](api/uefi.md#link-an-exception-handler) selects the entry with `bool serial`, `bool ata`, `bool timer`, `bool keyboard` and `bool mouse`.

### `uefi.Kernel`

A linked freestanding program, ready to embed in an EFI application. Reuse it with different resources and memory settings.

### `uefi.Function`

A linked function covers `int size` bytes starting at `int offset` from the image base. Its display label is `text name`.

### `uefi.Summary`

The relative `int entry` address, byte sizes for `int code`, `int constants` and `int globals`, and the number of absolute pointer `int relocations`. Code and constant sizes include page padding.

### `disk.Partition`

A GPT slot numbered from one, with type and unique GUIDs, a UTF-16 name, a starting sector, a sector count and 64 attribute bits.

`int slot` · `text kind` · `text id` · `text name` · `int start` · `int sectors` · `int attributes`

### `disk.Volume`

A partition and its initial contents for `disk.build`. The writer fills unused bytes with zeros.

[`disk.Partition partition`](#diskpartition) · `bytes content`

### `disk.Legacy`

One of the four primary MBR slots. The partition type is a byte. Sector addresses count from the beginning of the image.

`int slot` · `int kind` · `int start` · `int sectors` · `bool active`

### `disk.Header`

Disk identifier, logical sector size in bytes, total sector count and inclusive usable sector bounds. The final flags indicate which copies passed validation and whether the MBR protects the whole disk.

`text id` · `int sector_size` · `int sectors` · `int first` · `int last` · `bool primary` · `bool backup` · `bool protective`

### `disk.Drive`

An in-memory disk with at least one valid GPT copy. Inspect it through `disk.header`, `disk.partitions` and `disk.content`.

### `initrd.Source`

One file or directory for `initrd.build`. Permissions use the low nine bits. The modification time counts seconds since the Unix epoch.

`text name` · `bool directory` · `int permissions` · `int modified` · `bytes data`

### `initrd.Entry`

One normalized archive name and its metadata. Size counts bytes. The final flag indicates an additive checksum.

`text name` · `bool directory` · `int permissions` · `int modified` · `int size` · `int inode` · `int uid` · `int gid` · `bool checked`

### `initrd.Archive`

A validated cpio archive and its name index. Use `initrd.entries`, `initrd.stat` and `initrd.read` to inspect it.

### `devicetree.Tree`

A validated [flattened devicetree](api/devicetree.md) with its header, memory reservations, nodes in document order and their properties. Its fields are private; use `devicetree.find`, `devicetree.property` and the other operations to inspect it.

### `devicetree.Header`

The blob version, the oldest version it remains compatible with, the physical ID of the boot CPU and the total size in bytes.

`int version` · `int last_compatible` · `int boot_cpu` · `int size`

### `devicetree.Entry`

One node for `devicetree.encode`, named by its canonical path, with properties in output order.

`text path` · `list<devicetree.Property> properties`

### `devicetree.Property`

A property name and its raw value. Decode cells and string lists with `devicetree.cells` and `devicetree.strings`.

`text name` · `bytes value`

### `devicetree.Region`

A physical address and a size in bytes, from a memory reservation or a decoded `reg` property.

`int address` · `int size`

### `multiboot.Info`

Validated [Multiboot2 boot information](api/multiboot.md) with its tags and the decoded modules, memory map and framebuffer. Its fields are private; use `multiboot.tags`, `multiboot.memory_map` and the other operations to inspect it.

### `multiboot.Tag`

One boot information tag type and its body, without the 8-byte type and size prefix.

`int kind` · `bytes body`

### `multiboot.Module`

A module that the loader placed at physical addresses from `start` up to, but not including, `end`, with its command line.

`int start` · `int end` · `text command`

### `multiboot.Region`

A memory map entry: a physical address, a size in bytes and its type, where 1 is available RAM.

`int address` · `int size` · `int kind`

### `multiboot.BasicMemory`

The KiB of memory below 640 KiB and above 1 MiB from the legacy basic memory tag.

`int lower` · `int upper`

### `multiboot.Framebuffer`

A linear framebuffer: physical address, bytes per row, size, bits per pixel and type, with RGB channel positions and widths or an indexed palette of `0xRRGGBB` values.

`int address` · `int pitch` · `int width` · `int height` · `int bpp` · `int kind` · `list<int> channels` · `list<int> palette`

### `multiboot.HeaderTag`

One image header tag type, its optional flag and its body, without the 8-byte prefix.

`int kind` · `bool optional` · `bytes body`

### `multiboot.Header`

An image header found by `multiboot.find_header`: its byte offset in the file, the architecture and its tags.

`int offset` · `int architecture` · `list<multiboot.HeaderTag> tags`

### `psf.Font`

A validated [PC Screen Font](api/psf.md) with its glyph size, glyph bitmaps and optional Unicode table. Its fields are private; use `psf.glyph`, `psf.row`, `psf.lookup` and the other operations to inspect it.

### `tar.Archive`

A validated [tar archive](api/tar.md) with its entries, the offsets of their data and an index of member names. Its fields are private; use `tar.entries`, `tar.read` and the other operations to inspect it.

### `tar.Entry`

One member's normalized relative name, kind, permission bits, owner IDs, data size, modification time in seconds since the Unix epoch, link target, owner names and device numbers.

`text name` · `text kind` · `int mode` · `int uid` · `int gid` · `int size` · `int modified` · `text link` · `text user` · `text group` · `int major` · `int minor`

### `tar.Member`

An entry and its data for `tar.encode`. Only files carry data.

`tar.Entry entry` · `bytes data`

### `fat.Source`

One relative name and its contents for `fat.build`. A directory must have empty data. Missing parent directories are created automatically.

`text name` · `bool directory` · `bytes data`

### `fat.Volume`

A FAT12, FAT16 or FAT32 volume with validated geometry and a selected allocation table. Use `fat.check` to inspect the whole directory tree.

### `fat.Geometry`

A decoded BIOS parameter block. Sector and cluster sizes count bytes. Reserved, hidden and table sizes count sectors. The volume label here comes from the extended boot record.

`int bits` · `int sector_size` · `int cluster_size` · `int sectors` · `int clusters` · `int reserved` · `int copies` · `int fat_sectors` · `int root_cluster` · `int root_entries` · `int hidden` · `int serial` · `text label`

### `fat.Entry`

A file or directory, with a display name, an 8.3 alias and raw attributes. The cluster is the first in the chain. Size counts bytes of file data.

`text name` · `text alias` · `bool directory` · `int attributes` · `int cluster` · `int size`

### `fat.Report`

Totals for the reachable files and directories, including the root. `bytes_used` counts file payloads. The last four fields count clusters. Lost clusters are allocated but unreachable.

`int files` · `int directories` · `int bytes_used` · `int allocated` · `int free` · `int bad` · `int lost`

### `avi.Video`

A [video stream](api/avi.md) with a rational frame rate and an image codec. Uncompressed RGB codecs include the bit depth and row order.

`text codec` · `int width` · `int height` · `int rate` · `int scale`

### `avi.Pcm`

The sample rate, channel count and precision of an [AVI audio stream](api/avi.md).

`int rate` · `int channels` · `int bits` · `int valid_bits` · `int channel_mask`

### `avi.Header`

An [AVI directory](api/avi.md) with public formats, frame count and movie bounds. Stream identifiers are private.

`avi.Video video` · `option<avi.Pcm> audio` · `int frames` · `int start` · `int end`

### `avi.Packet`

A read-only [AVI packet](api/avi.md) with absolute offsets.

`text kind` · `int offset` · `int size` · `int next`

### `avi.Chunk`

The stream kind and unpadded size of a planned [AVI payload](api/avi.md).

`text kind` · `int size`

### `avi.Envelope`

The buffers to write before and after a sequence of [AVI chunks](api/avi.md).

`bytes header` · `bytes index`

### `autodiff.Graph`

An ordered [graph of tensor operations](api/autodiff.md). Begin with `autodiff.graph` and give each result a unique name.

### `autodiff.Trace`

The values needed for differentiation, including the requested output and information to reproduce training masks. Use `autodiff.run` or `autodiff.train`.

### `autodiff.Gradients`

The derivatives of a scalar loss or a seeded output with respect to recorded values. Look up an individual derivative with `autodiff.gradient`.

### `autodiff.Gates`

Graph names for the input and recurrent matrices, `text weight_ih` and `text weight_hh`, and their two bias vectors, `text bias_ih` and `text bias_hh`. See [recurrent layers](api/autodiff.md#carry-state-across-a-stream) for row order.

### `autodiff.Carry`

`tensor.Tensor hidden` holds the last hidden value for each row. `option<tensor.Tensor> cell` holds the corresponding LSTM cell state or `none` for a GRU.

### `autodiff.Adam`

Current parameters, two moment estimates per weight and a count of completed updates. Construct with `autodiff.adam` or restore with `autodiff.resume`.

### `neural.Network`

A [dense predictor](api/neural.md) with validated widths, activation and finite parameters. Use `neural.initialize`, `neural.from_parameters` or `neural.decode`.

### `neural.Activation`

Select `neural.Activation::Relu`, `Tanh`, `Sigmoid` or `Linear` for all hidden layers.

### `neural.Loss`

Choose `neural.Loss::Squared` for regression or `neural.Loss::CrossEntropy` for categorical probability targets.

### `neural.Gradient`

The scalar `f64 loss`, derivatives `list<f64> parameters` in network order and input derivatives `tensor.Tensor inputs`.

### `neural.Trainer`

A network, two Adam moment vectors and a step counter. Use [checkpoints](api/neural.md#resume-a-shuffled-epoch) for continued training.

### `neural.Scaler`

Per-feature training means and population standard deviations. Use `neural.fit_scaler` before processing held-out rows.

### `hdf5.Archive`

A classic [HDF5 file](api/hdf5.md) with a checked dataset directory. The fields are private. Use `hdf5.entries` or `hdf5.stat` for the public metadata.

### `hdf5.Entry`

One read-only dataset in an [HDF5 archive](api/hdf5.md). The name is its absolute path, `dtype` is an integer code such as `U32` or a floating-point code such as `F64`, and the offset and size count bytes. For chunked datasets the offset is zero and the size is the uncompressed byte count without padding.

`text name` · `text dtype` · `list<int> shape` · `bool little_endian` · `int offset` · `int size`

### `safetensors.Source`

One [model entry](api/safetensors.md) ready to write. Pass a shape and a little-endian payload or use `safetensors.source` for a floating-point tensor.

`text name` · `text dtype` · `list<int> shape` · `bytes data`

### `safetensors.Entry`

A directory entry. Offset and size count payload bytes. Count measures elements.

`text name` · `text dtype` · `list<int> shape` · `int offset` · `int size` · `int count`

### `safetensors.Archive`

A checked directory, text metadata and the original file bytes. Use `safetensors.parse` and then `safetensors.read` or `safetensors.read_slice`.

### `tokenizer.Vocabulary`

A [byte pair vocabulary](api/tokenizer.md) with 256 single-byte pieces and ordered merge rules. Use `tokenizer.size` for the number of token IDs and `tokenizer.piece` for one token’s bytes.

### `tokenizer.Token`

A span returned by `tokenizer.spans`. Read the token number `int id`, inclusive byte offset `int start` and exclusive byte offset `int end`. A token boundary can be inside a UTF-8 character.

### `tokenizer.Decoder`

The incomplete UTF-8 prefix from `tokenizer.feed`. Keep this state until all IDs arrive, then check `tokenizer.finish`.

### `tracing.Filter`

[Tracing rules](api/tracing.md) store the default verbosity in `text level`.
The `map<text, text> targets` field maps each target prefix to its maximum verbosity.

### `tracing.Span`

A [timed operation](api/tracing.md#follow-a-request) uses `int id` and
`int parent` to describe nesting. A root has parent ID zero. The labels
are `text target`, `text level` and `text name`. Record `int start` using
a shared clock and put any extra attributes in `map<text, text> fields`.

### `transformer.Config`

A [decoder configuration](api/transformer.md). The constructor takes `int vocabulary`, `int context`, `int width`, `int heads`, `int layers`, `int hidden` and `f64 dropout` in that order.

### `transformer.Model`

A checked configuration and named weights. Use `transformer.config` and `transformer.weights` to inspect them.

### `transformer.QuantizedModel`

An inference model with [grouped four-bit or eight-bit weights](api/transformer.md#run-a-compressed-decoder). Read its configuration with `transformer.quantized_config` and its matrices with `transformer.quantized_weights`.

### `transformer.Plan`

A reusable computation graph for a configuration, sequence length and selected output positions. The model, batch and labels are inputs to each run.

### `transformer.Adapter`

A [decoder tuning session](api/transformer.md#fine-tune-a-decoder) with a fixed base model, a plan and named low-rank factors. Read the factors with `transformer.adapter_weights` and the update count with `transformer.adapter_steps`.

### `transformer.Batch`

One decoder and a bounded pool of key and value pages for [several prompts](api/transformer.md#share-a-prompt-between-requests). Create a batch with `transformer.batch` or `transformer.quantized_batch` and pass the returned state into the next operation.

### `transformer.BatchInfo`

A snapshot from [`transformer.batch_info`](api/transformer.md#share-a-prompt-between-requests). `int sequences` and `int tokens` count live requests and their logical tokens. `int page_size` is in tokens. `int capacity`, `int allocated`, `int occupied` and `int shared` count pages, with each shared page counted once.

### `transformer.Cache`

A decoder’s saved keys and values for a single prompt. Read the token count with `transformer.length` and the latest scores with `transformer.logits`.

### `tensor.Image3x3`

An opaque [F32 image](api/tensor.md#apply-f32-filters-to-image-rows) prepared for filtering. Choose `tensor.image3x3_f32` for zero padding or `tensor.valid_image3x3_f32` for complete windows. Share the result across output rows and banks of filters.

### `tensor.Kernel3x3`

A reusable bank of [F32 weights](api/tensor.md#apply-f32-filters-to-image-rows) for spatial cross-correlation. `tensor.kernel3x3_f32` checks the input layout and stores adjacent output coefficients together.

### `tensor.Conv2d`

[Convolution settings](api/tensor.md#reconstruct-an-image) for both directions. The stride and dilation pairs are in row, column order. Each side has its own padding.

`int stride_y` · `int stride_x` · `int dilation_y` · `int dilation_x` · `int top` · `int bottom` · `int left` · `int right` · `int groups`

### `tensor.View`

A [read-only tensor window](api/tensor.md#crop-a-batch-without-copying-pixels) that retains a dense tensor, an origin and a layout. Its logical order can skip, repeat, reverse or transpose the original values. Ask for `tensor.view_shape` before indexing.

### `tensor.Entry`

One [sparse coordinate](api/tensor.md#aggregate-sparse-features) with `int row`, `int column` and `f64 value`. Coordinates are zero-based.

### `tensor.Sparse`

A [compressed row matrix](api/tensor.md#aggregate-sparse-features) with positive dimensions and private row offsets, sorted column indices and finite nonzero values. `tensor.sparse_entries` returns its canonical coordinates.

### `tensor.VectorKey`

A document identity with `text collection` and `text id`. Ordered by collection and then ID.

### `tensor.Embedding`

A `tensor.VectorKey key` paired with the original rank-one `tensor.Tensor vector`.

### `tensor.Neighbor`

One [search match](api/tensor.md#search-local-embeddings) with `tensor.VectorKey key` and `f64 cosine`.

### `tensor.VectorIndex`

A fixed-width set of keyed vectors and their unit directions. Inspect it with `tensor.vector_shape` and [save the original rows](api/safetensors.md#save-a-vector-index).

### `tensor.AffineI8`

A [flat signed byte array](api/tensor.md#store-f32-weights-as-signed-bytes) with `bytes codes`, `f32 scale` and `i8 zero_point`. Each code occupies one byte. Store the shape separately.

### `tensor.Quantized`

A [packed matrix](api/tensor.md#store-weights-in-four-or-eight-bits) with one scale per group of columns. Use `tensor.quantized_shape` for the original dimensions and `tensor.quantized_codes` and `tensor.quantized_scales` for the stored values.

### `tensor.Tensor`

A [dense array](api/tensor.md) with a private shape and finite double-precision values. Use `tensor.shape` and `tensor.data` for snapshots. Index it with one unsigned integer per axis.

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

### `pcm.Level`

One [audio measurement](api/pcm.md#measure-short-peaks) covers frames from `int first` up to but excluding `int end`. The `f32 low` and `f32 high` extrema and `f64 rms` include every channel.

### `dsp.Section`

A [normalized, stable filter](api/dsp.md#smooth-a-sensor-stream) with up to two delays. Construct one from coefficients or a design function. Use `dsp.coefficients` to inspect it.

### `dsp.Response`

A point on the [frequency response](api/dsp.md#shape-a-stereo-mix). The last two fields give linear gain and phase in radians.

`f64 real` · `f64 imaginary` · `f64 magnitude` · `f64 phase`

### `dsp.Filter`

A [cascade](api/dsp.md#smooth-a-sensor-stream) with independent delays for each channel. Inspect it with `dsp.sections` and `dsp.channels`.

### `dsp.Block`

The state for the next packet and the interleaved output from [double precision filtering](api/dsp.md#smooth-a-sensor-stream).

`dsp.Filter next` · `list<f64> samples`

### `dsp.AudioBlock`

The state for the next packet and the interleaved output from [PCM filtering](api/dsp.md#shape-a-stereo-mix).

`dsp.Filter next` · `list<f32> samples`

### `atlas.Sprite`

A named image with `text name`, `int width`, `int height` and `bytes rgba` in [straight RGBA order](api/atlas.md).

### `atlas.Region`

A pixel rectangle with `int x`, `int y`, `int width` and `int height`. The right and bottom edges are exclusive.

### `atlas.Cut`

A crop with `atlas.Region source` in the original image and `atlas.Sprite sprite` containing the extracted pixels.

### `atlas.Frame`

A named piece of a sheet with `text name` and `atlas.Region region` in sheet coordinates. Place that rectangle at `int left` and `int top` inside the original dimensions `int width` and `int height`.

### `atlas.Options`

Packing limits `int width` and `int height`, per-side margins `int padding` and `int extrude`, alpha threshold `int cutoff` and a flag `bool power_of_two`. [Pack and draw](api/atlas.md#pack-and-draw) explains how the margins affect size.

### `atlas.Sheet`

A checked pixel buffer and frame index from [packing](api/atlas.md#pack-and-draw) or [loading a sheet](api/atlas.md#save-and-load-a-sheet). Use the module functions to read its size, pixels and named frames.

### `vision.Fit`

`Stretch` resizes independently on both axes. `Contain` pads the shorter dimension and `Cover` crops the longer one to preserve proportions.

### `vision.Filter`

`Nearest`, `Bilinear` and `Area` select [sampling rules](api/vision.md#restore-a-mask) for pixels or feature maps.

### `vision.Channels`

`RGB` and `BGR` select three channels in the given order. `Gray` selects one intensity channel.

### `vision.Plan`

An image [placement](api/vision.md#prepare-a-model-input) from `vision.plan`. `int width` and `int height` describe the source. `int columns` and `int rows` describe the output. `vision.Fit fit` determines `int scaled_width` and `int scaled_height` before padding by `int left` and `int top` or cropping at `int crop_x` and `int crop_y`.

### `vision.Bounds`

Four pixel edges in `f64 left`, `f64 top`, `f64 right`, `f64 bottom` order. Right and bottom are exclusive.

### `vision.Detection`

A predicted `vision.Bounds region`, zero-based `int label` and `f64 score` between zero and one.

### `vision.Component`

One connected region of a score plane. `vision.Bounds region` encloses all `int area` pixels. `f64 x` and `f64 y` locate their mean center. `f64 peak` is the highest score inside.

### `vision.Segments`

The `tensor.Tensor labels` plane assigns each retained pixel to an entry in `list<vision.Component> regions`. Zero marks background. Positive labels count from one.

### `vision.Target`

A labeled `vision.Bounds region` and `int label` in the same coordinates and class order as the detections.

### `vision.Assignment`

A pair of zero-based indices, `int detection` and `int target`, with their intersection over union in `f64 overlap`. [Assignment](api/vision.md#select-detections) uses each index at most once.

### `diff.Edit`

One step of an [edit script](api/diff.md) with a `text tag` of `equal`, `delete`, `insert` or `replace` and the half-open ranges `int old_start` to `int old_end` and `int new_start` to `int new_end`.

### `diff.Chunk`

One step of a [three-way merge](api/diff.md#merge-lists) with a `text tag` of `equal`, `ours`, `theirs`, `both` or `conflict` and half-open ranges in the base, ours and theirs lists: `int base_start`, `int base_end`, `int ours_start`, `int ours_end`, `int theirs_start` and `int theirs_end`.

### `diff.Merge`

The [merged text](api/diff.md#merge-two-edited-copies) in `text merged` and the number of conflicts marked in it, `int conflicts`.

### `fuzzy.Match`

A [fuzzy search](api/fuzzy.md#filter-a-list-as-the-user-types) result with the candidate's `int index` in the searched list, its `i64 score` and the ascending scalar `list<int> positions` of the matched pattern.

### `semver.Version`

A [semantic version](api/semver.md) with `int major`, `int minor` and `int patch` numbers and the identifier lists `list<text> pre` and `list<text> build`.

### `semver.Comparator`

One primitive requirement bound with `text op` of `=`, `>`, `>=`, `<` or `<=` and a `semver.Version version`.

### `semver.Requirement`

A parsed [Cargo or npm requirement](api/semver.md#choose-a-dependency-version). Each alternative holds comparators that must all hold. Read them with `semver.comparators`.

### `sketch.Bloom`

A [Bloom filter](api/sketch.md#skip-values-already-seen) with a fixed number of bits and hash probes. Read its shape with `sketch.bloom_size`.

### `sketch.CountMin`

A [Count-Min sketch](api/sketch.md#find-frequent-values): rows of saturating counters and the total of all added counts.

### `sketch.HyperLogLog`

A [HyperLogLog sketch](api/sketch.md#count-distinct-visitors) with `2^precision` registers for estimating distinct values.

### `strokes.Point`

A position `f64 x` and `f64 y`, contact force `f64 pressure` and time `int tick` in the caller's units.

### `strokes.Bounds`

The edges `f64 left`, `f64 top`, `f64 right` and `f64 bottom` in drawing coordinates.

### `strokes.Hit`

The nearest `strokes.Point point`, the zero-based `int segment` and `f64 fraction` along it. `f64 distance` measures travel along the stroke. `f64 gap` measures separation from the query.

### `strokes.Stroke`

An indexed series of [pen samples](api/strokes.md) for one continuous contact. Keep a new stroke for each separate contact.

### `plot.Window`

A half-open [visible range](api/plot.md#inspect-and-move-a-window) with `int total` samples in the recording, `int first` and `int end` indices and `int count` visible samples.

### `plot.Scale`

The finite bounds `f64 low` and `f64 high` and the flag `bool logarithmic`. Use [linear](api/plot.md#draw-a-trace) or [logarithmic](api/plot.md#read-a-logarithmic-scale) coordinates.

### `plot.Mark`

A grid label with `f64 value` and `int pixel` measured down from the top of the plot. See [scale marks](api/plot.md#read-a-logarithmic-scale).

### `plot.Trace`

Finite [samples](api/plot.md#draw-a-trace) with explicit breaks. Projection, measurement and triggers can reuse the same recording.

### `plot.Summary`

The [visible statistics](api/plot.md#measure-a-signal-and-find-triggers) include `int count`, the original indices `int minimum` and `int maximum`, and the values `f64 low`, `f64 high`, `f64 mean`, `f64 rms` and `f64 deviation`.

### `plot.Point`

A [projected sample](api/plot.md#draw-a-trace) with `int index`, `f64 value`, `int x`, `int y`, `bool start` and `bool clipped`. The start flag marks the first point of each continuous segment.

### `plot.Crossing`

The bracketing indices `int left`, `int right` and fractional sample coordinate `f64 position` for a [trigger](api/plot.md#measure-a-signal-and-find-triggers).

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

### `resample.Region`

A rectangle within an input or output image. See [enlarging an RGBA region](api/resample.md#enlarge-an-rgba-region).

`int x` · `int y` · `int width` · `int height`

### `resample.Zoom`

An opaque plan for [enlarging RGBA regions](api/resample.md#enlarge-an-rgba-region). Create it with `resample.zoom` and reuse it across output tiles.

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

### `task.Choice`

The outcome of `task.select_pair`. Exactly one of the two options contains a message or one of the three flags is true. Each option keeps its own message type.

`option<T> left` · `option<U> right` · `bool cancelled` · `bool timed_out` · `bool closed`

### `task.Cancellation`

A shared stop signal created with `task.cancellation`, `task.child` or `task.deadline`. A call to `task.cancel` wakes all current waiters and stays visible to future callers. A child observes its ancestors. Cancelling the child leaves the parent and siblings running.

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

### `cbor.Value`

One opaque [CBOR item](api/cbor.md#encode-and-decode-a-value). Use `cbor.kind` and the matching accessor to inspect it. Equality compares the kind and contents, including map entry order. As with `f64`, a NaN does not equal itself.

### `cbor.Entry`

One entry in a [CBOR map](api/cbor.md#look-up-fields), with `cbor.Value key` and `cbor.Value value`. Keys need not be text.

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

## Database connections and results

### `db.Dialect`

Choose `db.Dialect::Postgres`, `db.Dialect::MySql`, `db.Dialect::SqlServer` or `db.Dialect::SQLite` for the [SQL builders](api/db.md). A dialect controls quoting and parameter markers. It opens no connection.

### `db.Change`

An opaque schema operation with an optional inverse. Return a list of changes from a [project migration](databases.md#migrate-a-project-database) or render them offline with [`db.schema_plan`](api/db.md#review-the-sql).

### `db.Column`

An opaque [column definition](api/db.md#define-a-table) carrying its name, storage type, nullability and default. Use a constructor such as `db.string("title")`.

### `db.Config`

A trusted local endpoint stores `int port`, `text user`, `text database` and `int timeout_ms`. Use [`db.local`](api/db.md#configure-a-loopback-endpoint) to validate settings. Supply credentials separately when connecting.

### `db.Remote`

A TLS endpoint stores `text hostname`, `db.Config config` and `option<bytes> authority`. Use [`db.remote`](api/db.md#choose-a-tls-endpoint) to validate the name, port, account, database, timeout and trust anchor length. Supply a password only to the driver.

### `db.Statement`

The SQL template is `text sql` and the ordered bindings are `list<option<text>> values`. An absent value represents SQL null. Avoid logging bound values.

### `db.Table`

Column labels in `list<text> columns` describe the nullable cells in `list<list<option<text>>> rows`. The count in `int affected` depends on the command and protocol. Read cells by index and name with [`db.cell`](api/db.md#distinguish-missing-data).

### `mysql.Column`

A binary result describes a field with its displayed `text name`, protocol `int type_id` and `bool unsigned` flag. Pass these descriptors in column order to [`mysql.data_row`](api/mysql.md#encode-a-request-and-decode-a-row).

### `mssql.Client`

An opaque HTTP pool, API root and optional bearer credential created by [`mssql.client`](api/mssql.md#read-a-page-and-continue). Reuse this handle across calls to the same service.

### `mssql.Page`

The response has `list<json.Value> items` and an `option<text> after` cursor. Pass the cursor to the same paged search. An absent cursor marks the final page.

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

### `crc.Params`

The [parameters of a CRC](api/crc.md#define-a-custom-crc) in the Rocksoft model: `int width` from 1 through 64, `int poly` without the top x^width term, `int init`, `bool reflect_in`, `bool reflect_out` and `int xorout`. Pass them to `crc.custom` to build a model.

`int width` · `int poly` · `int init` · `bool reflect_in` · `bool reflect_out` · `int xorout`

### `crc.Model`

A [CRC model](api/crc.md#check-a-message) with its name, parameters and lookup table. Get one from `crc.model` or `crc.custom`. Read it with `crc.name`, `crc.params` and `crc.table`.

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

### `url.Network`

A [CIDR block](api/url.md#check-a-cidr-block) with canonical `text text`, the
supplied `url.Ip address`, an `int prefix` in bits and inclusive endpoints
`url.Ip first` and `url.Ip last`.

### `url.Value`

An address parsed with `url.parse`. Keep the value to resolve relative links with `url.resolve` or inspect its host with `url.host`. Use `url.text` for the serialized address.

### `net.Listener`

A TCP listening socket opened by `net.tcp_listen`. Accept raw TCP or plain WebSocket connections with `net.tcp_accept` or `net.ws_accept`.

`text address` · `int port`

### `net.ClientTls`

An opaque client identity created with [`net.client_tls`](api/net.md#require-client-certificates). It binds one certificate chain and key to the exact server name and trust policy. Copies share the same configuration. Check the destination with `net.client_matches`. The handle exposes no fields.

### `net.ServerTls`

A shared server identity created with [`net.server_tls`](api/net.md#accept-tls-connections) or [`net.server_mtls`](api/net.md#require-client-certificates). Certificate replacement preserves the client trust policy. Copies see a successfully replaced certificate on subsequent handshakes. The certificate chain and key have no readable fields.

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

### `http.CachedAsset`

Prepare one asset with [`http.prepare_asset`](api/http.md#serve-precompressed-content).
Its private fields hold a media type, an original byte string, any supplied
encoded copies and a separate strong entity tag for each representation.
Reuse the value across requests with `http.cached_reply`. Replace it when
the content or encoding changes.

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

### `directory_tree.Reader`

An opaque recursive cursor. Copies share a traversal position. Opening a new
reader starts at the root again.

### `directory_tree.Batch`

A batch contains `list<directory_tree.Entry> entries`, `int skipped` failed
observations and `bool finished` indicating the traversal has ended.

### `directory_tree.Entry`

A visited item has native `path path`, `int depth` with the root at zero, and
`text kind` (`directory`, `file`, `symlink` or `other`). Symbolic links are
reported but not followed.

### `temp_space.Directory`

A temporary directory handle. Keep it alive while using paths returned by
`temp_space.directory_path`. Dropping the final copy attempts to remove the original directory.

### `temp_space.File`

A temporary file handle. Keep it alive while using paths returned by
`temp_space.file_path`. Dropping the final copy attempts to remove the original file.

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

### `sqlite_store.Migration`

One [version step](api/sqlite_store.md#upgrade-a-database-in-steps) created by `sqlite_store.migration`. It holds the destination version, schema statements and parameterized changes. Pass ordered steps to `sqlite_store.migrate`.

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

### `lantern.RouteSample`

A [position along a route](api/lantern.md#follow-and-pick-a-spline), its forward direction, the zero-based segment number and the pixel distance along the path.

`lantern.Vec2 point` · `lantern.Vec2 tangent` · `int segment` · `f32 distance`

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
- **Input and sound** · `bool text_input` · `bool preedit` · `bool capture_mouse` · `bool audio` · `f32 volume`
- **Desktop layout** · `bool adaptive` · `bool borderless` · `int min_width` · `int min_height`
- **Drag and resize** · `int drag_width` · `int drag_height` · `int resize_border`

### `lantern.PanelStyle`

A [panel palette](api/lantern.md#edit-a-form-in-a-window) with RGB colors `int surface`, `int ink`, `int muted`, `int border`, `int hover`, `int accent`, `int on_accent`, `int warning` and `int selection`.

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
- **[Input method](api/lantern.md#preview-an-input-method)** · `bool preedit_enabled` · `text preedit` · `int preedit_anchor` · `int preedit_caret` · `bool preedit_changed`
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

### `native.AcpiHeader`

An ACPI description table header. The signature stores the four little-endian ASCII bytes. The length includes the header.

`int signature` · `int length` · `int revision` · `int oem_revision`

### `native.AcpiRoot`

A validated root pointer. The address selects the XSDT when `extended` is true or the RSDT otherwise. The length counts bytes in the pointer itself.

`int revision` · `int length` · `int address` · `bool extended`

### `native.ApicInfo`

The local APIC register address, presence of a legacy interrupt controller, processor counts, number of I/O APICs and number of ISA routing overrides.

`int address` · `bool legacy_pic` · `int processors` · `int enabled` · `int controllers` · `int overrides`

### `native.ApicProcessor`

One local APIC or x2APIC processor record. The ACPI processor UID and hardware ID can differ. A disabled processor may support later activation.

`int uid` · `int id` · `bool x2` · `bool enabled` · `bool online_capable`

### `native.BootTables`

The selected directory address and format, total directory entries, number of copied child tables and used bytes of a [firmware snapshot](kernels.md#capture-firmware-tables).

`int address` · `bool extended` · `int entries` · `int captured` · `int bytes`

### `native.Ecam`

One PCIe configuration window. The physical base is relative to bus zero. Both bus endpoints are inclusive.

`int base` · `int segment` · `int first` · `int last`

### `native.IoApic`

An I/O APIC with a register address and its first global system interrupt.

`int id` · `int address` · `int first`

### `native.IoApicBank`

The [controller and pin](api/native.md#select-an-interrupt-controller-and-processor)
for a global interrupt. The index counts I/O APIC records in firmware order.

`native.IoApic controller` · `int index` · `int inputs` · `int pin`

### `native.IoApicLine`

An [ISA assignment](api/native.md#select-an-interrupt-controller-and-processor).
The selector belongs to `bank.controller` and the destination is `cpu.id`.

`native.IoApicBank bank` · `native.ApicProcessor cpu` · `native.IrqRoute route` · `native.Redirection entry`

### `native.IrqOverride`

An ISA source IRQ and its global system interrupt. Zero flags inherit bus defaults. Polarity 1 is high and 3 is low. Trigger 1 is edge and 3 is level.

`int irq` · `int interrupt` · `int polarity` · `int trigger`

### `native.IrqRoute`

An [ISA route](api/native.md#resolve-isa-interrupt-routes) with the global interrupt and signal settings after applying firmware overrides.

`int source` · `int interrupt` · `bool active_low` · `bool level`

### `native.Redirection`

The [I/O APIC register selector](api/native.md#resolve-isa-interrupt-routes) and two 32-bit halves of a fixed redirection entry.

`int selector` · `int low` · `int high`

### `native.PciBar`

A base address register uses a zero-based slot. The width is 20, 32 or 64 bits. An I/O port uses the low 32-bit format.

`int slot` · `int address` · `int width` · `bool io` · `bool prefetch`

### `native.PciBridge`

Bus numbers and optional decoded forwarding windows from a type 1 header.

`int primary` · `int secondary` · `int subordinate` · `option<native.PciWindow> io` · `option<native.PciWindow> memory` · `option<native.PciWindow> prefetch`

### `native.PciCapability`

A conventional or extended capability header. Both offsets are bytes from the start of configuration space.

`int kind` · `int version` · `int offset` · `int next`

### `native.PciHeader`

PCI identification, command and status words, class codes, layout, multifunction flag, ordinary BAR count and legacy interrupt line and pin.

`int vendor` · `int device` · `int command` · `int status` · `int revision` · `int interface` · `int subclass` · `int class_code` · `int layout` · `bool multiple` · `int slots` · `int line` · `int pin`

### `native.PciInventory`

The number of PCI I/O handles and the number of configuration snapshots that firmware supplied.

`int handles` · `int count`

### `native.PciLocation`

A PCI function address with a 16-bit segment, 8-bit bus, 5-bit device and 3-bit function.

`int segment` · `int bus` · `int device` · `int function`

### `native.PciMsi`

MSI capacity, configured vector count and current message fields. The mask and pending words are zero when masking is unsupported.

`int capacity` · `int vectors` · `bool enabled` · `bool wide` · `bool maskable` · `int address` · `int data` · `int masked` · `int pending`

### `native.PciMsix`

MSI-X vector count and control flags, then the vector table and pending array locations. Both offsets are relative to the corresponding memory BAR.

`int vectors` · `bool enabled` · `bool masked` · `int table_bar` · `int table_offset` · `int table_bytes` · `int pending_bar` · `int pending_offset` · `int pending_bytes`

### `native.PciVector`

One MSI-X message address, data word and per-entry mask.

`int address` · `int data` · `bool masked`

### `native.PciWindow`

An active bridge address range with inclusive endpoints and a width in bits.

`int first` · `int last` · `int width`

### `native.TableRead`

A [firmware copy request](api/native.md#supply-a-firmware-collector) with a physical source address, a destination offset in the boot record and a byte count.

`int physical` · `int offset` · `int size`

### `native.FatVolume`

Read-only geometry of one [FAT image](api/native.md#browse-an-in-memory-fat-volume). `int bits` is the table width. `int sector_size` and `int cluster_size` are byte sizes. `int sectors` counts all volume sectors and `int clusters` counts data clusters. The root uses `int root_cluster` on FAT32 or `int root_entries` fixed slots on FAT12 and FAT16. `int serial` is zero without an extended signature. `int hidden` is the BPB's hidden sector count. Offsets remain relative to the supplied volume.

### `native.FatEntry`

A borrowed directory record. `int cluster` is the first cluster, `int size` the declared file length and `int attributes` the raw flags. `bool directory` marks folders. For enumeration, stop when `bool done` is true or pass `int next` as the next cursor. `int name_size` and `int alias_size` are the lengths of the UTF-8 names in the current scratch area. `bool long_name` reports a validated VFAT name.

### `native.BootFile`

One borrowed archive entry. The offset of the next record and the payload size count bytes. Keep the original view unchanged while using this entry.

`int next` · `int size` · `int permissions` · `int modified` · `int uid` · `int gid` · `bool directory` · `bool checked`

### `native.BootInfo`

The checked [version 1 boot header](kernels.md#understand-the-handoff). Addresses are physical numbers. Sizes and descriptor stride count bytes. The pixel pitch includes row padding. A zero ACPI pointer means the adapter found no root pointer.

`int width` · `int height` · `int pitch` · `int format` · `int framebuffer` · `int framebuffer_size` · `int image_base` · `int image_size` · `int workspace` · `int workspace_size` · `int stack_size` · `int acpi` · `int system_table` · `int resource_size` · `int region_count` · `int descriptor_size` · `int descriptor_version`

### `native.MemoryRegion`

One entry in the firmware memory map. The region begins at `physical` and spans `pages` times 4096 bytes. The firmware's `virtual_start` may be zero.

`int kind` · `int physical` · `int virtual_start` · `int pages` · `int attributes`

### `native.FrameStats`

A snapshot of a frame pool. `base` is a byte address. Reserved pages occupy `pages - free - used` slots. Query the pool again after changing it.

`int base` · `int pages` · `int free` · `int used`

### `native.Clock`

Read `int bits`, `int frequency`, the last `int count` and `int nanoseconds`. Keep this value for the next [counter observation](api/native.md#extend-a-hardware-counter). It also tracks the fractional remainder.

### `native.Period`

The absolute `int deadline` for the next firing and `int missed` additional elapsed intervals. See [periodic scheduling](api/native.md#extend-a-hardware-counter).

### `native.PmTimer`

A checked [ACPI timer descriptor](api/native.md#test-a-timer-handoff) with `int port`, `int bits` and `int frequency` in Hz.

### `native.Tick`

A [timer callback](api/native.md#schedule-a-kernel-callback) receives `bool first`, `bool ready`, `int now`, `int deadline`, `int late` and the raw masked `int count`. Times are nanoseconds since the first reading. A ready event is late by `now - deadline`.

### `native.Alarm`

A deadline or termination result built by `native.wake_at` or `native.timer_stop`. See [timer callbacks](api/native.md#schedule-a-kernel-callback).

### `native.WorkId`

An identifier from `work_add`. Read `int slot`. The slot can be reused, so keep the full identifier across turns.

### `native.Dispatch`

One active turn. Read `native.WorkId id`, `int tag`, `int value`, `int priority`, `int events` and `bool timed_out`. Keep the dispatch for the matching yield, wait or finish.

### `native.WorkInfo`

Read `int tag`, `int value`, `int priority`, `bool ready`, `bool running`, `bool waiting`, `int pending`, `int interest`, `option<int> deadline`, `int events` and `bool timed_out`. Pending bits are reserved for a later wait. The events and timeout fields describe the queued delivery.

### `native.WorkStats`

Read `int slots`, `int ready`, `int waiting`, `bool running`, `int now` and `option<int> deadline`. There can be one active dispatch.

### `native.MailStats`

Read `int slots`, `int limit`, `int count`, `int sent` and `int taken`. The limit is in bytes per slot. Sent and taken are totals since initialization.

### `native.Message`

A reference to a queued message. Read `int sequence`, `int tag` and `int size`. Sequence numbers start at one.

### `native.Allocation`

A handle to one live block from `native.heap_alloc`. The numeric address is relative to the declared heap base. The offset is relative to the buffer. The private allocation number distinguishes a new block at a reused address.

`int address` · `int offset` · `int size` · `int alignment`

### `native.HeapStats`

Heap size includes metadata. `blocks` counts live allocations. `used` and `peak` count requested bytes. `available` sums free payload bytes and `largest` is the biggest single request that fits with alignment one.

`int base` · `int size` · `int blocks` · `int used` · `int peak` · `int available` · `int largest`

### `native.Gate`

An [x64 IDT gate](api/native.md#prepare-x64-exception-tables) holds `int address`, `int selector`, `int stack`, `int privilege` and `bool trap`.

### `native.Interrupt`

A [returning interrupt](api/native.md#decode-a-returning-interrupt) uses `bool opened` for the initial call with both counters zero. Read `int vector` for the source, 32 for timer and 33 for keyboard. `int ticks` counts timer deliveries modulo 2⁶⁴, including the current tick. Only vector 33 supplies `option<native.KeySample> keyboard`. Check for parity and timeout errors before decoding its scan code.

### `native.Fault`

An [x64 exception](api/native.md#inspect-an-x64-fault) records `int vector`, `int error`, `int rip`, `int cs`, `int flags`, `int rsp`, `int ss`, `int cr2` and `int cr3`.

### `native.Symbol`

A function in the loaded kernel starts at `int address` and spans `int size` bytes. The queried instruction is `int offset` bytes into it. The one-based declaration location is `int line`, or zero without source information. Borrow the name and filename from the same boot record.

### `native.PageFault`

The [page-fault details](api/native.md#inspect-an-x64-fault) contain `int address`, `bool protection`, `bool write`, `bool user`, `bool reserved`, `bool execute`, `bool key` and `bool shadow`.

### `native.PageFlags`

Translation permissions and page attribute table index for a leaf, created by `native.x64_flags`. The private encoding allows checks before a mapping is changed.

`bool writable` · `bool executable` · `bool user` · `bool global_page` · `int pat`

### `native.Mapping`

One page from `native.x64_walk`. The virtual and physical addresses refer to the start of the page. Size is in bytes. The access bits describe the entry at the time of the walk.

`int start` · `int physical` · `int size` · `native.PageFlags flags` · `bool accessed` · `bool dirty`

### `native.PageStats`

The physical PML4 address, width and allocation counts from `native.x64_stats`. Capacity and table counts include the root and exclude the metadata page. Small, large and huge count 4 KiB, 2 MiB and 1 GiB leaves respectively.

`int root` · `int physical_bits` · `int capacity` · `int tables` · `int small` · `int large` · `int huge`

### `native.JsonIndex`

The [JSON indexing pass](api/native.md#read-json-without-a-heap) counts `int tokens`, reports the required table capacity in `int bytes` and records the maximum nesting in `int depth`. Check the byte count against the supplied buffer before using the table.

### `native.JsonToken`

A [JSON token](api/native.md#read-json-without-a-heap) spans input bytes from `int start` up to but excluding `int end`. Use `int next` as the next token position after this entire subtree.

### `native.Png`

The [PNG layout](api/native.md#load-and-save-png-images-without-a-heap) reports the original bit depth per sample and the color type number. Grayscale uses 0, RGB uses 2, indexed color uses 3, grayscale with alpha uses 4 and RGBA uses 6. `transparency` indicates an alpha channel or transparency chunk even if every pixel happens to be opaque. `pixels` counts RGBA8 **bytes** and `scratch` counts temporary bytes.

`int width` · `int height` · `int depth` · `int color` · `bool interlaced` · `bool transparency` · `int pixels` · `int scratch`

### `native.PngSpace`

The [encoder](api/native.md#load-and-save-png-images-without-a-heap) needs a destination of at least `int output` bytes and a separate workspace of at least `int scratch` bytes. Save only the number of bytes reported by `native.png_encode`.

### `native.Photo`

A [photo layout](api/native.md#decode-jpeg-and-webp-in-caller-memory) describes JPEG when `jpeg` is true and WebP otherwise. `depth` is the encoded precision per sample. `grayscale`, `progressive` and `predictive` refer to JPEG. `alpha` signals possible transparency and includes all lossless WebP streams. `animated` identifies a WebP animation. `pixels` counts output bytes, including alpha, and `scratch` is the initial work buffer size in bytes.

`int width` · `int height` · `int depth` · `bool jpeg` · `bool grayscale` · `bool alpha` · `bool progressive` · `bool predictive` · `bool animated` · `int pixels` · `int scratch`

### `native.Atlas`

The [atlas descriptor](api/native.md#draw-sprites-from-an-atlas) gives `int width` and `int height` in pixels and `int count` in frames. Keep the matching archive and index alive and unchanged.

### `native.Sprite`

A [sprite](api/native.md#draw-sprites-from-an-atlas) has `int width` and `int height` before trimming. The stored region starts at `int left`, `int top` in that image and spans `int columns` by `int rows`. Pixel bytes belong to the original input.

### `native.Canvas`

A [scaled window](api/native.md#draw-a-scaled-panel) has logical `int width` and `int height`, a positive `int scale` and physical offsets `int left` and `int top`. The parent surface and pitch are retained. Use `native.canvas_region` to derive a smaller drawing area.

### `native.Point`

A logical coordinate pair with `int x` and `int y` for [lines, disks and triangles](api/native.md#draw-a-scaled-panel).

### `native.Surface`

A checked 32-bit pixel layout, independent of the backing buffer. Pitch counts pixels and size counts bytes. Use `native.surface` or `native.boot_surface` to obtain a layout.

`int width` · `int height` · `int pitch` · `int format` · `int size`

### `native.Mbr`

A checked [MBR](api/native.md#inspect-primary-mbr-slots) contains `int count` occupied slots. The flag `bool protective` marks a single slot covering a GPT disk.

### `native.MbrEntry`

A primary partition has `int slot`, `int kind` (the type byte), `int start`, `int sectors` and `bool active`.

### `native.GptStep`

One [GPT read request](api/native.md#read-gpt-sectors-on-demand). Check `int fault` first. With no fault, `bool done` indicates success or `int lba` gives the next sector to read. The `int needed` field gives the storage requirement known so far.

### `native.GptDisk`

The logical sector size is `int sector_size` bytes and the disk holds `int sectors` sectors. Usable LBAs run from `int first` through `int last` inclusive. Each of `int slots` entries occupies `int width` bytes. The `int count` field counts occupied slots. Check `bool primary`, `bool backup` and `bool protective` for the validity of the two GPTs and the protective MBR.

### `native.GptEntry`

An occupied [GPT partition](api/native.md#use-a-gpt-partition) has `int slot`, `int start`, `int sectors`, `int attributes` and `bool system`. The last field indicates the EFI system partition type.

### `native.FatStep`

One [FAT read step](api/native.md#stream-a-fat-file-from-disk). Check `int fault` first. A successful feed may expose `int length` bytes starting at `int input` in the supplied sector and at `int output` in the selected range. Then `bool done` signals completion. For a directory, `bool entry` pauses the listing until `native.fat_list_advance`. Otherwise `int lba` gives the next absolute sector.

### `native.FatItem`

A [pending directory entry](api/native.md#list-a-fat-directory-from-disk) with zero-based `int index`, starting `int cluster`, byte count `int size`, `int attributes` and `bool directory`. When `bool long_name` is true the decoded VFAT name is available. Otherwise the displayed name is the short alias. `int name_size` and `int alias_size` count UTF-8 bytes.

### `native.FatFile`

The completed read describes a file of `int size` bytes with first `int cluster` and FAT `int attributes`. Its volume has `int bits` per FAT entry (12, 16 or 32), `int sector_size` and `int cluster_size` in bytes. The request selected `int length` bytes at `int offset`.

### `native.BlockRange`

A [byte range](api/native.md#plan-a-byte-range-on-a-block-device) projected onto whole sectors. Read `int count` blocks starting at LBA `int first`. Each block contains `int sector` bytes. The requested result has `int length` bytes.

### `native.BlockPart`

One contiguous run of `int length` bytes from byte offset `int input` within a sector to offset `int output` within the result.

### `native.DeviceRegister`

A checked, naturally aligned field. Use [`native.device_register`](api/native.md#check-device-registers) to declare its width, byte order and permissions.

### `native.RegisterAccess`

A resolved operation with `int address`, `int width`, `bool little`, `bool writing` and `int value`. The address is numerical and the width is in bytes.

### `native.DmaPlan`

A checked [pool layout](api/native.md#track-device-buffers). Read `int base`, `int slots`, `int stride`, `int bytes` and `int state_bytes`. Keep the control table separate from device storage.

### `native.DmaTransfer`

An opaque token bound to one slot, sequence and pool epoch. Keep the value returned by `native.dma_send` or `native.dma_receive` until the request has finished and the slot is released.

### `native.DmaRequest`

Read `int sequence`, `int slot`, `int address`, `int length` and `bool device_writes`. The device address comes from the pool layout.

### `native.DmaStatus`

Read `bool abandoned`, `bool finished` and `int transferred`. Wait for `finished` even after abandonment.

### `native.RamHandle`

An opaque open ticket for a [RAM filesystem](api/native.md#keep-files-in-ram). Copies share a lifetime. Obtain another independent handle with `native.ram_open`.

### `native.RamInfo`

A snapshot of `int size`, `bool directory` and `bool linked` for an open file or directory. A removed file can remain open.

### `native.RamEntry`

A directory cursor and a name written into caller storage. Read `int next`, `int name_bytes`, `int size`, `bool directory` and `bool done`. Stop before reading the name when `done` is true.

### `native.VfsPath`

A [mounted path](api/native.md#mount-boot-fat-and-ram-files) has an
`int volume`, two byte positions `int offset` and `int leaf`, and an
`int depth` below the mount. Keep the original path for those offsets.

### `native.VfsInfo`

Read `int volume`, `int size`, `bool directory` and `bool writable`.
Directories report zero size. Only the RAM mount accepts updates.

### `native.VfsEntry`

Read `int volume`, `int next`, `int name_bytes`, `int size`,
`bool directory` and `bool done`. Stop when done. Otherwise read the name
from the start of the output buffer and pass the next cursor back.

### `native.VirtioQueue`

Byte offsets `int available`, `int used`, `int header` and `int payload` in a [split queue](api/native.md#read-a-virtio-block-queue). `int bytes` includes the requested payload. Use the layout returned by `native.virtio_queue`.

### `native.VirtioDisk`

One [disk callback](kernels.md#read-a-virtio-disk). `bool opened` marks the initial report. `int sectors` is the device capacity, `int entries` the queue size and `int lba` the last requested sector. `int fault` is 0 for success, 1 for absence, 2 for unsupported setup, 3 for timeout or 4 for an invalid completion or I/O error.

### `native.VirtioReply`

One read or exit request. Construct it with `native.virtio_read` or `native.virtio_exit`.

### `native.AtaDrive`

The [device description](api/native.md#inspect-an-ata-device) has `int sectors` addressable logical sectors, `int logical` bytes per logical sector and `int physical` bytes per physical sector. The `bool extended` flag indicates LBA48 and `bool checksum` indicates a verified identification checksum.

### `native.AtaEvent`

One [disk event](api/native.md#handle-an-ata-transfer). The `bool opened` flag marks the identification response. Subsequent responses give the requested `int lba`. Check `int fault` before reading. The adapter captures `int status` and `int error` on transport faults. The `option<native.AtaDrive> drive` field is present when identification succeeded, even if the logical sector size is unsupported.

### `native.AtaReply`

A read or exit action. Construct one with `native.ata_read` or `native.ata_exit`.

### `native.Writer`

Allocation-free [byte output](api/native.md#format-into-a-fixed-buffer) with `int size` bytes committed and a sticky `bool failed` flag. The caller retains the buffer.

### `native.IoEvent`

A [combined device callback](api/native.md#handle-serial-input-and-disk-reads-together) supplies up to one of `option<native.SerialEvent> serial`, `option<native.AtaEvent> disk`, `option<native.KeySample> keyboard` and `option<native.MouseSample> mouse`. The first disk event has `opened` set. Check its `fault` before using `option<native.AtaDrive> drive`. Later serial events can carry the identified drive even though there is no current sector. A [timed wake](api/native.md#wait-for-a-device-or-a-deadline) can have all four input fields empty.

### `native.IoReply`

An action for the combined callback. Use `native.io_serial` with a serial action or `native.io_read` with a writer and a sector number. Attach a deadline with `native.io_until` for a timed callback. The adapter validates the writer and action together before sending bytes.

### `native.SerialEvent`

One [serial callback](api/native.md#handle-a-serial-event). `bool opened` marks startup, `bool more` requests another output block and `option<int> data` holds an incoming byte. The four low bits of `int errors` report overrun, parity, framing and break in that order.

### `native.SerialReply`

A `native.Writer output`, a `bool more` continuation flag and an `option<int> status` exit code. Return one of the three serial actions to the adapter.

### `native.MouseSample`

One [PS/2 mouse byte](api/native.md#read-a-pc-mouse) has `int id`, `int data`, `bool timeout` and `bool parity`. Pass the containing event to `native.read_mouse` for packet assembly.

### `native.KeySample`

A [controller sample](api/native.md#read-the-pc-keyboard) exposes `int data`, `bool timeout` and `bool parity`. Check both error flags before using the byte.

### `native.Pointer`

A [pointer](api/native.md#decode-a-pc-mouse) has `int x` and `int y` in screen pixels and a held-button mask `int buttons`.

### `native.MouseEvent`

A [mouse transition](api/native.md#decode-a-pc-mouse) supplies `native.Pointer before`, `native.Pointer after`, `int pressed`, `int released`, `int wheel_up`, `int wheel_down`, `bool lost_x`, `bool lost_y` and `bool cancelled`. A synthetic release on cancellation should abandon any pending click.

### `native.KeyEvent`

A [key transition](api/native.md#decode-a-pc-keyboard) exposes `int code`, `bool pressed`, `bool repeat`, `native.Modifiers modifiers` and `option<int> ascii`. Check `pressed` and `repeat` separately to handle a shortcut only on the first press.

### `native.Modifiers`

A [keyboard](api/native.md#decode-a-pc-keyboard) snapshot has `bool shift`, `bool control`, `bool alt`, `bool meta`, `bool caps_lock`, `bool num_lock` and `bool scroll_lock`.

### `native.LineState`

A snapshot of an [editable line](api/native.md#edit-a-line-of-input). The `int size`, `int cursor` and `int limit` count bytes. Check `bool complete`, `bool cancelled` and `bool rejected` before processing a submitted line.

### `native.Console`

Cursor, colors and UTF-8 state for a region of a `native.Surface`. Keep the value returned by each operation. A column equal to the column count signals a full line awaiting wrap. The console retains no buffer reference.

`int columns` · `int rows` · `int scale` · `int column` · `int row` · `int foreground` · `int background` · `bool failed`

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
