// SPDX-License-Identifier: GPL-3.0-only
//! Portable RustV-SDL operations shared by the SDK and the playground.
//! The included functions come from the same pinned RustV sources that
//! implement the native SDL entry points in the private engine build.
#![forbid(unsafe_code)]
use rustv_std::{worker, Image, RvList};
use std::sync::Arc;

mod generated {
    include!(env!("RUSTV_SDL_SLICES_RS"));
}
use generated::rustv as port;
#[path = "sdl_audio_stream.rs"]
mod audio_stream;
pub use audio_stream::AudioStream;
#[path = "sdl_bitmap.rs"]
pub(super) mod bitmap;
#[path = "sdl_draw.rs"]
mod draw;
#[path = "sdl_index.rs"]
pub mod index;
#[path = "sdl_pixels.rs"]
mod pixels;
use pixels::packed_format as details;
#[path = "sdl_mesh.rs"]
pub mod mesh;
#[path = "sdl_stamp.rs"]
pub mod stamp;
#[path = "sdl_wave.rs"]
#[doc(hidden)]
pub mod wave;
#[path = "sdl_stream.rs"]
mod stream;
pub use stream::Stream;

/// Open an independent copy of the bytes at position zero.
pub async fn rv_memory(data: Arc<[u8]>, mode: String) -> Result<Stream, String> {
    Stream::open(&data, &mode, stream::LIMIT)
}

/// Start with an empty growable file.
pub async fn rv_writer() -> Stream {
    Stream::writer(stream::LIMIT)
}

pub async fn rv_tell(stream: Stream) -> u64 {
    stream.tell()
}

pub async fn rv_stream_size(stream: Stream) -> u64 {
    stream.size()
}

pub async fn rv_seek(stream: Stream, offset: i64, origin: String) -> Result<u64, String> {
    stream.seek(offset, &origin)
}

/// Return a snapshot without changing the cursor.
pub async fn rv_contents(stream: Stream) -> Arc<[u8]> {
    stream.contents()
}

pub async fn rv_read_bytes(stream: Stream, count: u64) -> Arc<[u8]> {
    stream.read(count)
}

pub async fn rv_read_exact(stream: Stream, count: u64) -> Result<Arc<[u8]>, String> {
    stream.read_exact(count)
}

pub async fn rv_write_bytes(stream: Stream, data: Arc<[u8]>) -> Result<u64, String> {
    stream.write(&data)
}

pub async fn rv_read_uint(stream: Stream, format: String) -> Result<u64, String> {
    stream.read_word(&format, false)
}

pub async fn rv_read_int(stream: Stream, format: String) -> Result<i64, String> {
    stream.read_word(&format, true).map(|word| word as i64)
}

pub async fn rv_write_uint(stream: Stream, format: String, value: u64) -> Result<(), String> {
    stream.write_word(&format, value, false)
}

pub async fn rv_write_int(stream: Stream, format: String, value: i64) -> Result<(), String> {
    stream.write_word(&format, value as u64, true)
}

const DRAW_LIMIT: u64 = if cfg!(target_family = "wasm") {
    2 * 1024 * 1024
} else {
    64 * 1024 * 1024
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub p_x: f32,
    pub p_y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub p_x: f32,
    pub p_y: f32,
    pub p_width: u64,
    pub p_height: u64,
}

pub async fn rv_point(x: f32, y: f32) -> Point {
    Point { p_x: x, p_y: y }
}

pub async fn rv_rect(x: f32, y: f32, width: u64, height: u64) -> Rect {
    Rect { p_x: x, p_y: y, p_width: width, p_height: height }
}

pub async fn rv_surface(width: u64, height: u64, rgba: u64) -> Result<Image, String> {
    worker(move || draw::surface(width, height, rgba)).await
}

pub async fn rv_blit(
    canvas: Image,
    source: Image,
    target: Rect,
    tint: u64,
    mode: String,
) -> Result<Image, String> {
    worker(move || stamp::copy(canvas, source, None, target, tint, &mode)).await
}

pub async fn rv_blit_region(
    canvas: Image,
    source: Image,
    crop: Rect,
    target: Rect,
    tint: u64,
    mode: String,
) -> Result<Image, String> {
    worker(move || stamp::copy(canvas, source, Some(crop), target, tint, &mode)).await
}

