# Draw and handle input in a LanternEngine host

Use these synchronous callbacks when the host owns the frame and controls. `use lantern engine;` includes [Lantern vectors](lantern.md). Pass `engine.Canvas` through `rustv::engine::with_canvas` and lend an `engine.Input` for one update. The [embedding guide](../embedded.md) shows how to link the callbacks with a compatible engine. Each example is a separate module for `rustv1 emit-sync`, so it can omit `main`.

## Read and write packed RGB

Pass `0x2040ff` to `swap_rb` to get `0xff4020`. The example keeps green and swaps red with blue. The packed value carries no alpha channel.

```rustv
use lantern engine;

fn swap_rb(int packed) -> int {
    let ink = engine.rgb24(packed);
    let swapped = engine.rgb(engine.blue(ink), engine.green(ink), engine.red(ink));
    return engine.pixel(swapped);
}
```

### `engine.rgb`

Construct an engine color from red, green and blue channels. Each unsigned input above 255 becomes 255.

### `engine.rgb24`

Read the low 24 bits of an integer as `0xRRGGBB`. Higher bits are ignored, so pass opacity separately to drawing functions that support it.

### `engine.red`

Return the red channel in the range 0 to 255. This is the high byte of the packed RGB value.

### `engine.green`

Extract the middle byte of an RGB color as an unsigned integer. Reuse it when adjusting only the other channels.

### `engine.blue`

Read the blue intensity as an integer from 0 to 255. This is the low byte of `engine.pixel`.

### `engine.pixel`

Pack a color into an unsigned `0xRRGGBB` value. Pass the result to `engine.rgb24` to reconstruct the color or to a portable drawing API that accepts packed RGB.

## Tint a selected item

Use a white tint to keep the base color. A tinted selection ramps toward a brighter shade as `progress` goes from 0 to 1.

```rustv
use lantern engine;

fn highlight(engine.Color base, engine.Color tint, f32 progress) -> engine.Color {
    let selected = engine.shade(engine.multiply(base, tint), 1.25);
    return engine.mix(base, selected, progress);
}
```

### `engine.multiply`

Modulate the first color by the second, channel by channel. A zero channel in the tint suppresses that component and 255 preserves it.

### `engine.shade`

Scale all three channels by a brightness factor. Use 1.0 for unchanged brightness. A gain above 1 can saturate the brightest channels.

### `engine.mix`

Interpolate between two colors. Use 0.0 for `start`, 1.0 for `end` and intermediate values for a gradual transition. Byte channels lose fractional precision.

## Paint a frame at its logical size

Draw the background before the small marker. The host can scale the frame for a high-density display, so compute the center in the canvas’s own units. The transparent branch leaves room for content underneath.

```rustv
use lantern engine;

fn backdrop(engine.Canvas canvas, bool overlay) {
    let w = engine.canvas_width(canvas);
    let h = engine.canvas_height(canvas);
    let sky = engine.rgb24(0x193153);
    let ink = engine.rgb24(0xfff1a8);
    if overlay {
        engine.clear_transparent(canvas);
    } else {
        engine.clear(canvas, sky);
        engine.vertical_gradient(canvas, 0i64, 0i64, w, h, sky, engine.rgb24(0x725a87));
    }
    let x = w / 2i64;
    let y = h / 2i64;
    engine.set(canvas, x, y, ink);
    engine.blend(canvas, x + 1i64, y, ink, 128);
}
```

### `engine.canvas_width`

Get the logical width of the borrowed frame. Use this signed value when centering, clipping or positioning from the right edge.

### `engine.canvas_height`

Get the frame’s logical height in drawing units. The bottom row is one unit before the height.

### `engine.clear`

Fill the entire frame with an opaque color. This also changes pixels outside the active clip, so use `engine.rect` for a partial clear.

### `engine.clear_transparent`

Reset the whole frame to transparent, including areas outside the current clip. Use this at the start of a composited layer.

### `engine.vertical_gradient`

