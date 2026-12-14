// SPDX-License-Identifier: GPL-3.0-only
//! Private SDK binding to the owner's LanternEngine. Portable Lantern records
//! and asset functions keep the same types in both SDK configurations.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types, clippy::too_many_arguments)]

use lantern_engine::{text, Audio, Color, Frame, FrameBlend, FrameCapture, Key};
#[cfg(not(target_arch = "wasm32"))]
use lantern_engine::{Engine, EngineConfig, EngineControl, Game, GraphicsBackendKind, Input, MouseButton};
#[cfg(not(target_arch = "wasm32"))]
pub use rustv_lantern::*;
#[cfg(target_arch = "wasm32")]
pub use crate::portable::*;
use rustv_std::{Image, RvList};
use std::{
    future::Future,
    sync::{Arc, Mutex, MutexGuard},
};

mod clips;
mod effects;
mod gamepad;
mod light_pass;
mod lighting;
mod polygons;
mod replay;
mod replay_format;
mod sprites;
mod typeface;
mod widgets;
#[cfg(target_arch = "wasm32")]
#[path = "../web/game.rs"]
pub mod web;
#[cfg(target_arch = "wasm32")]
pub use web::rv_run;
pub use effects::*;
pub use gamepad::*;
pub use lighting::*;
pub use sprites::*;
pub use typeface::*;
pub use widgets::*;

// The same first-party RustV modules are loaded by the browser interpreter.
// Their imports resolve to the engine and to this SDK's matched standard API.
#[allow(non_snake_case, unused_parens, unused_braces, unused_imports)]
mod helpers {
    use super as lantern;
    use rustv_std::prelude::*;
    #[cfg(target_arch = "wasm32")]
    use crate as rustv_modules;
    include!("../build/lantern_api.rs");
}
pub use helpers::*;

const EDGE: u64 = 8192;
const PIXELS: u64 = 16 * 1024 * 1024;

fn dimensions(width: u64, height: u64) -> Result<(usize, usize), String> {
    if !(1..=EDGE).contains(&width) || !(1..=EDGE).contains(&height) || width * height > PIXELS {
        return Err(format!(
            "Lantern requires sides of 1..={EDGE} and at most {PIXELS} pixels"
        ));
    }
    Ok((width as usize, height as usize))
}

fn coordinate(value: f32) -> Result<i32, String> {
    if !(-16384.0..=16384.0).contains(&value) {
        return Err("Lantern coordinates must be finite and within ±16384 pixels".into());
    }
    Ok(value.round() as i32)
}

fn color(rgb: u64) -> Color {
    Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub async fn rv_rgb(red: u64, green: u64, blue: u64) -> u64 {
    (red.min(255) << 16) | (green.min(255) << 8) | blue.min(255)
}

#[derive(Clone)]
pub struct rv_Frame(Arc<Mutex<Frame>>);

impl rv_Frame {
    // Only a successful drawing operation changes the selected canvas.
    // Remember the first empty frame as a fallback for a blank picture.
    fn select(&self, drawn: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        still::remember(self, drawn);
        #[cfg(target_arch = "wasm32")]
        web::remember(self, drawn);
    }

    fn lock(&self) -> MutexGuard<'_, Frame> {
        self.0.lock().unwrap_or_else(|err| err.into_inner())
    }
}

pub async fn rv_frame(width: u64, height: u64) -> Result<rv_Frame, String> {
    let (w, h) = dimensions(width, height)?;
    let frame = rv_Frame(Arc::new(Mutex::new(Frame::new(w, h))));
    frame.select(false);
    Ok(frame)
}

pub async fn rv_width(frame: rv_Frame) -> u64 {
    frame.lock().logical_extent().0 as u64
}

pub async fn rv_height(frame: rv_Frame) -> u64 {
    frame.lock().logical_extent().1 as u64
}

pub async fn rv_clear(frame: rv_Frame, rgb: u64) {
    frame.lock().clear(color(rgb));
    frame.select(true);
}

pub async fn rv_fade(frame: rv_Frame, rgb: u64, amount: f32) -> Result<(), String> {
    if !(0.0..=1.0).contains(&amount) {
        return Err("Lantern fade amount must be within 0..=1".into());
    }
    frame.lock().fade(color(rgb), amount);
    frame.select(true);
    Ok(())
}

pub async fn rv_transparent(frame: rv_Frame) {
    frame.lock().clear_transparent();
    frame.select(true);
}

pub async fn rv_pixel(frame: rv_Frame, x: u64, y: u64) -> Option<u64> {
    let frame = frame.lock();
    let (width, height) = frame.logical_extent();
    if x >= width as u64 || y >= height as u64 {
        return None;
    }
    let (x, y) = frame.logical_to_physical(x as i32, y as i32);
    let argb = frame.pixels()[y as usize * frame.width() + x as usize];
    Some(u64::from(argb.rotate_left(8)))
}

