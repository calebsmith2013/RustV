// SPDX-License-Identifier: GPL-3.0-only
//! Synchronous LanternEngine bindings for native and WebAssembly hosts.
use super::lantern::{rv_Vec2, rv_Vec3};
pub use lantern_engine::{Aabb, Color, Frustum, Mat4, Quat};
use lantern_engine::{Vec2, Vec3};

/// Match the portable pixel API's saturating RGB channels.
pub fn rv_rgb(red: u64, green: u64, blue: u64) -> Color {
    Color::rgb(
        red.min(255) as u8,
        green.min(255) as u8,
        blue.min(255) as u8,
    )
}
// Read the low 24 bits of an integer as `0xRRGGBB`.
pub fn rv_rgb24(pixel: u64) -> Color {
    Color::rgb((pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8)
}
// Pack a color into an unsigned `0xRRGGBB` value.
pub fn rv_pixel(color: Color) -> u64 {
    u64::from(color.argb() & 0xff_ffff)
}
// Return the red channel in the range 0 to 255.
pub fn rv_red(color: Color) -> u64 {
    color.r().into()
}
// Extract the middle byte of an RGB color as an unsigned integer.
pub fn rv_green(color: Color) -> u64 {
    color.g().into()
}
// Read the blue intensity as an integer from 0 to 255.
pub fn rv_blue(color: Color) -> u64 {
    color.b().into()
}
// Interpolate between two colors.
pub fn rv_mix(start: Color, end: Color, amount: f32) -> Color {
    start.mix(end, amount)
}
// Modulate the first color by the second, channel by channel.
pub fn rv_multiply(left: Color, right: Color) -> Color {
    left.multiply(right)
}
// Scale all three channels by a brightness factor.
pub fn rv_shade(color: Color, amount: f32) -> Color {
    color.shade(amount)
}

impl From<Vec2> for rv_Vec2 {
    // Copy both components of a host Vec2 into the RustV point.
    fn from(v: Vec2) -> Self {
        rv_Vec2(v.x, v.y)
    }
}
impl From<rv_Vec2> for Vec2 {
    // Build the host vector from the point's public coordinates.
    fn from(v: rv_Vec2) -> Self {
        Self::new(v.p_x, v.p_y)
    }
}
impl From<Vec3> for rv_Vec3 {
    // Keep the x, y and z component order when crossing into RustV.
    fn from(v: Vec3) -> Self {
        rv_Vec3(v.x, v.y, v.z)
    }
}
impl From<rv_Vec3> for Vec3 {
    // Rebuild the engine vector without changing axes or units.
    fn from(v: rv_Vec3) -> Self {
        Self::new(v.p_x, v.p_y, v.p_z)
    }
}

// Get the normalized two-dimensional direction of a vector.
pub fn rv_unit2(v: rv_Vec2) -> rv_Vec2 {
    Vec2::from(v).normalized().into()
}

// Normalize a spatial vector using the host engine’s vector math.
pub fn rv_unit3(v: rv_Vec3) -> rv_Vec3 {
    Vec3::from(v).normalized().into()
}

// Return the identity matrix.
pub fn rv_identity() -> Mat4 {
    Mat4::IDENTITY
}
// Build a rotation about the x axis in radians.
pub fn rv_rotation_x(radians: f32) -> Mat4 {
    Mat4::rotation_x(radians)
}
// Rotate around the y axis by a radian angle.
pub fn rv_rotation_y(radians: f32) -> Mat4 {
    Mat4::rotation_y(radians)
}
// Return a matrix for rotation in the x-y plane.
pub fn rv_rotation_z(radians: f32) -> Mat4 {
    Mat4::rotation_z(radians)
}
// Create an affine offset matrix.
pub fn rv_translation(offset: rv_Vec3) -> Mat4 {
    Mat4::translation(offset.into())
}
// Build a matrix with independent scale factors for x, y and z.
pub fn rv_scale(factors: rv_Vec3) -> Mat4 {
    Mat4::scale(factors.into())
}
// Multiply the two matrices in the order `left * right`.
pub fn rv_compose(left: Mat4, right: Mat4) -> Mat4 {
    left * right
}
// Construct a quaternion from a rotation axis and angle in radians.
pub fn rv_axis_angle(axis: rv_Vec3, radians: f32) -> Quat {
    Quat::from_axis_angle(axis.into(), radians)
}
// Interpolate two quaternions along a spherical arc.
pub fn rv_slerp(start: Quat, end: Quat, amount: f32) -> Quat {
    start.slerp(end, amount)
}
// Convert an orientation quaternion into a rotation matrix.
pub fn rv_rotation(rotation: Quat) -> Mat4 {
    Mat4::rotation_quat(rotation)
}

// Combine translation, quaternion orientation and scale into a model matrix.
pub fn rv_transform(translation: rv_Vec3, rotation: Quat, scale: rv_Vec3) -> Mat4 {
    Mat4::from_trs(translation.into(), rotation, scale.into())
}

// Build a model matrix using pitch, yaw and roll in radians.
pub fn rv_euler_transform(translation: rv_Vec3, angles: rv_Vec3, scale: rv_Vec3) -> Mat4 {
    Mat4::from_euler_trs(translation.into(), angles.into(), scale.into())
}

// Move an affine position into a new coordinate space, including translation.
pub fn rv_transform_point(matrix: Mat4, point: rv_Vec3) -> rv_Vec3 {
    let [x, y, z, _] = matrix.transform_point(point.into());
    rv_Vec3(x, y, z)
}

// Transform a direction using the linear part of an affine matrix.
pub fn rv_transform_vector(matrix: Mat4, direction: rv_Vec3) -> rv_Vec3 {
    matrix.transform_vector(direction.into()).into()
}

// Transform a surface normal while accounting for unequal axis scales.
pub fn rv_transform_normal(matrix: Mat4, normal: rv_Vec3) -> rv_Vec3 {
    matrix.transform_normal(normal.into()).into()
}

use lantern_engine::{Camera3D, FirstPersonController};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub p_position: rv_Vec3,
    pub p_yaw: f32,
    pub p_pitch: f32,
    pub p_fov: f32,
    pub p_near: f32,
    pub p_far: f32,
}