Fill a rectangle with a vertical transition between two colors. Give a top-left origin, width and height in logical units, followed by the top and bottom colors.

### `engine.set`

Paint one logical pixel with an opaque color. Coordinates use a top-left origin. A point outside the current clip has no visible effect.

### `engine.blend`

Blend a color over one logical pixel. Alpha is an unsigned byte in effect, with 0 leaving the pixel unchanged and values at or above 255 covering it.

## Clip a progress bar

Send a signed fill width in logical units. The clip keeps a wide fill inside the track. Pop the clip before outlining the bar so further drawing sees the host’s previous clip.

```rustv
use lantern engine;

fn progress(engine.Canvas canvas, i64 filled) -> bool {
    let mint = engine.rgb24(0x81e3ce);
    let dark = engine.rgb24(0x183039);
    engine.blend_rounded_rect(canvas, 6i64, 8i64, 108i64, 22i64, 6i64, dark, 140);
    engine.rounded_rect(canvas, 6i64, 6i64, 108i64, 22i64, 6i64, dark);
    engine.push_clip(canvas, 10i64, 10i64, 100i64, 14i64);
    if filled > 0i64 {
        engine.rect(canvas, 10i64, 10i64, filled, 14i64, mint);
    }
    let restored = engine.pop_clip(canvas);
    engine.rect_outline(canvas, 10i64, 10i64, 100i64, 14i64, mint);
    return restored;
}
```

### `engine.rounded_rect`

Draw a solid panel with rounded corners. Specify the top-left position, full dimensions and integer corner radius in logical units.

### `engine.blend_rounded_rect`

Composite a rounded panel over the existing frame. Its last parameter controls opacity from 0 to 255. Larger values behave like 255.

### `engine.push_clip`

Restrict subsequent drawing to the intersection of a rectangle and the current clip. Each push saves a level to restore, even if the intersection is empty. Frame clears bypass clipping.

### `engine.rect`

Fill a rectangle at a signed top-left position. Give width and height as extents. The active clip limits the painted area.

### `engine.pop_clip`

Restore the clipping region saved by the last RustV push. Returns `false` if there is no such level. Leaving the callback restores any remaining levels without disturbing the host’s clip.

### `engine.rect_outline`

Trace the edges of a rectangle while keeping its interior visible. Use the same origin and dimensions as `engine.rect` to border an existing fill.

## Draw a route with a location marker

Combine a thin guide, a wide path and a round marker. The triangle points from the marker toward the next position. Use a canvas at least 100 by 60 logical units to see the full shape.

```rustv
use lantern engine;

fn route(engine.Canvas canvas) {
    let path = engine.rgb24(0x5c91d8);
    let ink = engine.rgb24(0xfff5de);
    engine.line(canvas, 8i64, 44i64, 92i64, 44i64, path);
    engine.line_thick(canvas, 8i64, 44i64, 60i64, 24i64, 3.0, path);
    engine.circle(canvas, 60i64, 24i64, 7.0, path);
    engine.circle_outline(canvas, 60i64, 24i64, 7.0, 2.0, ink);
    engine.triangle(canvas, 72i64, 18i64, 84i64, 24i64, 72i64, 30i64, ink);
}
```

### `engine.line`

Draw a thin line between two signed coordinate pairs. Give both endpoints in the same logical canvas space.

### `engine.line_thick`

Draw a line with an explicit floating-point stroke width. Pass a positive thickness after the second endpoint and before the color.

### `engine.circle`

Paint a filled disk at the specified center. The radius is a floating-point distance in logical units.

### `engine.circle_outline`

Draw a ring around a center without filling the middle. Specify the radius first and the stroke thickness second.

### `engine.triangle`

Fill the area enclosed by three coordinate pairs. For a hollow shape, connect the same vertices with three `engine.line` calls.

## Center a caption

Measure the finished string at the same scale used for drawing. Signed coordinates also work when a long caption extends past the frame.