pub async fn rv_set(frame: rv_Frame, x: f32, y: f32, rgb: u64) -> Result<(), String> {
    frame.lock().set(coordinate(x)?, coordinate(y)?, color(rgb));
    frame.select(true);
    Ok(())
}

pub async fn rv_rect(
    frame: rv_Frame,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    rgb: u64,
) -> Result<(), String> {
    let (w, h) = dimensions(width, height)?;
    frame.lock().rect(
        coordinate(x)?,
        coordinate(y)?,
        w as i32,
        h as i32,
        color(rgb),
    );
    frame.select(true);
    Ok(())
}

pub async fn rv_outline(
    frame: rv_Frame,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    rgb: u64,
) -> Result<(), String> {
    let (w, h) = dimensions(width, height)?;
    frame.lock().rect_outline(
        coordinate(x)?,
        coordinate(y)?,
        w as i32,
        h as i32,
        color(rgb),
    );
    frame.select(true);
    Ok(())
}

pub async fn rv_blend_rect(
    frame: rv_Frame,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    rgb: u64,
    alpha: u64,
) -> Result<(), String> {
    let (w, h) = dimensions(width, height)?;
    let alpha = u8::try_from(alpha).map_err(|_| "Lantern alpha exceeds 255")?;
    frame.lock().blend_rect(
        coordinate(x)?,
        coordinate(y)?,
        w as i32,
        h as i32,
        FrameBlend::new(color(rgb), alpha),
    );
    frame.select(true);
    Ok(())
}

pub async fn rv_rounded_rect(
    frame: rv_Frame,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    radius: u64,
    rgb: u64,
) -> Result<(), String> {
    let (w, h) = dimensions(width, height)?;
    let radius = radius.min(width.min(height) / 2) as i32;
    frame.lock().rounded_rect(
        coordinate(x)?,
        coordinate(y)?,
        w as i32,
        h as i32,
        radius,
        color(rgb),
    );
    frame.select(true);
    Ok(())
}

pub async fn rv_gradient(
    frame: rv_Frame,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    top: u64,
    bottom: u64,
) -> Result<(), String> {
    let (w, h) = dimensions(width, height)?;
    frame.lock().vertical_gradient_rect(
        coordinate(x)?,
        coordinate(y)?,
        w as i32,
        h as i32,
        color(top),
        color(bottom),
    );
    frame.select(true);
    Ok(())
}

pub async fn rv_line(
    frame: rv_Frame,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    rgb: u64,
) -> Result<(), String> {
    frame.lock().line(
        coordinate(x0)?,
        coordinate(y0)?,
        coordinate(x1)?,
        coordinate(y1)?,
        color(rgb),
    );
    frame.select(true);
    Ok(())
}

pub async fn rv_line_thick(
    frame: rv_Frame,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    thickness: f32,
    rgb: u64,
) -> Result<(), String> {
    if !(0.0..=4096.0).contains(&thickness) {
        return Err("Lantern line thickness must be within 0..=4096 pixels".into());
    }
    let start = (coordinate(x0)?, coordinate(y0)?);
    let end = (coordinate(x1)?, coordinate(y1)?);
    frame.lock().line_thick(start.0, start.1, end.0, end.1, thickness, color(rgb));
    frame.select(true);
    Ok(())
}

pub async fn rv_circle(
    frame: rv_Frame,
    x: f32,
    y: f32,
    radius: f32,
    rgb: u64,
) -> Result<(), String> {
    if !(0.0..=4096.0).contains(&radius) {
        return Err("Lantern circle radius must be within 0..=4096 pixels".into());
    }
    frame
        .lock()
        .filled_circle(coordinate(x)?, coordinate(y)?, radius, color(rgb));
    frame.select(true);
    Ok(())
}

pub async fn rv_triangle(
    frame: rv_Frame,
    a: rv_Vec2,
    b: rv_Vec2,
    c: rv_Vec2,
    rgb: u64,
) -> Result<(), String> {
    let positions = [a, b, c].map(|p| Ok::<_, String>((coordinate(p.p_x)?, coordinate(p.p_y)?)));
    let [a, b, c] = positions;
    let (a, b, c) = (a?, b?, c?);
    let area = (a.0.max(b.0).max(c.0) - a.0.min(b.0).min(c.0)) as u64
        * (a.1.max(b.1).max(c.1) - a.1.min(b.1).min(c.1)) as u64;
    if area > PIXELS {
        return Err("Lantern triangle bounds exceed 16 megapixels".into());
    }
    frame.lock().filled_triangle(a, b, c, color(rgb));
    frame.select(true);
    Ok(())
}

fn fill_shape(frame: rv_Frame, vertices: &[polygons::Point], rgb: u64) -> Result<(), String> {
    let mut surface = frame.lock();
    let ink = color(rgb);
    polygons::fill(
        vertices,
        surface.width() as i32,
        surface.height() as i32,
        |x, y, width| surface.rect(x, y, width, 1, ink),
    )?;
    frame.select(true);
    Ok(())
}

