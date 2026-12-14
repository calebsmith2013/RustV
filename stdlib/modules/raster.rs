// SPDX-License-Identifier: GPL-3.0-only
//! Still-image codecs and transforms shared by CLI tools and Lantern sprites.
use image::{imageops, DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage};
use rustv_std::{prelude::TaskFuture, worker, Image};
use std::{io::Cursor, sync::Arc};
#[cfg(not(target_family = "wasm"))]
use {
    flate2::read::GzDecoder,
    resvg::{tiny_skia, usvg},
    std::io::Read,
};

const EDGE: u64 = if cfg!(target_family = "wasm") {
    512
} else {
    16_384
};
const PIXELS: u64 = if cfg!(target_family = "wasm") {
    512 * 512
} else {
    64 * 1024 * 1024
};
#[cfg(not(target_family = "wasm"))]
const SVG_BYTES: u64 = 8 * 1024 * 1024;

pub(super) fn size(width: u64, height: u64) -> Result<(u32, u32), String> {
    if !(1..=EDGE).contains(&width) || !(1..=EDGE).contains(&height) || width * height > PIXELS {
        return Err("invalid image dimensions".into());
    }
    Ok((width as u32, height as u32))
}

pub(super) fn pixels(source: Image) -> Result<RgbaImage, String> {
    let (w, h, bytes) = source.rgba_pixels();
    let (w, h) = size(w as u64, h as u64)?;
    RgbaImage::from_raw(w, h, bytes).ok_or_else(|| "invalid RGBA pixels".to_string())
}

pub(super) fn texture(pixels: RgbaImage) -> Result<Image, String> {
    Image::from_rgba(
        pixels.width() as u64,
        pixels.height() as u64,
        pixels.as_raw(),
    )
}

fn extension(format: &str) -> Result<ImageFormat, String> {
    ImageFormat::from_extension(format).ok_or_else(|| format!("unknown image format '{format}'"))
}

fn decode(bytes: &[u8], format: ImageFormat) -> Result<Image, String> {
    if format == ImageFormat::Bmp {
        return super::sdl::bitmap::decode(bytes);
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(EDGE as u32);
    limits.max_image_height = Some(EDGE as u32);
    limits.max_alloc = Some(4 * PIXELS);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = decoder.dimensions();
    size(w as u64, h as u64)?;
    if decoder.total_bytes() > 4 * PIXELS {
        return Err("decoded image exceeds the pixel buffer limit".into());
    }
    let decoded = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    texture(decoded.into_rgba8())
}

pub(crate) fn decode_bytes(data: &[u8]) -> Result<Image, String> {
    decode(data, image::guess_format(data).map_err(|e| e.to_string())?)
}

/// Detect the format by its magic bytes. Use decode_as for headerless formats.
pub fn rv_decode(data: Arc<[u8]>) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || decode_bytes(&data)))
}

pub fn rv_decode_as(data: Arc<[u8]>, format: String) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || match format.to_ascii_lowercase().as_str() {
        #[cfg(not(target_family = "wasm"))]
        "svg" | "svgz" => svg(&data),
        name => decode(&data, extension(name)?),
    }))
}

#[cfg(not(target_family = "wasm"))]
fn svg(bytes: &[u8]) -> Result<Image, String> {
    let mut inflated = Vec::new();
    let raw = if bytes.starts_with(&[0x1f, 0x8b]) {
        GzDecoder::new(bytes)
            .take(SVG_BYTES + 1)
            .read_to_end(&mut inflated)
            .map_err(|e| e.to_string())?;
        inflated.as_slice()
    } else {
        bytes
    };
    if raw.len() as u64 > SVG_BYTES {
        return Err("SVG source exceeds 8 MiB".into());
    }
    let text = std::str::from_utf8(raw).map_err(|e| e.to_string())?;
    // A byte decoder must not read files referenced by the drawing. Also
    // disable embedded images to avoid recursive, unbounded SVG decodes.
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(text, &options).map_err(|e| e.to_string())?;
    let dimensions = tree.size().to_int_size();
    let (w, h) = size(dimensions.width().into(), dimensions.height().into())?;
    let mut buffer = tiny_skia::Pixmap::new(w, h).ok_or("invalid SVG dimensions")?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut buffer.as_mut());
    // tiny-skia stores premultiplied alpha, RustV textures store straight RGBA.
    let mut rgba = Vec::with_capacity(buffer.data().len());
    for pixel in buffer.pixels() {
        let color = pixel.demultiply();
        rgba.extend_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
    }
    Image::from_rgba(w.into(), h.into(), &rgba)
}