```rustv
use lantern engine;

fn caption(engine.Canvas canvas, text message) {
    let size = engine.measure(message, 2i64);
    let x = (engine.canvas_width(canvas) - size.width) / 2i64;
    let y = (engine.canvas_height(canvas) - size.height) / 2i64;
    engine.label(canvas, x, y, 2i64, message, engine.rgb24(0xffffff));
}
```

### `engine.measure`

Compute the logical `width` and `height` of scaled engine text. The returned `engine.TextSize` has signed fields and needs no canvas.

### `engine.label`

Draw text at a logical top-left position with the engine’s scaled font. Give a positive integer scale before the string. Position with `engine.measure` to align several labels.

## Read keyboard shortcuts and typed text

Use key states for shortcuts and the text event stream for characters. Let the host keep the edit buffer and consume one `Edit` result per tick. This avoids adding a character twice by processing the same event on every draw.

```rustv
use lantern engine;

struct Edit(text inserted, bool submit, bool erase, bool move_left);

fn edit(engine.Input input) -> Edit {
    let erase = engine.pressed(input, engine.Key::Backspace) ||
                engine.repeated(input, engine.Key::Backspace);
    return Edit(engine.text_input(input), engine.pressed(input, engine.Key::Return),
                erase, engine.down(input, engine.Key::Left));
}
```

### `engine.down`

Check whether a keyboard key is held in the current snapshot. Poll this for continuous controls such as movement.

### `engine.pressed`

Test for a new key press during the update. Use this transition for a one-time action such as submitting a form.

### `engine.repeated`

Check for a keyboard repeat event for the specified key. Combine it with `engine.pressed` when an initial press should also act immediately.

### `engine.text_input`

Copy the current typed characters into a RustV string. This may contain several characters or be empty. Use separate key queries for editing commands.

## Track a mouse drag

Save the start position on the press, accumulate movement while held, then finish on release. Scroll can arrive separately from the drag. Map positions into the frame’s coordinate system if the host scales its display.

```rustv
use lantern engine;

copy struct Drag(lantern.Vec2 point, lantern.Vec2 delta, f32 scroll,
                 bool start, bool active, bool finish);

fn pointer(engine.Input input) -> Drag {
    let left = engine.MouseButton::Left;
    let scroll = engine.wheel(input);
    return Drag(engine.mouse(input), engine.mouse_delta(input), scroll.y,
                engine.mouse_pressed(input, left), engine.mouse_down(input, left),
                engine.mouse_released(input, left));
}
```

### `engine.mouse`

Read the mouse position supplied by the host as a `lantern.Vec2`. Use the `x` and `y` components for hit testing.

### `engine.mouse_delta`

Return the relative motion reported in this input update. Apply each delta once when dragging or turning a camera.

### `engine.wheel`

Read the precise horizontal and vertical scroll amounts. Preserve the floating-point components for devices that send fractional steps.

### `engine.mouse_pressed`

Detect a button’s transition to pressed. Capture the drag origin or begin a selection at this point.

### `engine.mouse_down`

Read the current held state of a mouse button. A held button can stay true across many input updates.

### `engine.mouse_released`

Test whether the specified mouse button was released this update. Commit a drag even when the held state is already false.

## Use a gamepad stick and button

Check for a connected controller before updating the prompt. Return the horizontal stick value only while the south button is held. The two edge flags let the host start and finish a gesture exactly once.

```rustv
use lantern engine;

copy struct Gesture(f32 offset, bool started, bool finished);

fn gesture(engine.Input input) -> option<Gesture> {
    if !engine.gamepad_connected(input) { return none(); }
    let button = engine.GamepadButton::South;
    let x = engine.gamepad_axis(input, engine.GamepadAxis::LeftX);
    let active = engine.gamepad_down(input, button);
    let offset = if active { x } else { 0.0 };
    return some(Gesture(offset, engine.gamepad_pressed(input, button),
                        engine.gamepad_released(input, button)));
}
```

### `engine.gamepad_connected`

Tell whether the input snapshot reports a connected gamepad. Check before interpreting a neutral axis as an intentional stop.