pub async fn rv_draw_points(
    canvas: Image,
    points: RvList<Point>,
    rgba: u64,
    mode: String,
) -> Result<Image, String> {
    worker(move || draw::paint(canvas, draw::Batch::Points(points), rgba, &mode)).await
}

pub async fn rv_draw_lines(
    canvas: Image,
    points: RvList<Point>,
    rgba: u64,
    mode: String,
) -> Result<Image, String> {
    worker(move || draw::paint(canvas, draw::Batch::Lines(points), rgba, &mode)).await
}

pub async fn rv_fill_rects(
    canvas: Image,
    rects: RvList<Rect>,
    rgba: u64,
    mode: String,
) -> Result<Image, String> {
    worker(move || draw::paint(canvas, draw::Batch::Rects(rects), rgba, &mode)).await
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub p_x: f32,
    pub p_y: f32,
    pub p_u: f32,
    pub p_v: f32,
    pub p_rgba: u64,
}

pub async fn rv_vertex(x: f32, y: f32, u: f32, v: f32, rgba: u64) -> Vertex {
    Vertex { p_x: x, p_y: y, p_u: u, p_v: v, p_rgba: rgba }
}

pub async fn rv_geometry(
    canvas: Image,
    source: Image,
    vertices: RvList<Vertex>,
    indices: RvList<u64>,
) -> Result<Image, String> {
    worker(move || {
        let (w, h, mut data) = canvas.rgba_pixels();
        let (sw, sh, texture) = source.rgba_pixels();
        super::raster::size(w as u64, h as u64)?;
        super::raster::size(sw as u64, sh as u64)?;
        let (v, i) = mesh::pack(vertices, indices)?;
        mesh::rgba(&v, &i, (&texture, sw, sh), (&mut data, w, h))?;
        Image::from_rgba(w as u64, h as u64, &data)
    })
    .await
}

// Lantern addresses the face buttons by position. Also accept the letters
// used in SDL mapping strings, regardless of the legends on the device.
fn face_position(name: &str) -> i64 {
    ["South", "East", "West", "North"]
        .iter()
        .position(|position| name.eq_ignore_ascii_case(position))
        .map_or_else(|| port::rv_sdl_pad_name(name.as_bytes(), 2), |id| id as i64)
}

pub async fn rv_gamepad_label(model: String, button: String) -> Result<String, String> {
    let kind = port::rv_sdl_pad_name(model.as_bytes(), 0);
    if kind < 0 || model.starts_with(['+', '-']) {
        return Err(format!("unknown SDL gamepad type '{model}'"));
    }
    let style = port::rv_sdl_pad_style(kind);
    let label = port::rv_sdl_pad_label(style, face_position(&button));
    match label {
        1..=8 => Ok(
            ["A", "B", "X", "Y", "Cross", "Circle", "Square", "Triangle"][(label - 1) as usize]
                .into(),
        ),
        _ => Err("expected South, East, West or North".into()),
    }
}

fn decimal(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit())
}

// SDL tolerates trailing data in its database. A single element passed
// directly by a game author is easier to debug with a strict spelling.
fn pad_source(element: &str) -> bool {
    let word = element.strip_prefix(['+', '-']).unwrap_or(element);
    if let Some(axis) = word.strip_prefix('a') {
        return decimal(axis.strip_suffix('~').unwrap_or(axis));
    }
    if let Some(button) = word.strip_prefix('b') {
        return word == element && decimal(button);
    }
    if let Some((hat, mask)) = word.strip_prefix('h').and_then(|s| s.split_once('.')) {
        return word == element && hat.len() == 1 && decimal(hat) && decimal(mask);
    }
    false
}