impl From<Camera3D> for Camera {
    // Pack the host pose, vertical field of view and clipping planes together.
    fn from(value: Camera3D) -> Self {
        rv_camera(
            value.pos.into(),
            value.yaw,
            value.pitch,
            value.fov_y,
            value.near,
            value.far,
        )
    }
}

impl From<Camera> for Camera3D {
    // Unpack the pose and projection without recomputing camera angles.
    fn from(value: Camera) -> Self {
        Self {
            pos: value.p_position.into(),
            yaw: value.p_yaw,
            pitch: value.p_pitch,
            fov_y: value.p_fov,
            near: value.p_near,
            far: value.p_far,
        }
    }
}

// Define a perspective camera with a position, yaw, pitch, vertical field of view and two
// clip distances.
pub fn rv_camera(position: rv_Vec3, yaw: f32, pitch: f32, fov: f32, near: f32, far: f32) -> Camera {
    Camera {
        p_position: position,
        p_yaw: yaw,
        p_pitch: pitch,
        p_fov: fov,
        p_near: near,
        p_far: far,
    }
}

// Create a camera using the engine’s defaults.
pub fn rv_default_camera() -> Camera {
    Camera3D::default().into()
}

// Return the camera’s unit viewing direction.
pub fn rv_forward(camera: Camera) -> rv_Vec3 {
    Camera3D::from(camera).forward().into()
}
// Get the camera’s unit right vector in world space.
pub fn rv_right(camera: Camera) -> rv_Vec3 {
    Camera3D::from(camera).right().into()
}
// Get the camera’s unit up vector.
pub fn rv_up(camera: Camera) -> rv_Vec3 {
    Camera3D::from(camera).up().into()
}

// Return a camera adjusted by relative pointer motion and sensitivity.
pub fn rv_look(camera: Camera, delta: rv_Vec2, sensitivity: f32) -> Camera {
    let mut next = Camera3D::from(camera);
    next.add_mouse_look(delta.p_x, delta.p_y, sensitivity);
    next.into()
}