### `engine.gamepad_axis`

Read the floating-point value of the chosen controller axis. Use `LeftX` and `LeftY` together for the left stick and apply your own movement threshold.

### `engine.gamepad_down`

Check whether a physical gamepad button is held. Button names such as `South` refer to position on the pad.

### `engine.gamepad_pressed`

Detect the start of a gamepad button press. Use the edge to trigger an action once while the button remains down.

### `engine.gamepad_released`

Read the release edge for a gamepad button. This lets a handler finish a gesture separately from processing held input.

## Turn a direction into a fixed length step

Normalize nonzero directions before multiplying by a speed or distance. For example, `planar(lantern.Vec2(3.0, 4.0))` produces a vector of length 10 with components 6 and 8.

```rustv
use lantern engine;

fn planar(lantern.Vec2 direction) -> lantern.Vec2 {
    return lantern.scale(engine.unit2(direction), 10.0);
}

fn offset(lantern.Vec3 direction, f32 distance) -> lantern.Vec3 {
    return lantern.scale3(engine.unit3(direction), distance);
}
```

### `engine.unit2`

Get the normalized two-dimensional direction of a vector. Use a nonzero input when you need a unit length and handle idle controls before normalization.

### `engine.unit3`

Normalize a spatial vector using the host engine’s vector math. Pass a nonzero displacement to discard the original distance while preserving the direction.

## Assemble a model matrix

Scale a point in local space, rotate it and then position it in the world. Composition applies the right operand first. Pass zero for any angle you want to leave unchanged. The disabled branch returns an unchanged coordinate system.

```rustv
use lantern engine;

fn model(lantern.Vec3 offset, lantern.Vec3 angles, bool enabled) -> engine.Mat4 {
    if !enabled { return engine.identity(); }
    let size = engine.scale(lantern.Vec3(2.0, 1.0, 1.0));
    let roll = engine.rotation_z(angles.z);
    let pitch = engine.rotation_x(angles.x);
    let yaw = engine.rotation_y(angles.y);
    let turn = engine.compose(yaw, engine.compose(pitch, roll));
    return engine.compose(engine.translation(offset), engine.compose(turn, size));
}
```

### `engine.identity`

Return the identity matrix. It leaves points and directions unchanged and is a useful starting value when accumulating transforms.

### `engine.scale`

Build a matrix with independent scale factors for x, y and z. Scale local dimensions before translating to avoid scaling the object’s position.

### `engine.rotation_x`

Build a rotation about the x axis in radians. This turns the y and z components and leaves x unchanged.

### `engine.rotation_y`

Rotate around the y axis by a radian angle. For an upright model, use this matrix for yaw.

### `engine.rotation_z`

Return a matrix for rotation in the x-y plane. Supply roll in radians or convert degrees with `math.radians`.

### `engine.compose`

Multiply the two matrices in the order `left * right`. Applying the result to a position applies `right` first, then `left`.

### `engine.translation`

Create an affine offset matrix. The offset moves positions and leaves direction vectors unchanged.

## Interpolate a turn

Create two orientations around the same vertical axis. At the midpoint of a quarter turn, the local forward vector has turned by 45 degrees. Pass a fraction from 0 to 1 to animate it.

```rustv
use lantern engine;
use std math;

fn facing(f32 fraction) -> lantern.Vec3 {
    let vertical = lantern.Vec3(0.0, 1.0, 0.0);
    let start = engine.axis_angle(vertical, 0.0);
    let end = engine.axis_angle(vertical, math.radians(90.0));
    let q = engine.slerp(start, end, fraction);
    return engine.transform_vector(engine.rotation(q), lantern.Vec3(0.0, 0.0, -1.0));
}
```

### `engine.axis_angle`

Construct a quaternion from a rotation axis and angle in radians. Use a unit axis to specify the direction of rotation.

### `engine.slerp`

Interpolate two quaternions along a spherical arc. Pass 0 for the starting orientation, 1 for the end and a time fraction for smooth intermediate turns.

### `engine.rotation`