pub async fn rv_fill_polygon(
    frame: rv_Frame,
    points: RvList<rv_Vec2>,
    rgb: u64,
) -> Result<(), String> {
    if points.len() > 128 {
        return Err("a filled outline needs 3 to 128 vertices".into());
    }
    let points: Vec<_> = points.elements().map(|p| [p.p_x, p.p_y]).collect();
    fill_shape(frame, &points, rgb)
}

pub async fn rv_polygon(
    frame: rv_Frame,
    center: rv_Vec2,
    sides: u64,
    radius: f32,
    angle: f32,
    rgb: u64,
) -> Result<(), String> {
    let shape = polygons::radial([center.p_x, center.p_y], sides, radius, angle, false)?;
    fill_shape(frame, &shape, rgb)
}

pub async fn rv_star(
    frame: rv_Frame,
    center: rv_Vec2,
    tips: u64,
    radius: f32,
    angle: f32,
    rgb: u64,
) -> Result<(), String> {
    let shape = polygons::radial([center.p_x, center.p_y], tips, radius, angle, true)?;
    fill_shape(frame, &shape, rgb)
}

fn label(value: &str, scale: u64) -> Result<i32, String> {
    if !(1..=32).contains(&scale) || value.len() > 65536 {
        return Err("Lantern text requires scale 1..=32 and at most 65536 bytes".into());
    }
    Ok(scale as i32)
}

pub async fn rv_text(
    frame: rv_Frame,
    x: f32,
    y: f32,
    scale: u64,
    value: String,
    rgb: u64,
) -> Result<(), String> {
    let scale = label(&value, scale)?;
    text::draw_text_scaled(
        &mut frame.lock(),
        coordinate(x)?,
        coordinate(y)?,
        scale,
        &value,
        color(rgb),
    );
    frame.select(true);
    Ok(())
}

pub async fn rv_measure(value: String, scale: u64) -> Result<rv_Vec2, String> {
    let (width, height) = text::measure_text(&value, label(&value, scale)?);
    Ok(rv_Vec2 {
        p_x: width as f32,
        p_y: height as f32,
    })
}

#[derive(Clone)]
pub struct rv_TextStyle {
    pub p_font: String,
    pub p_scale: u64,
    pub p_letter_spacing: u64,
    pub p_line_spacing: u64,
    pub p_align: String,
    pub p_shadow: Option<u64>,
    pub p_width: u64,
}

pub async fn rv_typeface(font: String, scale: u64) -> rv_TextStyle {
    rv_TextStyle {
        p_letter_spacing: u64::from(font == "pixel"),
        p_font: font,
        p_scale: scale,
        p_line_spacing: 1,
        p_align: "left".into(),
        p_shadow: None,
        p_width: 0,
    }
}

impl rv_TextStyle {
    fn settings(&self, value: &str) -> Result<text::TextStyle, String> {
        let scale = label(value, self.p_scale)?;
        if self.p_width > EDGE || self.p_letter_spacing > 64 || self.p_line_spacing > 64 {
            return Err(
                "Lantern text requires a width of at most 8192 and spacing of at most 64".into(),
            );
        }
        let mut style = match self.p_font.as_str() {
            "pixel" => text::TextStyle::with_scale(scale),
            "ui" => text::TextStyle::ui(scale),
            "readable" => text::TextStyle::ui_readable(scale),
            "comfortable" => text::TextStyle::ui_comfortable(scale),
            name => return Err(format!("unknown Lantern font '{name}'")),
        };
        style.align = match self.p_align.as_str() {
            "left" => text::TextAlign::Left,
            "center" => text::TextAlign::Center,
            "right" => text::TextAlign::Right,
            name => return Err(format!("unknown Lantern text alignment '{name}'")),
        };
        style.shadow = self.p_shadow.map(color);
        style.char_spacing = self.p_letter_spacing as i32;
        style.line_spacing = self.p_line_spacing as i32;
        Ok(style)
    }
}

pub async fn rv_measure_label(value: String, style: rv_TextStyle) -> Result<rv_Vec2, String> {
    let metrics = text::measure_text_wrapped(&value, style.p_width as i32, style.settings(&value)?);
    Ok(rv_Vec2 {
        p_x: metrics.width as f32,
        p_y: metrics.height as f32,
    })
}

pub async fn rv_label(
    frame: rv_Frame,
    x: f32,
    y: f32,
    value: String,
    rgb: u64,
    style: rv_TextStyle,
) -> Result<(), String> {
    let settings = style.settings(&value)?;
    text::draw_text_wrapped(
        &mut frame.lock(),
        coordinate(x)?,
        coordinate(y)?,
        &value,
        style.p_width as i32,
        color(rgb),
        settings,
    );
    frame.select(true);
    Ok(())
}

