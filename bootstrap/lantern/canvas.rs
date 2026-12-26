// SPDX-License-Identifier: GPL-3.0-only
// This file is embedded in the synchronous engine module alongside the engine bindings.
use lantern_engine::{Frame, FrameBlend, FrameClip};
use std::cell::RefCell;

struct CanvasState<'frame> {
    frame: &'frame mut Frame,
    clips: Vec<Option<FrameClip>>,
}

impl Drop for CanvasState<'_> {
    // Restore the clip active on entry even when drawing exits early.
    fn drop(&mut self) {
        // A short-circuit return in a RustV drawing function must not leave
        // later passes clipped, or remove a clip inherited from the host.
        if let Some(previous) = self.clips.first() {
            self.frame.restore_clip(*previous);
        }
    }
}

#[derive(Clone, Copy)]
pub struct Canvas<'scope, 'frame>(&'scope RefCell<CanvasState<'frame>>);

/// Borrow the active frame for exactly one synchronous callback. Short
/// internal borrows keep copied handles safe even across nested RustV calls.
pub fn with_canvas<T>(frame: &mut Frame, draw: impl FnOnce(Canvas<'_, '_>) -> T) -> T {
    let state = RefCell::new(CanvasState {
        frame,
        clips: Vec::new(),
    });
    draw(Canvas(&state))
}

// Get the logical width of the borrowed frame.
pub fn rv_canvas_width(canvas: Canvas<'_, '_>) -> i64 {
    canvas.0.borrow().frame.logical_extent().0 as i64
}

// Get the frame’s logical height in drawing units.
pub fn rv_canvas_height(canvas: Canvas<'_, '_>) -> i64 {
    canvas.0.borrow().frame.logical_extent().1 as i64
}

// Fill the entire frame with an opaque color.
pub fn rv_clear(canvas: Canvas<'_, '_>, color: Color) {
    canvas.0.borrow_mut().frame.clear(color);
}

// Reset the whole frame to transparent, including areas outside the current clip.
pub fn rv_clear_transparent(canvas: Canvas<'_, '_>) {
    canvas.0.borrow_mut().frame.clear_transparent();
}

// Leave space for the sums, differences and doubled errors in the engine's
// signed 32-bit rasterizer. Reject invalid commands instead of wrapping them
// back onto the screen.
fn coords<const N: usize>(input: [i64; N]) -> Option<[i32; N]> {
    const LIMIT: u64 = (i32::MAX / 8) as u64;
    input
        .iter()
        .all(|n| n.unsigned_abs() <= LIMIT)
        .then(|| input.map(|n| n as i32))
}

// Restrict subsequent drawing to the intersection of a rectangle and the current clip.
pub fn rv_push_clip(canvas: Canvas<'_, '_>, x: i64, y: i64, width: i64, height: i64) {
    let mut state = canvas.0.borrow_mut();
    // An invalid clipping request still pairs with the matching pop.
    let [x, y, w, h] = coords([x, y, width, height]).unwrap_or([0; 4]);
    let previous = state.frame.push_clip_rect(x, y, w, h);
    state.clips.push(previous);
}

// Restore the clipping region saved by the last RustV push.
pub fn rv_pop_clip(canvas: Canvas<'_, '_>) -> bool {
    let mut state = canvas.0.borrow_mut();
    let Some(previous) = state.clips.pop() else {
        return false;
    };
    state.frame.restore_clip(previous);
    true
}

// Paint one logical pixel with an opaque color.
pub fn rv_set(canvas: Canvas<'_, '_>, x: i64, y: i64, color: Color) {
    if let Some([x, y]) = coords([x, y]) {
        canvas.0.borrow_mut().frame.set(x, y, color);
    }
}

// Blend a color over one logical pixel.
pub fn rv_blend(canvas: Canvas<'_, '_>, x: i64, y: i64, color: Color, alpha: u64) {
    if let Some([x, y]) = coords([x, y]) {
        canvas
            .0
            .borrow_mut()
            .frame
            .blend(x, y, color, alpha.min(255) as u8);
    }
}

// Fill a rectangle at a signed top-left position.
pub fn rv_rect(canvas: Canvas<'_, '_>, x: i64, y: i64, width: i64, height: i64, color: Color) {
    if let Some([x, y, w, h]) = coords([x, y, width, height]) {
        canvas.0.borrow_mut().frame.rect(x, y, w, h, color);
    }
}