Convert an orientation quaternion into a rotation matrix. Compose it with other transforms or pass it straight to `engine.transform_vector`.

### `engine.transform_vector`

Transform a direction using the linear part of an affine matrix. It includes scale and rotation and ignores translation. Normalize again if you need unit length.

## Place a surface under uneven scale

The model stretches along x, so a surface normal needs a different transformation from a tangent. Use the quaternion form when animating a pose and the Euler form for a static orientation specified in radians.

```rustv
use lantern engine;

copy struct Surface(lantern.Vec3 point, lantern.Vec3 normal);

fn place(lantern.Vec3 origin, engine.Quat turn, Surface local) -> Surface {
    let scale = lantern.Vec3(2.0, 1.0, 1.0);
    let world = engine.transform(origin, turn, scale);
    return Surface(engine.transform_point(world, local.point),
                   engine.transform_normal(world, local.normal));
}

fn fixed_pose(lantern.Vec3 origin, f32 yaw) -> engine.Mat4 {
    return engine.euler_transform(origin, lantern.Vec3(0.0, yaw, 0.0),
                                  lantern.Vec3(2.0, 1.0, 1.0));
}
```

### `engine.transform`

Combine translation, quaternion orientation and scale into a model matrix. The resulting transform scales the local geometry, rotates it and adds the translation.

### `engine.euler_transform`

Build a model matrix using pitch, yaw and roll in radians. The angle vector stores them in x, y and z. Matrix order is translation, yaw, pitch, roll, scale.

### `engine.transform_point`

Move an affine position into a new coordinate space, including translation. This returns x, y and z directly. Use `engine.project` when a perspective divide is needed.

### `engine.transform_normal`

Transform a surface normal while accounting for unequal axis scales. Use an invertible model transform so the normal stays perpendicular to the transformed surface.

## Turn the camera and locate a marker

Start at eye level and apply a mouse delta. The marker sits four units in front of the adjusted camera, one unit to the right and half a unit above. Keep the returned camera for the next tick.

```rustv
use lantern engine;
use std math;

fn initial() -> engine.Camera {
    let eye = lantern.Vec3(0.0, 1.6, 0.0);
    return engine.camera(eye, 0.0, 0.0, math.radians(60.0), 0.1, 100.0);
}

fn turn(engine.Camera camera, engine.Input input) -> engine.Camera {
    return engine.look(camera, engine.mouse_delta(input), 0.004);
}

fn marker(engine.Camera camera) -> lantern.Vec3 {
    let front = lantern.scale3(engine.forward(camera), 4.0);
    let side = engine.right(camera);
    let lift = lantern.scale3(engine.up(camera), 0.5);
    return lantern.add3(camera.position, lantern.add3(front, lantern.add3(side, lift)));
}
```

### `engine.camera`

Define a perspective camera with a position, yaw, pitch, vertical field of view and two clip distances. Angles use radians. Choose a positive `near` and a larger `far`. These six fields are also readable on the returned value.

### `engine.look`

Return a camera adjusted by relative pointer motion and sensitivity. Horizontal motion updates yaw, positive vertical motion reduces pitch and the host limits the pitch. Save the result to accumulate changes.

### `engine.forward`

Return the camera’s unit viewing direction. At zero yaw and pitch this points along negative z. Scale it to locate a point straight ahead.

### `engine.right`

Get the camera’s unit right vector in world space. Use it to offset a marker horizontally relative to the view.

### `engine.up`

Get the camera’s unit up vector. It follows the camera orientation, so a vertical offset in the view can also change world depth.

## Project a world label onto the viewport

Compute the matrix once for a frame. The two matrix builders below are equivalent. A point can have valid screen coordinates yet fall outside the visible region, so the label function checks `inside` too.