pub async fn rv_snapshot(frame: rv_Frame) -> Result<Image, String> {
    rustv_std::worker(move || {
        let capture = FrameCapture::from_frame(&frame.lock());
        Image::from_rgba(
            capture.width() as u64,
            capture.height() as u64,
            capture.rgba(),
        )
    })
    .await
}

#[derive(Clone)]
pub struct rv_Sprite(usize, usize, Arc<[u32]>);

// Inherent methods take precedence on newer engines. Earlier versions
// provide the same blending primitives at the individual pixel level.
#[allow(dead_code)]
trait FrameCompatibility {
    fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, blend: FrameBlend);
    fn blit_argb_alpha_scaled(
        &mut self,
        x: i32,
        y: i32,
        target: (usize, usize),
        source: (usize, usize),
        pixels: &[u32],
    );
}

impl FrameCompatibility for Frame {
    fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, blend: FrameBlend) {
        self.blend_rounded_rect(x, y, w, h, 0, blend);
    }

    fn blit_argb_alpha_scaled(
        &mut self,
        x: i32,
        y: i32,
        (w, h): (usize, usize),
        (sw, sh): (usize, usize),
        pixels: &[u32],
    ) {
        if sw == 0 || sh == 0 || sw.saturating_mul(sh) > pixels.len() {
            return;
        }
        // RustV surfaces always use their native logical extent. Keep
        // the source origin fixed when clipping a negative destination.
        let right = self.width() as i32;
        let bottom = self.height() as i32;
        for dy in y.max(0)..(y + h as i32).min(bottom) {
            let row = (dy - y) as usize * sh / h * sw;
            for dx in x.max(0)..(x + w as i32).min(right) {
                let argb = pixels[row + (dx - x) as usize * sw / w];
                self.blend_pixel(dx, dy, color(u64::from(argb)), (argb >> 24) as u8);
            }
        }
    }
}

pub async fn rv_sprite(image: Image) -> rv_Sprite {
    rustv_std::worker(move || {
        let (w, h, pixels) = image.argb_pixels();
        rv_Sprite(w, h, pixels.into())
    })
    .await
}

/// Frames and sprites both store ARGB pixels. Copy once while the source
/// is locked, without converting to an RGBA image and back.
pub async fn rv_freeze(page: rv_Frame) -> Result<rv_Sprite, String> {
    rustv_std::worker(move || {
        let frame = page.lock();
        Ok(rv_Sprite(frame.width(), frame.height(), frame.pixels().into()))
    })
    .await
}

pub async fn rv_blit(
    frame: rv_Frame,
    sprite: rv_Sprite,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
) -> Result<(), String> {
    let target = dimensions(width, height)?;
    frame.lock().blit_argb_alpha_scaled(
        coordinate(x)?,
        coordinate(y)?,
        target,
        (sprite.0, sprite.1),
        &sprite.2,
    );
    frame.select(true);
    Ok(())
}

#[derive(Clone)]
pub struct rv_Window {
    pub p_title: String,
    pub p_width: u64,
    pub p_height: u64,
    pub p_scale: u64,
    pub p_fps: u64,
    pub p_fullscreen: bool,
    pub p_text_input: bool,
    pub p_capture_mouse: bool,
    pub p_audio: bool,
    pub p_volume: f32,
    pub p_adaptive: bool,
    pub p_borderless: bool,
    pub p_min_width: u64,
    pub p_min_height: u64,
    pub p_drag_width: u64,
    pub p_drag_height: u64,
    pub p_resize_border: u64,
    icon: Option<(u32, u32, Arc<[u8]>)>,
}

pub async fn rv_window(title: String, width: u64, height: u64) -> rv_Window {
    rv_Window {
        p_title: title,
        p_width: width,
        p_height: height,
        p_scale: 1,
        p_fps: 60,
        p_fullscreen: false,
        p_text_input: false,
        p_capture_mouse: false,
        p_audio: false,
        p_volume: 0.7,
        p_adaptive: false,
        p_borderless: false,
        p_min_width: 0,
        p_min_height: 0,
        p_drag_width: 0,
        p_drag_height: 0,
        p_resize_border: 0,
        icon: None,
    }
}

#[derive(Clone)]
pub struct rv_Input {
    pub p_frame: u64,
    pub p_dt: f32,
    pub p_elapsed: f32,
    pub p_mouse_x: f32,
    pub p_mouse_y: f32,
    pub p_mouse_dx: f32,
    pub p_mouse_dy: f32,
    pub p_wheel: f32,
    pub p_left: bool,
    pub p_right: bool,
    pub p_clicked: bool,
    pub p_click_x: f32,
    pub p_click_y: f32,
    pub p_left_pressed: bool,
    pub p_left_released: bool,
    pub p_right_pressed: bool,
    pub p_right_released: bool,
    pub p_gamepad: bool,
    pub p_focused: bool,
    pub p_focus_lost: bool,
    pub p_focus_gained: bool,
    pub p_audio: bool,
    pub p_fullscreen: bool,
    pub p_captured: bool,
    pub p_maximized: bool,
    pub p_minimized: bool,
    pub p_resized: bool,
    pub p_text: String,
    down: u128,
    pressed: u128,
    repeated: u128,
    released: u128,
    contacts: Arc<[replay_format::Contact]>,
    pad: gamepad::Gamepad,
    commands: effects::Commands,
}