#[cfg(not(target_family = "wasm"))]
pub fn rv_decode_svg(data: Arc<[u8]>) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || svg(&data)))
}

pub fn rv_encode(source: Image, format: String) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        let name = format.to_ascii_lowercase();
        let codec = extension(&name)?;
        if codec == ImageFormat::Bmp {
            return super::sdl::bitmap::encode(source);
        }
        let mut image = DynamicImage::ImageRgba8(pixels(source)?);
        if matches!(name.as_str(), "jpg" | "jpeg" | "pbm" | "pgm" | "ppm") {
            image = DynamicImage::ImageRgb8(image.into_rgb8());
        }
        let mut output = Cursor::new(Vec::new());
        image
            .write_to(&mut output, codec)
            .map_err(|e| e.to_string())?;
        Ok(Arc::from(output.into_inner()))
    }))
}

pub fn rv_crop(
    source: Image,
    x: u64,
    y: u64,
    width: u64,
    height: u64,
) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let (w, h) = size(width, height)?;
        let input = pixels(source)?;
        if x.saturating_add(width) > input.width() as u64
            || y.saturating_add(height) > input.height() as u64
        {
            return Err("crop outside image".into());
        }
        texture(imageops::crop_imm(&input, x as u32, y as u32, w, h).to_image())
    }))
}

pub fn rv_resize(
    source: Image,
    width: u64,
    height: u64,
    filter: String,
) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let (w, h) = size(width, height)?;
        let sample = match filter.as_str() {
            "nearest" => imageops::Nearest,
            "triangle" => imageops::Triangle,
            "catmull-rom" => imageops::CatmullRom,
            "gaussian" => imageops::Gaussian,
            "lanczos3" => imageops::Lanczos3,
            _ => return Err(format!("unknown resize filter '{filter}'")),
        };
        let input = pixels(source)?;
        // The vertical pass uses a temporary image with the original width.
        size(input.width().into(), height)?;
        texture(imageops::resize(&input, w, h, sample))
    }))
}

pub fn rv_thumbnail(source: Image, width: u64, height: u64) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let (w, h) = size(width, height)?;
        let image = DynamicImage::ImageRgba8(pixels(source)?);
        texture(
            image
                .thumbnail(w.min(image.width()), h.min(image.height()))
                .into_rgba8(),
        )
    }))
}

pub fn rv_rotate(source: Image, degrees: u64) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || match degrees % 360 {
        0 => Ok(source),
        90 => texture(imageops::rotate90(&pixels(source)?)),
        180 => texture(imageops::rotate180(&pixels(source)?)),
        270 => texture(imageops::rotate270(&pixels(source)?)),
        _ => Err("rotation must be a multiple of 90 degrees".into()),
    }))
}

pub fn rv_flip(source: Image, horizontal: bool) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let mut input = pixels(source)?;
        if horizontal {
            imageops::flip_horizontal_in_place(&mut input);
        } else {
            imageops::flip_vertical_in_place(&mut input);
        }
        texture(input)
    }))
}

pub fn rv_invert(source: Image) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let mut input = pixels(source)?;
        imageops::invert(&mut input);
        texture(input)
    }))
}

include!("raster_filters.rs");