```rustv
use lantern engine;

fn combined(engine.Camera camera, f32 aspect) -> engine.Mat4 {
    return engine.view_projection(camera, aspect);
}

fn separate(engine.Camera camera, f32 aspect) -> engine.Mat4 {
    return engine.compose(engine.projection(camera, aspect), engine.view(camera));
}

fn label_pixel(engine.Mat4 vp, lantern.Vec3 point, lantern.Vec2 size) -> option<lantern.Vec2> {
    let some(p) = engine.project(vp, point, size) else { return none(); };
    return if p.inside { some(p.pixel) } else { none() };
}
```

### `engine.view`

Build the matrix that takes world positions into camera space. Apply it on the right of the projection matrix.

### `engine.projection`

Compute the perspective projection for the camera’s lens and clipping distances. Pass width divided by height as the aspect ratio and skip zero-sized viewports.

### `engine.view_projection`

Build the combined projection times view matrix. Reuse it for projecting points and constructing a frustum for the same camera and aspect ratio.

### `engine.project`

Map a world point to top-left pixel coordinates and signed depth. `inside` includes both viewport and depth bounds, with depth from −1 at the near plane to 1 at the far plane. Off-screen points can still yield `some`. Invalid dimensions, nonfinite results and points behind a perspective camera give `none()`.

## Build a front elevation view

Place the eye ten units in front of the origin and aim along negative z. The orthographic window spans eight by six world units. Objects at different distances keep the same apparent size.

```rustv
use lantern engine;

fn elevation() -> option<engine.Mat4> {
    let eye = lantern.Vec3(0.0, 0.0, 10.0);
    let target = lantern.Vec3(0.0, 0.0, 0.0);
    let view = engine.look_at(eye, target, lantern.Vec3(0.0, 1.0, 0.0));
    let some(proj) = engine.orthographic(-4.0, 4.0, -3.0, 3.0, 1.0, 20.0)
        else { return none(); };
    return some(engine.compose(proj, view));
}
```

### `engine.look_at`

Build a view matrix from an eye point, target and up direction. Use distinct points and an up vector that is independent of the line of sight.

### `engine.orthographic`

Construct a parallel projection from left, right, bottom, top, near and far extents. A zero or nonfinite span or nonfinite matrix gives `none()`. Compose the result on the left of the view.

## Inspect the dimensions of a box

A box with x coordinates −2 and 4 has center x = 1 and full width 6. Recover the same box from its center and size, then compare the two corners.

```rustv
use lantern engine;

fn same_corners() -> bool {
    let low = lantern.Vec3(-2.0, 0.0, 1.0);
    let high = lantern.Vec3(4.0, 2.0, 3.0);
    let original = engine.bounds(low, high);
    let center = engine.bounds_center(original);
    let size = engine.bounds_size(original);
    let copy_box = engine.centered_bounds(center, size);
    return engine.bounds_min(copy_box) == low && engine.bounds_max(copy_box) == high;
}
```

### `engine.bounds`

Create an axis-aligned bounding box from its minimum and maximum corners. Give the lower value first on each axis and keep the two corners in the same space.

### `engine.centered_bounds`

Build a box around a center using full x, y and z dimensions. Each side extends half the corresponding size from the center.

### `engine.bounds_min`

Read the corner containing the smallest coordinate on each axis. Use its y component for the bottom of an upright world-space box.

### `engine.bounds_max`

Return the corner containing the largest coordinate on each axis. Subtract the minimum corner to obtain the full dimensions.

### `engine.bounds_center`

Find the midpoint between the minimum and maximum corners. This is the center of the enclosing box, which can differ from the model’s origin.

### `engine.bounds_size`

Return the three full side lengths as a vector. Use them directly with `engine.centered_bounds` to reconstruct a box.

## Combine and compare occupied areas

Move a local box into the same world space as a second one. Compare the actual boxes for overlap. Their combined envelope can contain empty space between them.

```rustv
use lantern engine;

copy struct Overlap(engine.Aabb envelope, bool touching, bool inside);

fn compare(engine.Aabb local, engine.Mat4 model,
           engine.Aabb other, lantern.Vec3 point) -> Overlap {
    let world = engine.transform_bounds(local, model);
    let both = engine.bounds_union(world, other);
    let inside = engine.contains(world, point) || engine.contains(other, point);
    return Overlap(both, engine.intersects(world, other), inside);
}
```