#[derive(Clone, Debug, PartialEq)]
pub struct rv_Contact {
    pub p_id: u64,
    pub p_kind: String,
    pub p_x: f32,
    pub p_y: f32,
    pub p_dx: f32,
    pub p_dy: f32,
    pub p_pressure: f32,
    pub p_tilt_x: f32,
    pub p_tilt_y: f32,
    pub p_eraser: bool,
    pub p_barrel: bool,
    pub p_down: bool,
    pub p_pressed: bool,
    pub p_released: bool,
    pub p_canceled: bool,
}

#[cfg(not(target_arch = "wasm32"))]
fn contact_snapshot(input: &Input) -> Arc<[replay_format::Contact]> {
    use replay_format::{Contact, Source};
    #[cfg(lantern_native_contacts)]
    let samples = input.contacts();
    #[cfg(not(lantern_native_contacts))]
    let samples = {
        let _ = input;
        lantern_engine::rustv_contacts::read().into_iter()
    };
    if samples.len() == 0 {
        return Arc::default();
    }
    samples
        .map(|s| Contact {
            id: s.id,
            kind: if s.pen { Source::Pen } else { Source::Touch },
            x: s.x,
            y: s.y,
            dx: s.dx,
            dy: s.dy,
            pressure: s.pressure,
            tilt_x: s.tilt_x,
            tilt_y: s.tilt_y,
            eraser: s.eraser,
            barrel: s.barrel,
            pressed: s.pressed,
            released: s.released,
            canceled: s.canceled,
        })
        .collect()
}

/// Use the primary button as a single contact only in the absence of real
/// contacts. SDL's synthetic click stream must never double a stroke.
pub async fn rv_contacts(input: rv_Input) -> RvList<rv_Contact> {
    if input.contacts.is_empty() && (input.p_left || input.p_left_pressed || input.p_left_released)
    {
        return RvList::from_vec(vec![rv_Contact {
            p_id: 0,
            p_kind: "mouse".into(),
            p_x: input.p_mouse_x,
            p_y: input.p_mouse_y,
            p_dx: input.p_mouse_dx,
            p_dy: input.p_mouse_dy,
            p_pressure: if input.p_left { 0.5 } else { 0.0 },
            p_tilt_x: 0.0,
            p_tilt_y: 0.0,
            p_eraser: false,
            p_barrel: false,
            p_down: input.p_left,
            p_pressed: input.p_left_pressed,
            p_released: input.p_left_released,
            p_canceled: false,
        }]);
    }
    RvList::from_vec(
        input
            .contacts
            .iter()
            .map(|s| rv_Contact {
                p_id: s.id.into(),
                p_kind: match s.kind {
                    replay_format::Source::Touch => "touch",
                    replay_format::Source::Pen => "pen",
                }
                .into(),
                p_x: s.x,
                p_y: s.y,
                p_dx: s.dx,
                p_dy: s.dy,
                p_pressure: s.pressure,
                p_tilt_x: s.tilt_x,
                p_tilt_y: s.tilt_y,
                p_eraser: s.eraser,
                p_barrel: s.barrel,
                p_down: !s.released,
                p_pressed: s.pressed,
                p_released: s.released,
                p_canceled: s.canceled,
            })
            .collect(),
    )
}

// Keep only the keys the async callback can observe. A borrowed input
// cannot outlive this tick and earlier engines do not clone input devices.
macro_rules! keyboard {
    ($($key:ident),+) => {
        const KEYS: &[(&str, Key)] = &[
            $((stringify!($key), Key::$key),)+
            #[cfg(lantern_key_f6)]
            ("F6", Key::F6),
        ];
    };
}

keyboard!(
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Left,
    Right,
    Up,
    Down,
    Escape,
    Space,
    Return,
    Backspace,
    Tab,
    LeftCtrl,
    LeftShift,
    LeftAlt,
    LeftGui,
    RightCtrl,
    RightShift,
    RightAlt,
    RightGui,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    Minus,
    Equals,
    Period,
    Slash,
    LeftBracket,
    RightBracket,
    Backslash,
    Semicolon,
    Apostrophe,
    Comma,
    F11,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9
);
const _: () = assert!(KEYS.len() <= u128::BITS as usize);

#[cfg(not(target_arch = "wasm32"))]
fn keyboard_state(input: &Input) -> (u128, u128, u128) {
    let mut down = 0;
    let mut pressed = 0;
    let mut repeated = 0;
    for (bit, &(_, key)) in KEYS.iter().enumerate() {
        down |= u128::from(input.down(key)) << bit;
        pressed |= u128::from(input.pressed(key)) << bit;
        repeated |= u128::from(input.repeated(key)) << bit;
    }
    (down, pressed, repeated)
}