// Build the matrix that takes world positions into camera space.
pub fn rv_view(camera: Camera) -> Mat4 {
    Camera3D::from(camera).view_matrix()
}
// Compute the perspective projection for the camera’s lens and clipping distances.
pub fn rv_projection(camera: Camera, aspect: f32) -> Mat4 {
    Camera3D::from(camera).projection_matrix(aspect)
}
// Build the combined projection times view matrix.
pub fn rv_view_projection(camera: Camera, aspect: f32) -> Mat4 {
    Camera3D::from(camera).view_projection(aspect)
}

// Build a view matrix from an eye point, target and up direction.
pub fn rv_look_at(eye: rv_Vec3, target: rv_Vec3, up: rv_Vec3) -> Mat4 {
    Mat4::look_at(eye.into(), target.into(), up.into())
}

// Construct a parallel projection from left, right, bottom, top, near and far extents.
pub fn rv_orthographic(
    left: f32,
    right: f32,
    bottom: f32,
    top: f32,
    near: f32,
    far: f32,
) -> Option<Mat4> {
    let x = right - left;
    let y = top - bottom;
    let z = far - near;
    if [x, y, z].iter().any(|v| !v.is_finite() || *v == 0.0) {
        return None;
    }
    let matrix = Mat4 {
        m: [
            [2.0 / x, 0.0, 0.0, -(right + left) / x],
            [0.0, 2.0 / y, 0.0, -(top + bottom) / y],
            [0.0, 0.0, -2.0 / z, -(far + near) / z],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };
    matrix
        .m
        .iter()
        .flatten()
        .all(|n| n.is_finite())
        .then_some(matrix)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projected {
    pub p_pixel: rv_Vec2,
    pub p_depth: f32,
    pub p_inside: bool,
}

/// Divide once by clip-space w. Preserve valid off-screen positions so
/// callers can choose how to lay out labels and edge indicators.
pub fn rv_project(matrix: Mat4, point: rv_Vec3, viewport: rv_Vec2) -> Option<Projected> {
    let [x, y, z, w] = matrix.transform_point(point.into());
    let size = Vec2::from(viewport);
    if !size.is_finite() || size.x <= 0.0 || size.y <= 0.0 || !w.is_finite() || w <= 0.0 {
        return None;
    }
    let pixel = Vec2::new((x / w + 1.0) * 0.5 * size.x, (1.0 - y / w) * 0.5 * size.y);
    let depth = z / w;
    (pixel.is_finite() && depth.is_finite()).then(|| Projected {
        p_pixel: pixel.into(),
        p_depth: depth,
        p_inside: x.abs() <= w && y.abs() <= w && z.abs() <= w,
    })
}

// Create an axis-aligned bounding box from its minimum and maximum corners.
pub fn rv_bounds(minimum: rv_Vec3, maximum: rv_Vec3) -> Aabb {
    Aabb::new(minimum.into(), maximum.into())
}
// Build a box around a center using full x, y and z dimensions.
pub fn rv_centered_bounds(center: rv_Vec3, size: rv_Vec3) -> Aabb {
    Aabb::from_center_size(center.into(), size.into())
}
// Read the corner containing the smallest coordinate on each axis.
pub fn rv_bounds_min(bounds: Aabb) -> rv_Vec3 {
    bounds.min.into()
}
// Return the corner containing the largest coordinate on each axis.
pub fn rv_bounds_max(bounds: Aabb) -> rv_Vec3 {
    bounds.max.into()
}
// Find the midpoint between the minimum and maximum corners.
pub fn rv_bounds_center(bounds: Aabb) -> rv_Vec3 {
    bounds.center().into()
}
// Return the three full side lengths as a vector.
pub fn rv_bounds_size(bounds: Aabb) -> rv_Vec3 {
    bounds.size().into()
}
// Enclose a transformed local box in an axis-aligned world box.
pub fn rv_transform_bounds(bounds: Aabb, transform: Mat4) -> Aabb {
    lantern_engine::transform_aabb(bounds, transform)
}
// Compute an axis-aligned box enclosing both inputs.
pub fn rv_bounds_union(left: Aabb, right: Aabb) -> Aabb {
    left.union(right)
}
// Test two boxes for overlap in the same coordinate space.
pub fn rv_intersects(left: Aabb, right: Aabb) -> bool {
    left.intersects(right)
}
// Check whether a point lies in a box.
pub fn rv_contains(bounds: Aabb, point: rv_Vec3) -> bool {
    bounds.contains(point.into())
}
// Extract the viewing volume from a view-projection matrix.
pub fn rv_frustum(view_projection: Mat4) -> Frustum {
    Frustum::from_matrix(view_projection)
}
// Check a world-space bounding box against a frustum.
pub fn rv_visible(frustum: Frustum, bounds: Aabb) -> bool {
    frustum.intersects_aabb(bounds)
}
// Test a model’s local bounds after applying its instance transform.
pub fn rv_visible_instance(frustum: Frustum, bounds: Aabb, transform: Mat4) -> bool {
    frustum.intersects_transformed_aabb(bounds, transform)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub p_origin: rv_Vec3,
    pub p_direction: rv_Vec3,
}

// Evaluate a ray at a given distance by adding its scaled direction to its origin.
pub fn rv_ray_at(ray: Ray, distance: f32) -> rv_Vec3 {
    let origin = Vec3::from(ray.p_origin);
    (origin + Vec3::from(ray.p_direction) * distance).into()
}

// Find the first ray intersection with a box up to a finite nonnegative limit.
pub fn rv_ray_distance(ray: Ray, bounds: Aabb, limit: f32) -> Option<f32> {
    if !limit.is_finite() || limit < 0.0 {
        return None;
    }
    let ray = lantern_engine::Ray3 {
        origin: ray.p_origin.into(),
        dir: ray.p_direction.into(),
    };
    bounds.ray_intersection(ray, limit)
}

// Construct a ray through a pixel measured from the viewport’s top left.
pub fn rv_screen_ray(camera: Camera, point: rv_Vec2, viewport: rv_Vec2) -> Option<Ray> {
    Camera3D::from(camera)
        .screen_ray(point.into(), viewport.into())
        .map(|ray| Ray {
            p_origin: ray.origin.into(),
            p_direction: ray.dir.into(),
        })
}

/// Parameters shared by FirstPersonController's analog movement interface.
/// Input devices and their settings belong to the embedding host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controller {
    pub p_camera: Camera,
    pub p_velocity: rv_Vec3,
    pub p_walk_speed: f32,
    pub p_sprint_speed: f32,
    pub p_jump_speed: f32,
    pub p_gravity: f32,
    pub p_eye_height: f32,
    pub p_ground_acceleration: f32,
    pub p_air_acceleration: f32,
    pub p_grounded: bool,
}

impl From<(FirstPersonController, Camera3D)> for Controller {
    // Snapshot the updated camera, velocity, movement settings and ground contact.
    fn from((body, camera): (FirstPersonController, Camera3D)) -> Self {
        Self {
            p_camera: camera.into(),
            p_velocity: body.velocity.into(),
            p_walk_speed: body.walk_speed,
            p_sprint_speed: body.sprint_speed,
            p_jump_speed: body.jump_speed,
            p_gravity: body.gravity,
            p_eye_height: body.eye_height,
            p_ground_acceleration: body.ground_acceleration,
            p_air_acceleration: body.air_acceleration,
            p_grounded: body.grounded,
        }
    }
}

impl Controller {
    // Restore the camera and character state before simulating the next step.
    pub fn apply_to(self, body: &mut FirstPersonController, camera: &mut Camera3D) {
        *camera = self.p_camera.into();
        body.velocity = self.p_velocity.into();
        body.walk_speed = self.p_walk_speed;
        body.sprint_speed = self.p_sprint_speed;
        body.jump_speed = self.p_jump_speed;
        body.gravity = self.p_gravity;
        body.eye_height = self.p_eye_height;
        body.ground_acceleration = self.p_ground_acceleration;
        body.air_acceleration = self.p_air_acceleration;
        body.grounded = self.p_grounded;
    }
}

// Initialize first-person movement state for a camera.
pub fn rv_controller(camera: Camera) -> Controller {
    (FirstPersonController::default(), Camera3D::from(camera)).into()
}

// Advance a controller by a time step in seconds and return the updated state.
#[allow(clippy::too_many_arguments)]
pub fn rv_move<S: Clone>(
    scene: S,
    state: Controller,
    dt: f32,
    movement: rv_Vec2,
    sprint: bool,
    jump: bool,
    ground: impl Fn(S, rv_Vec3) -> f32,
    blocked: impl Fn(S, rv_Vec3) -> bool,
) -> Controller {
    let mut body = FirstPersonController::default();
    let mut camera = Camera3D::default();
    state.apply_to(&mut body, &mut camera);
    body.update_with_movement(
        &mut camera,
        dt,
        movement.into(),
        sprint,
        jump,
        |p| ground(scene.clone(), p.into()),
        |p| blocked(scene.clone(), p.into()),
    );
    (body, camera).into()
}

// The input reference is valid only during the synchronous update. The
// engine owns all device state. Querying keys never copies a device or
// allocates a string for its name.
pub use lantern_engine::{GamepadAxis, GamepadButton, Key, MouseButton};
pub type Input<'a> = &'a lantern_engine::Input;

// Check whether a keyboard key is held in the current snapshot.
pub fn rv_down(input: Input<'_>, key: Key) -> bool {
    input.down(key)
}
// Test for a new key press during the update.
pub fn rv_pressed(input: Input<'_>, key: Key) -> bool {
    input.pressed(key)
}
// Check for a keyboard repeat event for the specified key.
pub fn rv_repeated(input: Input<'_>, key: Key) -> bool {
    input.repeated(key)
}
// Read the current held state of a mouse button.
pub fn rv_mouse_down(input: Input<'_>, button: MouseButton) -> bool {
    input.mouse_down(button)
}
// Detect a button’s transition to pressed.
pub fn rv_mouse_pressed(input: Input<'_>, button: MouseButton) -> bool {
    input.mouse_pressed(button)
}
// Test whether the specified mouse button was released this update.
pub fn rv_mouse_released(input: Input<'_>, button: MouseButton) -> bool {
    input.mouse_released(button)
}
// Read the mouse position supplied by the host as a `lantern.Vec2`.
pub fn rv_mouse(input: Input<'_>) -> rv_Vec2 {
    rv_Vec2(input.mouse_x as f32, input.mouse_y as f32)
}
// Return the relative motion reported in this input update.
pub fn rv_mouse_delta(input: Input<'_>) -> rv_Vec2 {
    rv_Vec2(input.mouse_dx, input.mouse_dy)
}
// Read the precise horizontal and vertical scroll amounts.
pub fn rv_wheel(input: Input<'_>) -> rv_Vec2 {
    rv_Vec2(input.mouse_wheel_precise_x, input.mouse_wheel_precise_y)
}
// Copy the current typed characters into a RustV string.
pub fn rv_text_input(input: Input<'_>) -> String {
    input.text_input().to_owned()
}
// Tell whether the input snapshot reports a connected gamepad.
pub fn rv_gamepad_connected(input: Input<'_>) -> bool {
    input.gamepad_connected()
}
// Read the floating-point value of the chosen controller axis.
pub fn rv_gamepad_axis(input: Input<'_>, axis: GamepadAxis) -> f32 {
    input.gamepad_axis(axis)
}
// Check whether a physical gamepad button is held.
pub fn rv_gamepad_down(input: Input<'_>, button: GamepadButton) -> bool {
    input.gamepad_down(button)
}
// Detect the start of a gamepad button press.
pub fn rv_gamepad_pressed(input: Input<'_>, button: GamepadButton) -> bool {
    input.gamepad_pressed(button)
}
// Read the release edge for a gamepad button.
pub fn rv_gamepad_released(input: Input<'_>, button: GamepadButton) -> bool {
    input.gamepad_released(button)
}