### `engine.transform_bounds`

Enclose a transformed local box in an axis-aligned world box. Rotation can make the enclosure larger than the oriented object.

### `engine.bounds_union`

Compute an axis-aligned box enclosing both inputs. Use this to group nearby objects for a single coarse visibility test.

### `engine.intersects`

Test two boxes for overlap in the same coordinate space. Use this as a preliminary check before any more precise shape comparison.

### `engine.contains`

Check whether a point lies in a box. Transform the point or the bounds first if one is in object space and the other in world space.

## Skip groups outside the camera view

Compute a viewing volume once per frame. Check a group’s world bounds first, then the local box of a particular instance using its model matrix.

```rustv
use lantern engine;

fn in_view(engine.Mat4 vp, engine.Aabb group, engine.Aabb local,
           engine.Mat4 model) -> bool {
    let volume = engine.frustum(vp);
    return engine.visible(volume, group) && engine.visible_instance(volume, local, model);
}
```

### `engine.frustum`

Extract the viewing volume from a view-projection matrix. Reuse the volume until the camera or projection changes.

### `engine.visible`

Check a world-space bounding box against a frustum. A positive answer means it may be in view. Other objects can still obscure it.

### `engine.visible_instance`

Test a model’s local bounds after applying its instance transform. Pass the local box and model matrix separately to avoid transforming an already placed box twice.

## Pick a box with the pointer

Use the same pixel units for the pointer and viewport. The result is the first contact with the world-space box within the chosen distance. An invalid viewport or a miss produces `none()`.

```rustv
use lantern engine;

fn pick(engine.Camera camera, lantern.Vec2 pointer, lantern.Vec2 size,
        engine.Aabb world) -> option<lantern.Vec3> {
    let some(ray) = engine.screen_ray(camera, pointer, size) else { return none(); };
    let some(distance) = engine.ray_distance(ray, world, camera.far)
        else { return none(); };
    return some(engine.ray_at(ray, distance));
}
```

### `engine.screen_ray`

Construct a ray through a pixel measured from the viewport’s top left. The result has an `origin` and `direction`. Handle `none()` for invalid coordinates or a viewport with a nonpositive dimension.

### `engine.ray_distance`

Find the first ray intersection with a box up to a finite nonnegative limit. An origin inside the box gives distance zero. A miss or invalid limit gives `none()`.

### `engine.ray_at`

Evaluate a ray at a given distance by adding its scaled direction to its origin. Use the distance from `engine.ray_distance` to recover a hit position.

## Step a first-person controller

Keep the controller between updates. Here the shared scene is a single ground height. The floor callback returns that height, and the second callback rejects positions past the back wall. Feed a fresh press into `jump` and a held state into `sprint`.

```rustv
use lantern engine;

fn initial() -> engine.Controller {
    return engine.controller(engine.default_camera());
}

fn floor(f32 height, lantern.Vec3 point) -> f32 {
    return height;
}

fn blocked(f32 height, lantern.Vec3 point) -> bool {
    return point.z < -4.0;
}

fn tick(engine.Controller previous, f32 seconds, lantern.Vec2 direction,
        bool sprint, bool jump) -> engine.Controller {
    return engine.move(0.0, previous, seconds, direction, sprint, jump, floor, blocked);
}
```

### `engine.default_camera`

Create a camera using the engine’s defaults. Use it as an initial viewpoint or pass it to `engine.controller` to start a movement simulation.

### `engine.controller`

Initialize first-person movement state for a camera. The result carries the camera, velocity, grounded flag and tuning fields such as `walk_speed`, `gravity` and `eye_height`.

### `engine.move`

Advance a controller by a time step in seconds and return the updated state. Movement x is right and y is forward. Both callbacks receive the same scene value and a candidate position. Return a ground height from the first and a blocking decision from the second. Read the new viewpoint from the result’s `camera` field.