fn key_is_set(bits: u128, name: &str) -> bool {
    KEYS.iter()
        .position(|&(key, _)| key == name)
        .is_some_and(|bit| bits & (1 << bit) != 0)
}

pub async fn rv_down(input: rv_Input, name: String) -> bool {
    key_is_set(input.down, &name)
}

pub async fn rv_pressed(input: rv_Input, name: String) -> bool {
    key_is_set(input.pressed, &name)
}

pub async fn rv_repeated(input: rv_Input, name: String) -> bool {
    key_is_set(input.repeated, &name)
}

pub async fn rv_released(input: rv_Input, name: String) -> bool {
    key_is_set(input.released, &name)
}

pub async fn rv_control_kind(name: String) -> Result<String, String> {
    if replay_format::KEY_NAMES.contains(&name.as_str()) {
        Ok("key".into())
    } else if replay_format::BUTTONS.contains(&name.as_str()) {
        Ok("pad".into())
    } else if matches!(name.as_str(), "Tap" | "MouseRight") {
        Ok("pointer".into())
    } else {
        Err(format!("unknown Lantern control '{name}'"))
    }
}

/// In a rebind screen use a stable order if several devices trigger together.
pub async fn rv_first_pressed(input: rv_Input) -> Option<String> {
    if let Some(&key) = replay_format::KEY_NAMES.get(input.pressed.trailing_zeros() as usize) {
        return Some(key.into());
    }
    if let Some(&button) = replay_format::BUTTONS.get(input.pad.pressed.trailing_zeros() as usize) {
        return Some(button.into());
    }
    if input.p_left_pressed {
        Some("Tap".into())
    } else if input.p_right_pressed {
        Some("MouseRight".into())
    } else {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct App<S, F> {
    state: Option<S>,
    callback: F,
    frame: rv_Frame,
    number: u64,
    elapsed: f64,
    text_input: bool,
    audio: bool,
    adaptive: bool,
    keys: u128,
    buttons: u32,
    input: replay::Stream,
    voices: Vec<effects::Playback>,
    failure: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
impl<S, F> Game for App<S, F>
where
    F: AsyncFnMut(rv_Frame, rv_Input, S) -> Result<Option<S>, String>,
{
    fn update(&mut self, input: &Input, audio: &mut Audio, control: &mut EngineControl, dt: f32) {
        let Some(state) = self.state.take() else {
            control.quit();
            return;
        };
        if self.number == 0 && self.text_input {
            control.set_text_input(true);
        }
        let mut resized = self.number == 0;
        if self.adaptive {
            let logical = control.window_extent();
            let pixels = control.diagnostics().drawable_extent;
            match widgets::resize(&self.frame, (logical.width, logical.height), (pixels.width, pixels.height)) {
                Ok(changed) => resized |= changed,
                Err(error) => {
                    self.failure = Some(error);
                    control.quit();
                    return;
                }
            }
        }
        let (down, pressed, repeated) = keyboard_state(input);
        // Other motion events can follow the release before the next update.
        let (click_x, click_y) = input
            .mouse_click_position(MouseButton::Left)
            .unwrap_or((input.mouse_x, input.mouse_y));
        #[cfg(lantern_native_contacts)]
        let (focused, lost, gained) = (input.window_focused(), input.focus_lost(), input.focus_gained());
        #[cfg(not(lantern_native_contacts))]
        let (focused, lost, gained) = lantern_engine::rustv_contacts::read_focus();
        let pad = gamepad::Gamepad::snapshot(input, self.buttons);
        let commands = effects::Commands::new(self.audio, &self.voices);
        let mut event = rv_Input {
            p_frame: self.number,
            p_dt: dt,
            p_elapsed: self.elapsed as f32,
            p_mouse_x: input.mouse_x as f32,
            p_mouse_y: input.mouse_y as f32,
            p_mouse_dx: input.mouse_dx,
            p_mouse_dy: input.mouse_dy,
            p_wheel: input.mouse_wheel_precise_y,
            p_left: input.mouse_down(MouseButton::Left),
            p_right: input.mouse_down(MouseButton::Right),
            p_clicked: input.mouse_clicked(MouseButton::Left),
            p_click_x: click_x as f32,
            p_click_y: click_y as f32,
            p_left_pressed: input.mouse_pressed(MouseButton::Left),
            p_left_released: input.mouse_released(MouseButton::Left),
            p_right_pressed: input.mouse_pressed(MouseButton::Right),
            p_right_released: input.mouse_released(MouseButton::Right),
            p_gamepad: input.gamepad_connected(),
            p_focused: focused,
            // SDL can cycle focus while configuring the window, before any
            // game state is visible. Compare the initial state to focused.
            p_focus_lost: if self.number == 0 { !focused } else { lost },
            p_focus_gained: self.number != 0 && gained,
            p_fullscreen: control.fullscreen(),
            p_captured: control.mouse_captured(),
            p_maximized: control.window_state().maximized,
            p_minimized: control.window_state().minimized,
            p_resized: resized,
            p_audio: self.audio,
            p_text: input.text_input().to_owned(),
            down,
            pressed,
            repeated,
            released: (self.keys | pressed) & !down,
            contacts: contact_snapshot(input),
            pad,
            commands: commands.clone(),
        };
        if let Err(error) = self.input.tick(&mut event, self.keys, self.buttons) {
            self.failure = Some(error);
            control.quit();
            return;
        }
        self.keys = event.down;
        self.buttons = event.pad.down;
        let dt = event.p_dt;
        // Accumulate the final interval after playback has supplied its dt.
        self.elapsed += f64::from(dt);
        self.number = self.number.saturating_add(1);
        let result = rustv_std::block_on((self.callback)(self.frame.clone(), event, state));
        commands.finish(result.is_ok(), audio, control, &mut self.voices, dt);
        match result {
            Ok(next) => self.state = next,
            Err(error) => self.failure = Some(error),
        }
        if self.state.is_none() || self.input.length() == Some(self.number) {
            control.quit();
        }
    }

    fn render(&mut self, target: &mut Frame) {
        if !target.copy_pixels_from(&self.frame.lock()) {
            self.failure = Some("Lantern render target changed dimensions".into());
            self.state = None;
        }
    }
}

// The entry future stays on the caller's thread. A worker making a
// temporary texture must not replace the drawing selected by main.
#[cfg(not(target_arch = "wasm32"))]
mod still {
    use super::*;
    use std::{cell::RefCell, process::ExitCode};

    enum Capture {
        Off,
        Waiting,
        Drawn(rv_Frame),
    }

    thread_local! {
        static CAPTURE: RefCell<Capture> = const { RefCell::new(Capture::Off) };
    }

    pub(super) fn remember(frame: &rv_Frame, drawn: bool) {
        CAPTURE.with_borrow_mut(|slot| {
            match slot {
                Capture::Off => return,
                Capture::Drawn(old) if !drawn || Arc::ptr_eq(&old.0, &frame.0) => return,
                _ => *slot = Capture::Drawn(frame.clone()),
            }
        });
    }

    // A real game owns preview selection once its event loop starts.
    // This also releases any canvas used while preparing game assets.
    pub(super) fn game_started() {
        CAPTURE.set(Capture::Off);
    }

    #[doc(hidden)]
    pub async fn run_lantern_main<T: rustv_std::RvExitStatus>(main: impl Future<Output = T>) -> ExitCode {
        use rustv_std::RvExitStatus;
        let Some(path) = std::env::var_os("RUSTV_LANTERN_PREVIEW_FILE") else {
            return main.await.exit_status();
        };
        CAPTURE.set(Capture::Waiting);
        let status = main.await.exit_status();
        let capture = CAPTURE.replace(Capture::Off);
        if status != ExitCode::SUCCESS || matches!(capture, Capture::Off) {
            return status;
        }
        let result = match capture {
            Capture::Drawn(_) if std::env::var_os("RUSTV_LANTERN_REPLAY").is_some() => {
                Err("a still drawing has no input to replay".into())
            }
            Capture::Drawn(frame) => match preview_index(0) {
                Ok(0) => save_preview(frame, path).await,
                Ok(n) => Err(format!("a still drawing has only frame 0, requested frame {n}")),
                Err(error) => Err(error),
            },
            _ => Err("no frame was drawn. Create a canvas with lantern.frame or start a game".into()),
        };
        result.exit_status()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use still::run_lantern_main;

#[cfg(not(target_arch = "wasm32"))]
fn preview_index(default: u64) -> Result<u64, String> {
    match std::env::var("RUSTV_LANTERN_PREVIEW_FRAME") {
        Ok(value) => value.parse().map_err(|_| "preview needs a non-negative frame number".into()),
        Err(_) => Ok(default),
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn save_preview(frame: rv_Frame, path: std::ffi::OsString) -> Result<(), String> {
    use std::io::Write;
    let image = rv_snapshot(frame).await?;
    let png = rv_texture_encode_png(image).await;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(&png))
        .map_err(|e| format!("cannot save Lantern preview: {e}"))
}

// Render the same callback without opening a window or an audio device.
// A fixed interval makes it possible to compare frames across compiler builds.
#[cfg(not(target_arch = "wasm32"))]
fn preview<S, F>(
    mut app: App<S, F>,
    config: EngineConfig,
    path: std::ffi::OsString,
) -> Result<(), String>
where
    App<S, F>: Game,
{
    let length = app.input.length();
    let frame = preview_index(length.unwrap_or(1) - 1)?;
    if let Some(n) = length {
        if frame >= n {
            return Err(format!(
                "replay ends at frame {}, requested frame {frame}",
                n - 1
            ));
        }
    }
    let dt = 1.0 / config.target_fps.unwrap_or(60) as f32;
    let mut control = EngineControl::default();
    control.set_fullscreen(config.fullscreen);
    control.set_mouse_capture(config.capture_mouse);
    let input = Input::default();
    for index in 0..=frame {
        // The engine normally drains the audio queue after each presentation.
        let mut audio = Audio::new(44100, config.audio_volume);
        app.update(&input, &mut audio, &mut control, dt);
        if let Some(error) = app.failure.take() {
            return Err(error);
        }
        if app.state.is_none() && index != frame {
            return Err(format!(
                "Lantern stopped at frame {index} before frame {frame}"
            ));
        }
    }
    rustv_std::block_on(save_preview(app.frame, path))
}

fn check_window(window: &rv_Window) -> Result<(usize, usize), String> {
    let (w, h) = dimensions(window.p_width, window.p_height)?;
    if !(1..=16).contains(&window.p_scale)
        || window.p_scale * window.p_width.max(window.p_height) > 16384
        || !(1..=1000).contains(&window.p_fps)
    {
        return Err(
            "Lantern requires scale 1..=16, scaled sides up to 16384 and fps 1..=1000".into(),
        );
    }
    if window.p_title.contains('\0') {
        return Err("Lantern window title contains a NUL".into());
    }
    if !(0.0..=1.0).contains(&window.p_volume) {
        return Err("Lantern volume must be between 0 and 1".into());
    }
    widgets::check(window)?;
    Ok((w, h))
}

/// Run a drawing callback through the game loop. A sketch can keep its
/// state in captured locals as well as leave pixels on the frame.
pub async fn rv_sketch(
    title: String,
    width: u64,
    height: u64,
    draw: impl AsyncFnMut(rv_Frame, rv_Input) -> Result<(), String>,
) -> Result<(), String> {
    let mut window = rv_window(title, width, height).await;
    window.p_scale = (960 / width.max(1)).min(540 / height.max(1)).clamp(1, 8);
    let mut draw = draw;
    rv_run(window, (), async move |page, event: rv_Input, ()| {
        if key_is_set(event.pressed, "Escape") {
            return Ok(None);
        }
        draw(page, event).await?;
        Ok(Some(()))
    })
    .await
}

/// Keep SDL on the program's main thread. Yield the executor context to the
/// engine for the duration of the loop so callbacks can await RustV futures.
#[cfg(not(target_arch = "wasm32"))]
pub async fn rv_run<S, F>(window: rv_Window, state: S, callback: F) -> Result<(), String>
where
    F: AsyncFnMut(rv_Frame, rv_Input, S) -> Result<Option<S>, String>,
{
    thread_local! {
        static RUNNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    let (w, h) = check_window(&window)?;
    if std::thread::current().name() != Some("main") || RUNNING.get() {
        return Err("call lantern.run once at a time from the main thread".into());
    }
    let input = replay::Stream::open(&window)?;
    still::game_started();
    let live = matches!(input, replay::Stream::Live);
    let mut config = EngineConfig::new(window.p_title.clone(), w, h);
    config.graphics_backend = GraphicsBackendKind::Software;
    config.scale = window.p_scale as i32;
    config.fullscreen = window.p_fullscreen;
    config.target_fps = Some(window.p_fps as u32);
    config.capture_mouse = window.p_capture_mouse;
    config.audio_enabled = window.p_audio;
    config.audio_volume = window.p_volume;
    // Version-one recordings describe a fixed logical canvas. Keep it fixed
    // during capture and replay, including when a desktop window is resized.
    config.window_decorations = !(window.p_borderless && live);
    if window.p_adaptive && live {
        config.software_presentation = lantern_engine::SoftwarePresentation::MatchDrawable;
        config.high_pixel_density = true;
    }
    let mut app = App {
        state: Some(state),
        callback,
        frame: rv_frame(window.p_width, window.p_height).await?,
        number: 0,
        elapsed: 0.0,
        text_input: window.p_text_input,
        audio: window.p_audio,
        adaptive: window.p_adaptive && live,
        keys: 0,
        buttons: 0,
        input,
        voices: Vec::new(),
        failure: None,
    };
    RUNNING.set(true);
    #[cfg(not(lantern_native_contacts))]
    lantern_engine::rustv_contacts::reset();
    let result = tokio::task::block_in_place(move || {
        if let Some(path) = std::env::var_os("RUSTV_LANTERN_PREVIEW_FILE") {
            return preview(app, config, path);
        }
        let mut engine = Engine::from_config(config)?;
        if live {
            widgets::configure(&mut engine, &window)?;
        }
        engine.run(&mut app)?;
        if let Some(error) = app.failure {
            return Err(error);
        }
        app.input.finish()
    });
    RUNNING.set(false);
    result
}
