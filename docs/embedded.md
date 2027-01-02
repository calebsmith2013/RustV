# Embedding RustV in a game

For a C or C++ engine, follow [building a static RustV library](native.md). You can pass small records across the C interface by value.

Game engines call many small functions during an update. A synchronous RustV module gives a Rust host direct functions for these callbacks. A movement function can accept an actor, a velocity and a time step, then return a new position. The engine keeps its window, assets, input devices and frame buffers.

Use this mode when you already have an event loop. For a new program with a RustV-owned window, start with [lantern.run](lantern.md#open-a-window).

The staged compiler carries translated standard modules. Each invocation
selects the modules your program uses, including their dependencies. The
generated source stays self-contained with the default runtime. When
updating the SDK, regenerate the Rust source before rebuilding the host.

## Try a fixed time step

The [RustV source](../examples/embedded/motion.rv) defines a copyable body. At four units per second, starting at x = 1, one quarter-second step ends at x = 2.

```rustv
use host;
use lantern;

copy struct Body(lantern.Vec3 position, lantern.Vec3 velocity);

fn step(Body body, f32 dt) -> Body {
    let delta = lantern.scale3(body.velocity, dt);
    return Body(lantern.add3(body.position, delta), body.velocity);
}
```

The [native RustV host](../examples/embedded/host.rv) implements `host.delta()` and a test for `step`. The complete example also defines `main` to print the position. Change the velocity or time step and run it again. The [perspective lesson](index.html#play/perspective) lets you explore these vectors right in the browser.

### Native LanternEngine application

With a [LanternEngine SDK](lantern.md#build-the-development-sdk), build the example from the SDK root. The Linux archive contains the compiler backend, linker and matching libraries.

```sh
./rustv1 --lantern
./rustv1 build -O --lantern-host examples/embedded/host.rv \
    examples/embedded/motion.rv -o motion
./motion
./rustv1 build --lantern-host examples/embedded/host.rv --test \
    examples/embedded/motion.rv -o motion-tests
./motion-tests
```

The first executable prints `2.0`. The second runs the native RustV host's test against the RustV function. More than one `.rv` file can follow the host. Put `--test` immediately after the host path. Place `-O` before `--lantern-host` to optimize the program with integer overflow checks enabled.

For a native `.rv` host, the compiler translates the file first. You can still pass your own `.rs` file to `--lantern-host`. The compiler includes the host source at the crate root, sets `cfg(rustv_host)`, emits `pub mod rustv` and supplies an entry point for your RustV `main`. A host file supplies items, without a second `main` or crate-level inner attributes. Relative modules and `include_bytes!` assets resolve from the host source. The backend uses Rust 2024. The full SDK provides `lantern_engine`, `url`, `rustv_std` and `rustv_modules`. Use `make serde-sdk` and `build/serde-sdk/rustv` for a host that needs `serde` with derive support or `serde_json`. The precompiled versions come from the SDK. It never invokes a project's Cargo build script. Set any environment variables used by `env!` yourself.

For hosts upgrading from 0.0.9, replace the standalone `png` import with
[Lantern’s texture and capture methods](lantern.md#use-the-engine-codecs)
and change `reqwest::Url` to `url::Url`. The SDK host interface uses
the [RustV URL parser](api/url.md). Use `Url::parse` or `str::parse`,
`join`, `as_str`, `to_string` and `into_string`. The host can read the
scheme, authority, username, password, host, domain, port, path, path
segments, query and fragment. `set_query` and `set_fragment` accept
`Some("")` for an empty component and `None` to remove it.

For Rust code that requires other interfaces from the external `url`
crate, such as its form encoder or filesystem conversions, declare that
crate in the host's Cargo project and [embed the RustV module](#existing-rust-or-webassembly-application).
The precompiled SDK host interface supplies the methods above. Normalization follows `std url`. In an opaque path that ends in a space before `?` or `#`, the final space becomes `%20`.
For a blocking text request from a synchronous host thread, use the
[SDK client](api/http.md). The example uses the same timeout and
redirect rules as `http.get_text`.

```rust
fn download(address: &str) -> Result<String, String> {
    rustv_std::block_on(rustv_modules::http::rv_get_text(address.to_owned()))
}
```

Inside a task, await `rv_get_text` directly. For a JSON response, decode
the returned text with `serde_json::from_str`. Hosts that depend on
other `reqwest` APIs need a separate Cargo build with that dependency.

Host builds recompile even if the `.rv` sources are unchanged, because assets and sibling Rust modules can change independently. The native compiler exposes the SDK's engine commit as `env!("RUSTV_LANTERN_REVISION")` and `cfg(rustv_lantern_revision = "...")`. Both use the full commit ID. Treat the host as trusted native code. The RustV module forbids unsafe Rust, while the application's own Rust items retain their normal permissions. The engine repository is public. Keep this development SDK and built programs within the project.

### Existing Rust or WebAssembly application

A Rust application can include the generated module directly. The
[caller](../examples/embedded/caller.rv) uses the same
[host callback](../examples/embedded/host.rv) as the Lantern example.
With an installed Rust compiler, generate all three files in a new
directory. Run these commands from the SDK root.

```sh
mkdir motion-example
./rustv1 project lower examples/embedded/host.rv > motion-example/host.rs
./rustv1 project lower examples/embedded/caller.rv > motion-example/caller.rs
./rustv1 emit-sync examples/embedded/motion.rv -o motion-example/motion.rs
rustc --edition=2024 motion-example/caller.rs -o motion
./motion
```

`emit-sync` generates Rust source, so type checking finishes when the host compiles it. A library can omit `main`. For Cargo projects, write the generated file under `OUT_DIR` in `build.rs` and include it once from the crate root. Track every input and the RustV compiler with `cargo:rerun-if-changed`. A browser host can compile that same source for its WebAssembly target. It supplies its own platform bindings and any engine dependencies. The documentation playground runs the portable subset in a worker and has no native host.

When your host already defines the enclosing module, use
`rustv1 emit-sync --inline motion.rv -o motion.rs`. This places the functions
and their runtime directly inside the module you choose. Set the module's
visibility and lint attributes in Rust. For instance, a host that defines
`host` alongside `motion` can call `motion::rv_main()`.

```rust
#[allow(unused, nonstandard_style)]
#[forbid(unsafe_code)]
mod motion {
    include!("motion.rs");
}
```

Keep each generated file in its own module to avoid duplicate runtime names.
The `--slices` adapter has its own layout and cannot use `--inline`.

For editor integration, `rustv1 emit-sync --source-map motion.rv -o motion.rs`
writes four space-separated integers per line to stdout. Each row gives the
start and end of a generated range followed by the start and end of its
RustV source range. Offsets are zero-based UTF-8 bytes and ends are exclusive.
Take the first range containing the reported offset for the most specific
origin. This option accepts one input and works with `--slices` or `--inline`. The
generated module is identical with or without the map. See
[project diagnostics](native-projects.md#show-editor-locations) for Cargo.

## Share a runtime across modules

By default each `emit-sync` output includes its own collection types,
value operations and imported libraries. A Rust host with several modules
can compile these helpers once. Use the same compiler for all the files.

Save the following root module as `names.rv`.

```rustv
use std text;
fn names(text first) -> list<text> { return [text.trim(first), "Guest"]; }
```

Save the second module as `labels.rv`.

```rustv
use std text;
fn first_label(list<text> names) -> text {
    return text.ascii_lower(names[0]);
}
```

Generate both files in the directory containing `main.rs`.

```sh
rustv1 emit-sync --export-runtime names.rv -o names.rs
rustv1 emit-sync --use-root-runtime labels.rv -o labels.rs
```

Include the owner at the crate root so its module is `crate::rustv`.
Include each consumer inside its own Rust module. For example, use
the following as `main.rs` and compile with `rustc --edition=2021 main.rs`.

```rust
include!("names.rs");
mod labels { include!("labels.rs"); }

fn main() {
    let names = rustv::rv_names(" Blue ".into());
    assert_eq!(labels::rustv::rv_first_label(names), "blue");
}
```

The owner can also live inside a module. For a host that includes
`names.rs` under `mod inventory`, select the path to the generated
`rustv` module when emitting each consumer.

```sh
rustv1 emit-sync --export-runtime names.rv -o names.rs
rustv1 emit-sync --use-runtime crate::inventory::rustv labels.rv -o labels.rs
```

Use ASCII module identifiers separated by `::` after `crate::`. Avoid Rust keywords, including those reserved through the 2024 edition.
Make the owner visible to each consumer. Rust checks name resolution
and visibility when it compiles the host. The shorter
`--use-root-runtime` means `--use-runtime crate::rustv`. Supply only
one import option on each command.

The owner must import all standard modules used by the consumers.
Rust checks these bindings when compiling the host. Host functions
still resolve in the consumer's own parent module. The owner's program
functions and records stay separate. You can pass collections directly
when their element types agree. Independently declared records remain
distinct even if the fields have identical names.

Sharing works with `--source-map`. The runtime options cannot be
combined with `--inline` or `--slices`. Consumers with Lantern or native ABI imports
need the default self-contained output.

## Names at the boundary

RustV source uses its regular names. In Rust, import only the callbacks and types you need. These names describe the current generated source interface. Rebuild the host with its matching compiler when upgrading.

| RustV | Rust |
| --- | --- |
| `step(body, dt)` | `rustv::rv_step(body, dt)` |
| `Body(position, velocity)` | `rustv::rv_Body(position, velocity)` |
| `body.position.x` | `body.p_position.p_x` |
| `Event::Move(point)` | `rustv::rv_Event::v_Move(point)` |
| `lantern.Vec3` | `rustv::lantern::rv_Vec3` |
| `host.delta()` | `crate::host::rv_delta()` |
| `int`, `i64`, `f32` | `u64`, `i64`, `f32` |
| `u8`, `u16`, `u32`, `i8`, `i16`, `i32` | The Rust primitive with the same name |
| `text`, `option<T>`, `result<T>` | `String`, `Option<T>`, `Result<T, String>` |
| `list<T>`, `map<K,V>` | `rustv::RvList<T>`, `rustv::RvMap<K,V>` |

`use host;` exposes functions and types defined in the application's `host` module. Give functions an `rv_` prefix and make them public within the crate. Each source file declares its own imports.

### Typed host functions

Declare a function that the Rust host supplies with `host fn`. The declaration
ends in a semicolon. Call it by its local name. No `use host;` is needed.

```rustv
host fn read_count(int sensor) -> int;

fn sample(int id) -> int {
    read_count(sensor: id)
}
```

Run `rustv check --fast --lib readings.rv` on the source. RustV checks the
arguments, labels, generic bounds, callbacks and result types before the
host exists. Declarations follow normal module privacy. They cannot supply
a body, parameter defaults or the program's `main`.

For `emit-sync`, place a sibling Rust module named `host` beside the generated
module. Give each function its RustV name with an `rv_` prefix.

```rust
mod host {
    pub(crate) fn rv_read_count(sensor: u64) -> u64 { sensor + 1 }
}
```

To pass an opaque value between host calls, import `host` in each
RustV file that names the type. The Rust host supplies a visible,
cloneable `Handle` and the two operations. The RustV code can pass
the handle without knowing how the host stores it.

```rustv
use host;
host fn open(int id) -> host.Handle;
host fn close(host.Handle value) -> int;

fn round_trip(int id) -> int {
    close(open(id))
}
```

A direct `host.value(handle)` call uses the host's `rv_value`
function. A typed declaration lets the RustV checker verify argument
names and types before compiling the host. Use `check --fast --lib`
when checking embedded source by itself.

With `emit-module`, bring `host` into scope where you include the generated
code and use `async fn` for the Rust implementation. Rust checks each
declaration against the host when compiling the combined crate, including
functions that have no callers. The generated wrappers are private to the
crate. For C or C++ entry points see [native libraries](native.md).

Regenerate asynchronous modules when upgrading the SDK and import
`rustv_std::prelude::*` where you include the module. In 0.0.8, an
owned RustV function of type `fn(int) -> int` has the Rust type
`RvFunction<(u64,), u64>`. Call it with `value.rv_call((3,)).await`.
The input tuple is `()` for zero arguments and `(a, b)` for two.

When Rust **calls** a generated asynchronous function with a
`mut fn(int) -> int` parameter, it can supply
`RvDirect(async |(n,)| n + 1)`. When RustV calls a `host fn` with that
parameter, the generated wrapper supplies an ordinary Rust
`impl AsyncFnMut(u64) -> u64`. Synchronous modules still use `FnMut`.

## Share an ordered map with Rust

Pass a shop's price list from Rust to RustV and back. Save this function
as `prices.rv`. It adds one item and returns the updated list.

```rustv
fn with_price(map<text,int> prices, text item, int cost) -> map<text,int> {
    let mut updated = prices;
    put(updated, item, cost);
    return updated;
}
```

Save the Rust host as `shop.rs`. It moves a `BTreeMap` into RustV with
`RvMap::from`. The first lookup borrows the original tree.

```rust
include!(env!("RUSTV_MODULE"));

fn main() {
    let prices = std::collections::BTreeMap::from([(String::from("apple"), 3_u64)]);
    let index = rustv::RvMap::from(prices);
    assert_eq!(index.as_map()["apple"], 3);
    let result = rustv::rv_with_price(index, "pear".into(), 4);
    let prices = result.into_map();
    assert_eq!(prices["pear"], 4);
}
```

Build both files with the [portable SDK](portable-sdk.md#compile-a-rust-host).
The program exits quietly when both prices match.

```sh
rustv build --rust-host shop.rs --sdk-only prices.rv -o shop
./shop
```

Use `as_map()` for borrowed lookups, ranges or serialization. Neither
keys nor values need to implement `Clone` to borrow the tree.
`into_map()` consumes the result and requires both to implement `Clone`.
With a single owner it returns the existing tree and its allocations.
When another snapshot shares the tree, it clones the entries so each
owner can edit independently. The corresponding list operations are
`from_vec`, `as_slice` and `into_vec`.

## Read from a host iterator

A `mut fn` parameter accepts a Rust `FnMut` closure. This lets an iterator
stay on the host stack while RustV consumes some of its items. Return an
option when the input may end early.

```rustv
fn read_pair(mut fn() -> option<int> next) -> option<int> {
    let first = next()?;
    let second = next()?;
    return some(first + second);
}
```

After `emit-sync`, the host can continue using the same iterator.

```rust
let mut values = IntoIterator::into_iter([10_u64, 32, 8]);
assert_eq!(rustv::rv_read_pair(|| values.next()), Some(42));
assert_eq!(values.next(), Some(8));
```

If the second read returns `none()`, the first value has already been
consumed. Use a cloned iterator when the caller needs to roll back a read.

## Engine colors

`engine.Color` passes a LanternEngine color between RustV and the host by value. Use `engine.rgb(red, green, blue)` for channels from 0 to 255. Larger values saturate. `engine.rgb24(pixel)` reads the low 24 bits of a packed `0xRRGGBB` value and `engine.pixel(color)` packs it again. Read individual channels with `engine.red`, `engine.green` and `engine.blue`.

```rustv
use lantern engine;

fn evening_tint(engine.Color base, f32 light) -> engine.Color {
    let sunset = engine.rgb24(0xff8844);
    let warm = engine.mix(base, sunset, 0.25);
    return engine.shade(warm, light);
}
```

`engine.mix(a, b, amount)` interpolates each channel with the amount clamped to the interval from 0 to 1. `engine.shade(color, factor)` scales each channel and clamps the result. `engine.multiply(a, b)` multiplies corresponding channels and divides by 255. All three use the engine's integer channel rounding.

## Draw into a host frame

In a Rust game that already owns the render loop, pass a mutable LanternEngine frame to `rustv::engine::with_canvas`. It lends a drawing handle to your synchronous callback. The callback can pass it to helpers without copying the frame or allocating another pixel buffer. Canvas handles cannot outlive that call.

```rust
// Rust host
fn overlay(frame: &mut lantern_engine::Frame) {
    rustv::engine::with_canvas(frame, rustv::rv_status);
}
```

```rustv
// RustV
use lantern engine;

fn status(engine.Canvas canvas) {
    let width = engine.canvas_width(canvas);
    let height = engine.canvas_height(canvas);
    let label = "CHECKPOINT";
    let size = engine.measure(label, 2i64);
    let x = (width - size.width) / 2i64;
    let y = height - size.height - 16i64;
    engine.blend_rounded_rect(canvas, x - 8i64, y - 6i64,
        size.width + 16i64, size.height + 12i64, 5i64, engine.rgb24(0x123642), 210);
    engine.label(canvas, x, y, 2i64, label, engine.rgb24(0xffffff));
}
```

Drawing uses signed `i64` logical coordinates. A negative origin lets an object scroll in from the left or top. The host decides the ratio of logical to physical pixels. `engine.canvas_width`, `engine.canvas_height` and `engine.measure` all use logical units. Alpha is an `int` from 0 to 255.

Use `engine.rect`, `engine.rect_outline`, `engine.rounded_rect` and `engine.vertical_gradient` for panels. The canvas also supports pixels, lines, circles, triangles and scaled text. `engine.push_clip(canvas, x, y, width, height)` intersects the current clip with a rectangle. `engine.pop_clip(canvas)` restores the previous clip and returns `false` when there are no RustV clips to remove. Leaving the callback restores any outstanding clips. `engine.clear` and `engine.clear_transparent` affect the entire frame, including areas outside the clip.

### Format a label

The synchronous compiler includes the [text module](standard.md) when a file imports it. It shares the normal SDK's UTF-8 slicing, line and word iterators, integer formatting and decimal rounding. This example formats a single-precision speed to one decimal place. Widening an `f32` preserves its exact value. The fallback covers nonfinite measurements.

```rustv
use std math;
use std text;

fn speed_label(f32 speed) -> text {
    let ok(number) = text.fixed(math.widen(speed), 1) else { return "-- M/S"; };
    return text_join([number, " M/S"], "");
}
```

Pass `speed_label(8.75)` to `engine.label` to draw `8.8 M/S`. For a timer, `text.radix(7, 10, 2, false)` returns `ok("07")`. Formatting allocates strings, so format each visible label once per update and reuse it for measurement and drawing.

## Keyboard, mouse and gamepad

The host can pass a borrowed LanternEngine `&Input` to a callback that accepts `engine.Input`. Read the controls while the callback runs. To carry information across ticks, return ordinary values such as a direction or a pressed flag.

```rustv
use lantern engine;

fn move_forward(engine.Input input) -> bool {
    return engine.down(input, engine.Key::W) ||
           engine.gamepad_axis(input, engine.GamepadAxis::LeftY) < -0.2;
}

fn confirm(engine.Input input) -> bool {
    return engine.pressed(input, engine.Key::Return) ||
           engine.mouse_pressed(input, engine.MouseButton::Left) ||
           engine.gamepad_pressed(input, engine.GamepadButton::South);
}
```

Use `down` for a held key, `pressed` for a new press and `repeated` for keyboard repeats. Read typed characters with `engine.text_input(input)`. Mouse position, motion and precise scroll are `lantern.Vec2` values returned by `mouse`, `mouse_delta` and `wheel`. Check `gamepad_connected` to update device prompts. `gamepad_down`, `gamepad_pressed` and `gamepad_released` take the physical button position.

The compiler accepts native unit variants in values and patterns, including `engine.GamepadAxis::RightX` and `host.Mode::Paused`. Names follow the imported type in the selected engine or host. Match alternatives and guards work as for RustV enums. Variants with payloads use a host conversion function.

## Geometry with LanternEngine

`use lantern engine;` provides the portable vector functions and the synchronous `engine` namespace. An emitting host needs a compatible `lantern_engine` crate. Direct builds get it from the Lantern SDK. `engine.Mat4` and `engine.Quat` are the real engine types. Engine `Vec2` and `Vec3` values convert to their RustV counterparts with Rust's `.into()`.

```rustv
use lantern engine;

fn local_to_world(lantern.Vec3 offset, engine.Quat orientation, lantern.Vec3 point) -> lantern.Vec3 {
    let scale = lantern.Vec3(1.0, 1.0, 1.0);
    let matrix = engine.transform(offset, orientation, scale);
    return engine.transform_point(matrix, point);
}
```

Build rotations with `engine.axis_angle(axis, radians)`, or interpolate between two orientations with `engine.slerp(a, b, amount)`. `engine.compose(left, right)` multiplies the matrices in that order. Apply `transform_point` to positions, `transform_vector` to directions and `transform_normal` to surface normals, especially when scale differs by axis. These helpers operate on affine transforms. For Euler angles use `engine.euler_transform(position, angles, scale)`. Set `angles` to a `lantern.Vec3` containing pitch, yaw and roll in radians. The engine composes translation, yaw, pitch, roll and scale in that order.

## Camera and projection

An `engine.Camera` contains `position`, `yaw`, `pitch`, vertical `fov`, `near` and `far`. Angles are in radians. Use `math.radians(60.0)` to convert degrees. `engine.look(camera, delta, sensitivity)` returns a camera with updated angles. The `forward`, `right` and `up` functions return its unit basis vectors. Use `engine.view_projection(camera, width / height)` for the combined matrix.

`engine.screen_ray(camera, pixel, size)` returns `option<engine.Ray>`. Pixels start at the top left of the viewport. The ray has `origin` and `direction` fields. Check for `none()` when the window is minimized or coordinates are invalid.

To project a world position into a viewport, build a view-projection matrix once per frame. `engine.project(matrix, world, viewport)` returns `some(engine.Projected)` for a finite projection in front of the camera. Its `pixel` field uses the same top-left origin as `screen_ray`. The signed `depth` runs from −1 at the near plane to 1 at the far plane. The `inside` flag covers both the viewport and depth range. An off-screen point can still supply coordinates for a directional marker. A nonpositive viewport size, a point behind a perspective camera or a nonfinite result gives `none()`.

```rustv
use lantern engine;

fn label(engine.Camera camera, lantern.Vec3 point, lantern.Vec2 size) -> option<lantern.Vec2> {
    if size.x <= 0.0 || size.y <= 0.0 { return none(); }
    let matrix = engine.view_projection(camera, size.x / size.y);
    let some(p) = engine.project(matrix, point, size) else { return none(); };
    return if p.inside { some(p.pixel) } else { none() };
}
```

Build a custom view with `engine.look_at(eye, target, up)`. For an orthographic camera, `engine.orthographic(left, right, bottom, top, near, far)` returns an optional projection matrix. A zero span or nonfinite matrix gives `none()`. Compose the projection on the left and view on the right.

## Bounds and picking

Build an axis-aligned box with `engine.bounds(minimum, maximum)` or `engine.centered_bounds(center, size)`. The latter takes full dimensions on each axis. The returned `engine.Aabb` supports `bounds_min`, `bounds_max`, `bounds_center`, `bounds_size`, `bounds_union`, `intersects` and `contains` in the `engine` namespace. `engine.transform_bounds(box, model)` returns the axis-aligned box around the transformed object.

For a group of objects, construct one `engine.Frustum` with `engine.frustum(view_projection)`. Use `engine.visible(frustum, world_bounds)` for a box in world coordinates or `engine.visible_instance(frustum, local_bounds, model)` for an instance of a mesh. A true result means the bounds intersect the camera volume. Geometry may still be hidden by another object.

```rustv
use lantern engine;

fn pick(engine.Camera camera, lantern.Vec2 pixel, lantern.Vec2 viewport,
        engine.Aabb world_bounds) -> option<lantern.Vec3> {
    let some(ray) = engine.screen_ray(camera, pixel, viewport) else { return none(); };
    let some(distance) = engine.ray_distance(ray, world_bounds, camera.far)
        else { return none(); };
    return some(engine.ray_at(ray, distance));
}
```

Pass a finite, nonnegative search distance. If the ray starts inside the box, the first intersection is at distance zero.

## First-person movement

```rustv
use lantern engine;

fn floor(f32 height, lantern.Vec3 point) -> f32 {
    return height;
}

fn wall(f32 height, lantern.Vec3 point) -> bool {
    return point.z < -4.0;
}

fn step(engine.Controller state, f32 dt) -> engine.Controller {
    let forward = lantern.Vec2(0.0, 1.0);
    return engine.move(0.0, state, dt, forward, false, false, floor, wall);
}
```

Create the initial state with `engine.controller(engine.default_camera())`. Pass the result of each step into the next. Movement x points right, y points forward. Time is in seconds. The two flags request a sprint and a jump. The controller carries its `camera`, `velocity`, `grounded`, `walk_speed`, `sprint_speed`, `jump_speed`, `gravity`, `eye_height`, `ground_acceleration` and `air_acceleration`. Set a field on a mutable copy to tune it.

The first argument is shared with both callbacks. Here it is a floor height. For a larger world pass a small copyable record, or a host type that borrows the scene. A qualified callback like `host.ground` can query a spatial index. The controller uses LanternEngine's `update_with_movement`, with the engine revision's default device and stance settings. Native Rust hosts can convert `(FirstPersonController, Camera3D)` with `.into()` and copy the shared fields back with `state.apply_to(&mut body, &mut camera)`. This leaves host-specific input settings intact.

## Read binary records from a host

Import [`std bytes`](api/bytes.md) to accept immutable byte buffers.
The Rust argument type is `std::sync::Arc<[u8]>`. The host can pass a
partial read directly, without converting the whole buffer to UTF-8.
This example skips the final fragment of an interrupted read and ignores
lines with invalid text. LF remains part of the iterator's output.

```rustv
use std bytes;

fn complete_lines(bytes data, bool truncated) -> list<text> {
    let mut lines = list<text>();
    for raw in bytes.iter_first_lines(data, bytes.len(data)) {
        if truncated && !bytes.ends_with(raw, b"\n") { break; }
        let line = option_unwrap_or(bytes.strip_suffix(raw, b"\n"), raw);
        if bytes.valid_utf8(line) { push(lines, bytes.utf8_lossy(line)); }
    }
    return lines;
}
```

The generated source requires only Rust's standard library. This also
works in a [portable Rust host](toolchain.md) with `--rust-host`.

## Scope

Run `rustv --modules --sync` to list the standard modules accepted by `emit-sync`. A generated module includes the dependencies of those imports automatically. For example, `use std stats;` brings in matrix operations and the sequence functions that they use. Your own source still needs an import to call another module directly.

Synchronous code supports value operations, records, enums, lists, sets, maps, sorting, `print` and `stderr`. Use `path(name)` to build a native path from text. `path_text(value)` returns an error if the host supplies a path that cannot be represented as UTF-8. Neither conversion accesses the filesystem. Calls return directly. A host can pass data into a callback and handle I/O after it returns.

| Task | Available imports |
| --- | --- |
| Trace events and timed operations | [tracing](api/tracing.md) |
| Convert dates and find schedule times | [calendar](api/calendar.md), [cron](api/cron.md) |
| Read and write binary formats and checksums | [cbor](api/cbor.md), [crc](api/crc.md), [packet](api/packet.md), [tar](api/tar.md) |
| Parse IP addresses, compare CIDR networks or convert a path segment | [url](api/url.md) (`ip`, `Ip`, `network`, `Network`, `contains_ip`, `contains_network`, `segment` and `decode_segment`) |
| Convert UTF-16 code units, lengths and offsets | [unicode conversions](api/unicode.md#convert-utf-16-positions) |
| Work with text and bytes | [buffer](api/buffer.md), [binary](api/binary.md), [packed](api/packed.md), [bytes](api/bytes.md), [editing](api/editing.md), [source](api/source.md), [text](api/text.md), [case](api/case.md), [diff](api/diff.md), [fuzzy](api/fuzzy.md), [humanize](api/humanize.md), [semver](api/semver.md) |
| Organize values and iterate | [algorithms](api/algorithms.md), [collections](api/collections.md), [graph](api/graph.md), [grid](api/grid.md), [navigation](api/navigation.md), [physics](api/physics.md), [plot](api/plot.md), [avi](api/avi.md), [atlas](api/atlas.md), [strokes](api/strokes.md), [history](api/history.md), [iter](api/iter.md), [ranges](api/ranges.md), [seq](api/seq.md), [sketch](api/sketch.md) |
| Handle optional values and errors | [error](api/error.md), [option](api/option.md), [result](api/result.md) |
| Compute and analyze | [decimal](api/decimal.md), [geo](api/geo.md), [math](api/math.md), [matrix](api/matrix.md), [autodiff](api/autodiff.md), [neural](api/neural.md), [hdf5](api/hdf5.md), [safetensors](api/safetensors.md), [numeric](api/numeric.md), [tensor](api/tensor.md), [vision](api/vision.md), [tokenizer](api/tokenizer.md), [transformer](api/transformer.md), [seeded random draws and noise](api/random.md#replay-any-turn), [numerical statistics](api/stats.md#measure-variation-in-a-moving-window), [bigdecimal](api/bigdecimal.md) |
| Convert UTF-8, UTF-16, integers, hex and Base64 | [encoding](api/encoding.md) (conversions only) |
| Compile firmware and process sensor readings | [arduino](api/arduino.md), [firmware](api/firmware.md), [devices](api/devices.md), [sensors](api/sensors.md), [wire](api/wire.md), [modbus](api/modbus.md), [mqtt](api/mqtt.md) |
| Inspect ELF, build UEFI images and read disks | [disk](api/disk.md), [fat](api/fat.md), [initrd](api/initrd.md), [elf](api/elf.md), [pe](api/pe.md), [uefi](api/uefi.md), [devicetree](api/devicetree.md), [multiboot](api/multiboot.md), [psf](api/psf.md) |
| Build forms, panels and web pages | [forms](api/forms.md), [layout](api/layout.md), [datagrid](api/datagrid.md), [ui](api/ui.md), [html](api/html.md), [webapp](api/webapp.md), [http_stream](api/http_stream.md), [multipart](api/multipart.md), [sse](api/sse.md) |
| Generate sound and motion | [music](api/music.md), [pcm](api/pcm.md), [dsp](api/dsp.md), [resample](api/resample.md), [tween](api/tween.md) and the portable Lantern vector library |

With `use std url;`, an embedded module can call `url.ip` to read a bare address without DNS or a third-party URL library. It returns an optional `url.Ip` with canonical text, version and octets. Use [`url.network`](api/url.md#check-a-cidr-block), `url.contains_ip` and `url.contains_network` to test membership of numeric addresses and subnets. Use `url.segment` or `url.decode_segment` to work with one path component. Parsing and resolving full addresses, including `url.Value`, require the native runtime.

The regular native runtime provides timers, `spawn`, `await_rust`, the asynchronous window loop, statistics on CSV byte tables and other standard modules. See the [language guide](language.md) for the default task model and the [toolchain guide](toolchain.md) for importing supported Rust source.