// Trace the edges of a rectangle while keeping its interior visible.
pub fn rv_rect_outline(
    canvas: Canvas<'_, '_>,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    color: Color,
) {
    if let Some([x, y, w, h]) = coords([x, y, width, height]) {
        canvas.0.borrow_mut().frame.rect_outline(x, y, w, h, color);
    }
}

// Fill a rectangle with a vertical transition between two colors.
pub fn rv_vertical_gradient(
    canvas: Canvas<'_, '_>,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    top: Color,
    bottom: Color,
) {
    if let Some([x, y, w, h]) = coords([x, y, width, height]) {
        canvas
            .0
            .borrow_mut()
            .frame
            .vertical_gradient_rect(x, y, w, h, top, bottom);
    }
}

// Draw a solid panel with rounded corners.
pub fn rv_rounded_rect(
    canvas: Canvas<'_, '_>,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    radius: i64,
    color: Color,
) {
    if let Some([x, y, w, h, r]) = coords([x, y, width, height, radius]) {
        canvas
            .0
            .borrow_mut()
            .frame
            .rounded_rect(x, y, w, h, r, color);
    }
}

// Composite a rounded panel over the existing frame.
#[allow(clippy::too_many_arguments)]
pub fn rv_blend_rounded_rect(
    canvas: Canvas<'_, '_>,
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    radius: i64,
    color: Color,
    alpha: u64,
) {
    if let Some([x, y, w, h, r]) = coords([x, y, width, height, radius]) {
        let ink = FrameBlend::new(color, alpha.min(255) as u8);
        canvas
            .0
            .borrow_mut()
            .frame
            .blend_rounded_rect(x, y, w, h, r, ink);
    }
}

// Draw a thin line between two signed coordinate pairs.
pub fn rv_line(canvas: Canvas<'_, '_>, x0: i64, y0: i64, x1: i64, y1: i64, color: Color) {
    if let Some([a, b, c, d]) = coords([x0, y0, x1, y1]) {
        canvas.0.borrow_mut().frame.line(a, b, c, d, color);
    }
}

// Draw a line with an explicit floating-point stroke width.
pub fn rv_line_thick(
    canvas: Canvas<'_, '_>,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    thickness: f32,
    color: Color,
) {
    if let Some([a, b, c, d]) = coords([x0, y0, x1, y1]) {
        canvas
            .0
            .borrow_mut()
            .frame
            .line_thick(a, b, c, d, thickness, color);
    }
}

// Paint a filled disk at the specified center.
pub fn rv_circle(canvas: Canvas<'_, '_>, x: i64, y: i64, radius: f32, color: Color) {
    if let Some([x, y]) = coords([x, y]) {
        canvas
            .0
            .borrow_mut()
            .frame
            .filled_circle(x, y, radius, color);
    }
}

// Draw a ring around a center without filling the middle.
pub fn rv_circle_outline(
    canvas: Canvas<'_, '_>,
    x: i64,
    y: i64,
    radius: f32,
    thickness: f32,
    color: Color,
) {
    if let Some([x, y]) = coords([x, y]) {
        canvas
            .0
            .borrow_mut()
            .frame
            .circle_outline(x, y, radius, thickness, color);
    }
}

// Fill the area enclosed by three coordinate pairs.
#[allow(clippy::too_many_arguments)]
pub fn rv_triangle(
    canvas: Canvas<'_, '_>,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    x2: i64,
    y2: i64,
    color: Color,
) {
    if let Some([a, b, c, d, e, f]) = coords([x0, y0, x1, y1, x2, y2]) {
        canvas
            .0
            .borrow_mut()
            .frame
            .filled_triangle((a, b), (c, d), (e, f), color);
    }
}

// Draw text at a logical top-left position with the engine’s scaled font.
pub fn rv_label(canvas: Canvas<'_, '_>, x: i64, y: i64, scale: i64, text: String, color: Color) {
    if let Some([x, y, s]) = coords([x, y, scale]) {
        lantern_engine::draw_text_scaled(canvas.0.borrow_mut().frame, x, y, s, &text, color);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextSize {
    pub p_width: i64,
    pub p_height: i64,
}

// Compute the logical `width` and `height` of scaled engine text.
pub fn rv_measure(text: String, scale: i64) -> TextSize {
    let [s] = coords([scale]).unwrap_or([1]);
    let (w, h) = lantern_engine::measure_text(&text, s);
    TextSize {
        p_width: w.into(),
        p_height: h.into(),
    }
}