/// Sample one binding with polling semantics. Does not read a device.
pub async fn rv_gamepad_value(control: String, element: String, raw: i64) -> Result<i64, String> {
    let prefix = control.as_bytes().first().copied().unwrap_or_default();
    let axis = port::rv_sdl_pad_name(control.as_bytes(), 1);
    let button = face_position(&control);
    if axis < 0 && button < 0 {
        return Err(format!("unknown SDL gamepad control '{control}'"));
    }
    if element.len() > 128 || !pad_source(&element) {
        return Err(format!(
            "expected an axis, button or hat such as a0, b2 or h0.8, got '{element}'"
        ));
    }
    let bind = port::rv_sdl_pad_binding(axis, button, u64::from(prefix), element.as_bytes());
    match bind.p_kind {
        1 if !(0..=1).contains(&raw) => return Err("a button must be 0 or 1".into()),
        2 if i16::try_from(raw).is_err() => return Err("an axis must be in -32768..32767".into()),
        3 if !(1..=15).contains(&bind.p_low) || !(0..=15).contains(&raw) => {
            return Err("expected a hat state from 0 to 15 and mask from 1 to 15".into());
        }
        1..=3 => Ok(port::rv_sdl_pad_value(bind, raw, false)),
        _ => Err("invalid SDL gamepad binding or index".into()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roll {
    pub p_state: u64,
    pub p_value: u64,
}

/// Use the returned state for the next draw. An explicit zero is a seed.
pub async fn rv_roll(state: u64, limit: u64) -> Result<Roll, String> {
    if !(1..=i32::MAX as u64).contains(&limit) {
        return Err("sdl.roll requires a limit from 1 to 2147483647".into());
    }
    let draw = port::rv_sdl_rand(state, limit as i64);
    Ok(Roll {
        p_state: draw.p_state,
        p_value: draw.p_word,
    })
}

pub async fn rv_crc16(seed: u64, data: Arc<[u8]>) -> u64 {
    worker(move || port::rv_sdl_crc16(seed, &data)).await
}

pub async fn rv_crc32(seed: u64, data: Arc<[u8]>) -> u64 {
    worker(move || port::rv_sdl_crc32(seed, &data)).await
}

pub async fn rv_murmur3(data: Arc<[u8]>, seed: u64) -> u64 {
    worker(move || port::rv_sdl_murmur3(&data, seed)).await
}

fn plane(w: u64, h: u64) -> port::rv_SdlPlane {
    port::rv_SdlPlane(w, h, w * 4)
}

pub async fn rv_resize(
    source: Image,
    width: u64,
    height: u64,
    filter: String,
) -> Result<Image, String> {
    super::raster::size(width, height)?;
    if !matches!(filter.as_str(), "nearest" | "linear") {
        return Err("sdl.resize expects nearest or linear".into());
    }
    worker(move || {
        let (w, h, bytes) = source.rgba_pixels();
        let from = plane(w as u64, h as u64);
        let to = plane(width, height);
        let mut out = vec![0; (width * height * 4) as usize];
        // Choose full intermediate precision on every platform.
        let ok = if filter == "nearest" {
            port::rv_sdl_nearest(&bytes, from, &mut out, to, 4, true)
        } else {
            port::rv_sdl_bilinear(&bytes, from, &mut out, to, true, true)
        };
        if !ok {
            return Err("unsupported SDL image layout".into());
        }
        Image::from_rgba(width, height, &out)
    })
    .await
}

// Rotation samples all four channels independently. Lantern can pass its
// packed ARGB pixels directly in native byte order. The playground uses RGBA.
pub fn rotate_pixels(
    bytes: &[u8],
    w: usize,
    h: usize,
    degrees: f32,
    filter: &str,
) -> Result<(usize, usize, Vec<u8>), String> {
    rotate_checked(bytes, w, h, degrees, filter, |w, h| super::raster::size(w, h).is_ok())
}

// A frozen playground frame can be wider than a standard image. Check
// both the original and the rotated bounding box against the caller's cap.
pub(crate) fn rotate_checked(
    bytes: &[u8],
    w: usize,
    h: usize,
    degrees: f32,
    filter: &str,
    fits: impl Fn(u64, u64) -> bool,
) -> Result<(usize, usize, Vec<u8>), String> {
    let (w, h) = (w as u64, h as u64);
    if !fits(w, h) {
        return Err("invalid image dimensions".into());
    }
    if bytes.len() != (w * h * 4) as usize {
        return Err("invalid rotation source".into());
    }
    if !degrees.is_finite() {
        return Err("rotation expects a finite angle in degrees".into());
    }
    let smooth = match filter {
        "nearest" => false,
        "linear" => true,
        _ => return Err("rotation expects nearest or linear".into()),
    };
    let center = port::rv_SdlPoint2(w as f32 * 0.5, h as f32 * 0.5);
    let turn = port::rv_sdl_rotation(w, h, degrees.into(), center);
    let (width, height) = (turn.p_bounds.p_w as u64, turn.p_bounds.p_h as u64);
    if !fits(width, height) {
        return Err("invalid image dimensions".into());
    }
    let mut out = vec![0; (width * height * 4) as usize];
    if !port::rv_sdl_rotate(
        bytes, plane(w, h), &mut out, plane(width, height), 4, turn, center, false, false, smooth,
    ) {
        return Err("unsupported SDL rotation layout".into());
    }
    Ok((width as usize, height as usize, out))
}

pub async fn rv_rotate(source: Image, degrees: f32, filter: String) -> Result<Image, String> {
    worker(move || {
        let (w, h, bytes) = source.rgba_pixels();
        let (width, height, out) = rotate_pixels(&bytes, w, h, degrees, &filter)?;
        Image::from_rgba(width as u64, height as u64, &out)
    })
    .await
}

pub async fn rv_flip(source: Image, horizontal: bool, vertical: bool) -> Result<Image, String> {
    if !horizontal && !vertical {
        return Ok(source);
    }
    worker(move || {
        let (w, h, mut pixels) = source.rgba_pixels();
        let pitch = (w * 4) as u64;
        if horizontal && !port::rv_sdl_flip_horizontal(&mut pixels, pitch, w as u64, 4)
            || vertical && !port::rv_sdl_flip_vertical(&mut pixels, pitch)
        {
            return Err("unsupported SDL image layout".into());
        }
        Image::from_rgba(w as u64, h as u64, &pixels)
    })
    .await
}

// Palette entries include alpha, so quantization can change transparency.
fn palette_bytes(palette: RvList<u64>) -> Result<Vec<u8>, String> {
    if !(1..=256).contains(&palette.len()) {
        return Err("an SDL palette needs 1 to 256 RGBA colors".into());
    }
    let mut values = Vec::with_capacity(palette.len() * 4);
    for pixel in palette.elements() {
        let packed = u32::try_from(pixel).map_err(|_| "expected RGBA colors in 0xRRGGBBAA form")?;
        values.extend_from_slice(&packed.to_be_bytes());
    }
    Ok(values)
}

pub async fn rv_closest(palette: RvList<u64>, rgba: u64) -> Result<u64, String> {
    if rgba > u32::MAX as u64 {
        return Err("expected an RGBA color in 0xRRGGBBAA form".into());
    }
    Ok(port::rv_sdl_find_color(&palette_bytes(palette)?, rgba))
}

pub async fn rv_quantize(source: Image, palette: RvList<u64>) -> Result<Image, String> {
    let colors = palette_bytes(palette)?;
    worker(move || index::quantize(source, &colors)).await
}

#[derive(Clone, Debug, PartialEq)]
pub struct IndexSpec {
    pub p_bits: u64,
    pub p_order: String,
}

pub async fn rv_index_spec(bits: u64, order: String) -> Result<IndexSpec, String> {
    let spec = IndexSpec {
        p_bits: bits,
        p_order: order,
    };
    spec.bitmap()?;
    Ok(spec)
}

pub async fn rv_index_bytes(width: u64, height: u64, spec: IndexSpec) -> Result<u64, String> {
    spec.bytes(width, height)
}

pub async fn rv_pack_indices(
    indices: Arc<[u8]>,
    width: u64,
    height: u64,
    spec: IndexSpec,
) -> Result<Arc<[u8]>, String> {
    worker(move || index::pack(&indices, width, height, &spec).map(Into::into)).await
}

pub async fn rv_unpack_indices(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    spec: IndexSpec,
) -> Result<Arc<[u8]>, String> {
    worker(move || index::unpack(&data, width, height, &spec).map(Into::into)).await
}

pub async fn rv_encode_indexed(
    source: Image,
    spec: IndexSpec,
    palette: RvList<u64>,
) -> Result<Arc<[u8]>, String> {
    let colors = palette_bytes(palette)?;
    worker(move || index::encode(source, &spec, &colors).map(Into::into)).await
}

pub async fn rv_indexed_image(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    spec: IndexSpec,
    palette: RvList<u64>,
) -> Result<Image, String> {
    let colors = palette_bytes(palette)?;
    worker(move || index::expand(&data, width, height, &spec, &colors)).await
}

#[derive(Clone, Debug, PartialEq)]
pub struct PixelSpec {
    pub p_format: String,
    pub p_space: String,
}

pub async fn rv_pixel_spec(format: String, space: String) -> Result<PixelSpec, String> {
    let spec = PixelSpec {
        p_format: format,
        p_space: space,
    };
    spec.layout()?;
    Ok(spec)
}

pub async fn rv_pixel_bytes(width: u64, height: u64, spec: PixelSpec) -> Result<u64, String> {
    spec.bytes(width, height)
}

pub async fn rv_pixel_pitch(width: u64, spec: PixelSpec) -> Result<u64, String> {
    spec.bytes(width, 1)?;
    Ok(port::rv_sdl_row_bytes(spec.p_format.as_bytes(), width))
}

pub async fn rv_pack_rows(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    pitch: u64,
    spec: PixelSpec,
) -> Result<Arc<[u8]>, String> {
    let area = Rect { p_x: 0.0, p_y: 0.0, p_width: width, p_height: height };
    worker(move || pixels::update(None, width, height, spec, area, data, pitch)).await
}

pub async fn rv_update_pixels(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    spec: PixelSpec,
    area: Rect,
    patch: Arc<[u8]>,
    pitch: u64,
) -> Result<Arc<[u8]>, String> {
    worker(move || pixels::update(Some(data), width, height, spec, area, patch, pitch)).await
}

pub async fn rv_encode_pixels(source: Image, to: PixelSpec) -> Result<Arc<[u8]>, String> {
    worker(move || pixels::encode(source, to)).await
}

pub async fn rv_decode_pixels(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    from: PixelSpec,
) -> Result<Image, String> {
    worker(move || pixels::decode(data, width, height, from)).await
}

pub async fn rv_convert_pixels(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    from: PixelSpec,
    to: PixelSpec,
) -> Result<Arc<[u8]>, String> {
    worker(move || pixels::transcode(data, width, height, from, to)).await
}

pub async fn rv_pack(format: String, rgba: u64) -> Result<u64, String> {
    if rgba > u32::MAX as u64 {
        return Err("expected an RGBA color in 0xRRGGBBAA form".into());
    }
    Ok(port::rv_sdl_pack(&details(&format)?, rgba, true))
}

pub async fn rv_unpack(format: String, pixel: u64) -> Result<u64, String> {
    let layout = details(&format)?;
    if pixel >= 1u64 << layout[4] {
        return Err("pixel exceeds the selected SDL format".into());
    }
    Ok(port::rv_sdl_unpack(&layout, pixel))
}

const AUDIO_MIB: u64 = if cfg!(target_arch = "wasm32") { 8 } else { 32 };

/// Original WAVE encoding and the decoded, interleaved sample buffer.
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    pub p_spec: AudioSpec,
    pub p_frames: u64,
    pub p_encoding: String,
    pub p_bits: u64,
    pub p_samples: Arc<[u8]>,
}

pub async fn rv_load_wav(data: Arc<[u8]>) -> Result<Wave, String> {
    wave::check_size(data.len() as u64)?;
    worker(move || wave::load(&data)).await
}

pub async fn rv_save_wav(samples: Arc<[u8]>, spec: AudioSpec) -> Result<Arc<[u8]>, String> {
    wave::check_size(samples.len() as u64)?;
    worker(move || wave::save(&samples, spec)).await
}

fn sample_format(format: &str) -> Result<u64, String> {
    Ok(match format {
        "u8" => 0x0008,
        "s8" => 0x8008,
        "s16le" => 0x8010,
        "s16be" => 0x9010,
        "s32le" => 0x8020,
        "s32be" => 0x9020,
        "f32le" => 0x8120,
        "f32be" => 0x9120,
        _ => return Err(format!("unknown SDL sample format '{format}'")),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioSpec {
    pub p_format: String,
    pub p_channels: u64,
    pub p_rate: u64,
}

impl AudioSpec {
    fn native(&self) -> Result<port::rv_SdlAudioSpec, String> {
        let id = sample_format(&self.p_format)?;
        if !(1..=8).contains(&self.p_channels) {
            return Err("SDL audio expects 1 to 8 channels".into());
        }
        if !(8000..=192000).contains(&self.p_rate) {
            return Err("SDL audio expects a sample rate from 8000 to 192000 Hz".into());
        }
        Ok(port::rv_SdlAudioSpec(id, self.p_channels, self.p_rate))
    }
}

pub async fn rv_audio_spec(format: String, channels: u64, rate: u64) -> Result<AudioSpec, String> {
    let spec = AudioSpec {
        p_format: format,
        p_channels: channels,
        p_rate: rate,
    };
    spec.native()?;
    Ok(spec)
}

pub async fn rv_audio_frames(data: Arc<[u8]>, spec: AudioSpec) -> Result<u64, String> {
    let layout = spec.native()?;
    let plan = port::rv_sdl_audio_plan(data.len() as u64, layout, layout);
    plan.p_valid
        .then_some(plan.p_frames)
        .ok_or_else(|| "SDL audio requires complete interleaved sample frames".into())
}

/// Start a reusable converter for interleaved PCM sample frames.
pub async fn rv_audio_stream(from: AudioSpec, to: AudioSpec) -> Result<AudioStream, String> {
    AudioStream::open(from, to, AUDIO_MIB * 1024 * 1024)
}

/// Return all complete output available without padding the recording.
pub async fn rv_push_audio(stream: AudioStream, data: Arc<[u8]>) -> Result<Arc<[u8]>, String> {
    worker(move || stream.push(data, false)).await
}

/// Drain the filter and reset the stream for the next recording.
pub async fn rv_finish_audio(stream: AudioStream) -> Result<Arc<[u8]>, String> {
    worker(move || stream.push(Arc::from([]), true)).await
}

/// Each output lane selects a zero-based input channel or -1 for silence.
pub async fn rv_remap_audio(
    data: Arc<[u8]>,
    spec: AudioSpec,
    channels: RvList<i64>,
) -> Result<Arc<[u8]>, String> {
    worker(move || audio_stream::remap(data, spec, channels)).await
}

pub async fn rv_convert_audio(
    data: Arc<[u8]>,
    from: AudioSpec,
    to: AudioSpec,
) -> Result<Arc<[u8]>, String> {
    let from = from.native()?;
    let to = to.native()?;
    let plan = port::rv_sdl_audio_plan(data.len() as u64, from, to);
    if !plan.p_valid {
        return Err("SDL audio requires complete interleaved sample frames".into());
    }
    // Check the expanded size before allocating, including on wasm32.
    wave::check_size(data.len() as u64)?;
    wave::check_size(plan.p_size)?;
    if from.p_rate == to.p_rate && from.p_format == to.p_format && from.p_channels == to.p_channels
    {
        return Ok(data);
    }
    worker(move || {
        let mut result = vec![0; plan.p_size as usize];
        let mut scratch = vec![0; plan.p_work as usize];
        if !port::rv_sdl_convert_clip(&mut result, &data, &mut scratch, from, to) {
            return Err("SDL audio conversion failed".into());
        }
        Ok(Arc::from(result))
    })
    .await
}

pub async fn rv_mix(
    base: Arc<[u8]>,
    source: Arc<[u8]>,
    format: String,
    volume: f32,
) -> Result<Arc<[u8]>, String> {
    let id = sample_format(&format)?;
    if !(0.0..=1.0).contains(&volume) {
        return Err("sdl.mix volume must be between 0 and 1".into());
    }
    if base.len() != source.len() {
        return Err("sdl.mix expects equal-length sample buffers".into());
    }
    worker(move || {
        let mut output = base.to_vec();
        if !port::rv_sdl_mix_audio(&mut output, &source, id, volume) {
            return Err("invalid SDL audio buffers".into());
        }
        Ok(Arc::from(output))
    })
    .await
}

pub async fn rv_srgb_to_linear(value: f32) -> f32 {
    port::rv_sdl_srgb_to_linear(value)
}

pub async fn rv_srgb_from_linear(value: f32) -> f32 {
    port::rv_sdl_srgb_from_linear(value)
}

pub async fn rv_pq_to_nits(value: f32) -> f32 {
    port::rv_sdl_pq_to_nits(value)
}

pub async fn rv_pq_from_nits(value: f32) -> f32 {
    port::rv_sdl_pq_from_nits(value)
}

/// Gregorian date and wall time. The offset is in seconds east of UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateTime {
    pub p_year: i64,
    pub p_month: u64,
    pub p_day: u64,
    pub p_hour: u64,
    pub p_minute: u64,
    pub p_second: u64,
    pub p_nanosecond: u64,
    pub p_utc_offset: i64,
}

/// Sunday and the first day of January both have index zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DayInfo {
    pub p_days_since_epoch: i64,
    pub p_weekday: u64,
    pub p_day_of_year: u64,
    pub p_days_in_month: u64,
}

fn calendar_index(value: u64) -> i64 {
    // Negative fields always fail validation, including huge unsigned inputs.
    i64::try_from(value).unwrap_or(-1)
}

fn calendar_day(year: i64, month: u64, day: u64) -> Result<DayInfo, String> {
    if i32::try_from(year).is_err() {
        return Err("calendar year must fit in a signed 32-bit integer".into());
    }
    let value = port::rv_sdl_civil_day(year, calendar_index(month), calendar_index(day));
    if value.p_length == 0 {
        return Err("month must be between 1 and 12".into());
    }
    if value.p_ordinal < 0 {
        return Err(format!("day must be between 1 and {}", value.p_length));
    }
    Ok(DayInfo {
        p_days_since_epoch: value.p_days,
        p_weekday: value.p_weekday as u64,
        p_day_of_year: value.p_ordinal as u64,
        p_days_in_month: value.p_length as u64,
    })
}

/// Start at midnight UTC. Set the clock fields or offset on a mutable copy.
pub async fn rv_date(year: i64, month: u64, day: u64) -> Result<DateTime, String> {
    calendar_day(year, month, day)?;
    Ok(DateTime {
        p_year: year,
        p_month: month,
        p_day: day,
        p_hour: 0,
        p_minute: 0,
        p_second: 0,
        p_nanosecond: 0,
        p_utc_offset: 0,
    })
}

/// Read the calendar fields as written, before applying a timezone offset.
pub async fn rv_day_info(date: DateTime) -> Result<DayInfo, String> {
    calendar_day(date.p_year, date.p_month, date.p_day)
}

/// Split signed Unix nanoseconds into a UTC date and a nonnegative fraction.
pub async fn rv_utc(nanos: i64) -> DateTime {
    let value = port::rv_sdl_utc(nanos);
    DateTime {
        p_year: value.p_year,
        p_month: value.p_month as u64,
        p_day: value.p_day as u64,
        p_hour: value.p_hour as u64,
        p_minute: value.p_minute as u64,
        p_second: value.p_second as u64,
        p_nanosecond: value.p_nanosecond as u64,
        p_utc_offset: 0,
    }
}

/// Convert to signed Unix nanoseconds. Fail if the instant cannot fit.
pub async fn rv_timestamp(date: DateTime) -> Result<i64, String> {
    let value = port::rv_sdl_timestamp(port::rv_SdlDateTime {
        p_year: date.p_year,
        p_month: calendar_index(date.p_month),
        p_day: calendar_index(date.p_day),
        p_hour: calendar_index(date.p_hour),
        p_minute: calendar_index(date.p_minute),
        p_second: calendar_index(date.p_second),
        p_nanosecond: calendar_index(date.p_nanosecond),
        p_offset: date.p_utc_offset,
    });
    match value.p_error {
        0 => Ok(value.p_nanos),
        1 => Err("month must be between 1 and 12".into()),
        2 => Err("day outside the selected month".into()),
        3 => Err("hour must be between 0 and 23".into()),
        4 => Err("minute must be between 0 and 59".into()),
        5 => Err("second must be between 0 and 60".into()),
        6 => Err("nanosecond must be between 0 and 999999999".into()),
        7 => Err("calendar year and UTC offset must fit in signed 32-bit integers".into()),
        _ => Err("date outside the signed Unix nanosecond range".into()),
    }
}

/// Convert Unix nanoseconds to Windows 100 ns units, truncating toward zero.
pub async fn rv_to_filetime(nanos: i64) -> u64 {
    port::rv_sdl_to_filetime(nanos)
}

/// Convert Windows 100 ns units to Unix nanoseconds, clamping at SDL's limits.
pub async fn rv_from_filetime(ticks: u64) -> i64 {
    port::rv_sdl_from_filetime(ticks)
}

fn elapsed_ticks(start: u64, now: u64, frequency: u64, ms: bool) -> Result<u64, String> {
    if frequency == 0 || frequency > u32::MAX as u64 {
        return Err("counter frequency must be between 1 and 4294967295 Hz".into());
    }
    let rate = port::rv_sdl_tick_rate(frequency, ms, false);
    Ok(port::rv_sdl_ticks(start, now, rate))
}

/// Scale a wrapping performance counter to elapsed nanoseconds.
pub async fn rv_ticks_ns(start: u64, now: u64, frequency: u64) -> Result<u64, String> {
    elapsed_ticks(start, now, frequency, false)
}

/// Scale a wrapping performance counter to elapsed whole milliseconds.
pub async fn rv_ticks_ms(start: u64, now: u64, frequency: u64) -> Result<u64, String> {
    elapsed_ticks(start, now, frequency, true)
}
