// SPDX-License-Identifier: GPL-3.0-only
//! Host byte packing for core/ink.rv. Never depend on Rust field layout.
use super::super::raster::size;
use super::{details, plane, port, Image, Point, Rect, RvList, DRAW_LIMIT};

pub(super) enum Batch {
    Points(RvList<Point>),
    Lines(RvList<Point>),
    Rects(RvList<Rect>),
}

const COUNT: &str = "use up to 4096 points or rectangles and at least two points in a line strip";

fn render(
    (w, h, mut bytes): (u64, u64, Vec<u8>),
    kind: u64,
    mut scratch: Vec<u8>,
    rgba: u64,
    mode: &str,
) -> Result<Image, String> {
    let format = details(if cfg!(target_endian = "little") {
        "abgr8888"
    } else {
        "rgba8888"
    })?;
    let result = port::rv_ink_draw(
        &mut bytes,
        plane(w, h),
        &format,
        &mut scratch,
        kind,
        rgba,
        mode.as_bytes(),
        DRAW_LIMIT,
    );
    let error = match result {
        0 => return Image::from_rgba(w, h, &bytes),
        1 => COUNT,
        2 => "drawing positions must be finite and within ±16384 pixels",
        3 => "rectangle dimensions cannot exceed 16384 pixels",
        4 => "batch exceeds the drawing budget",
        5 => "expected a drawing color in 0xRRGGBBAA form",
        6 => "use none, blend, add, mod, mul, blend-premultiplied or add-premultiplied",
        _ => "invalid drawing surface",
    };
    Err(error.into())
}

pub(super) fn surface(width: u64, height: u64, rgba: u64) -> Result<Image, String> {
    size(width, height)?;
    let bytes = vec![0; (width * height * 4) as usize];
    render((width, height, bytes), 0, Vec::new(), rgba, "none")
}

pub(super) fn paint(canvas: Image, batch: Batch, rgba: u64, mode: &str) -> Result<Image, String> {
    let (kind, count, stride) = match &batch {
        Batch::Points(p) => (1, p.len(), 8),
        Batch::Lines(p) => (2, p.len(), 8),
        Batch::Rects(r) => (3, r.len(), 24),
    };
    if count > 4096 {
        return Err(COUNT.into());
    }
    let mut scratch = Vec::with_capacity(count * stride);
    match batch {
        Batch::Points(p) | Batch::Lines(p) => {
            for point in p.elements() {
                scratch.extend_from_slice(&point.p_x.to_ne_bytes());
                scratch.extend_from_slice(&point.p_y.to_ne_bytes());
            }
        }
        Batch::Rects(r) => {
            for rect in r.elements() {
                scratch.extend_from_slice(&rect.p_x.to_ne_bytes());
                scratch.extend_from_slice(&rect.p_y.to_ne_bytes());
                scratch.extend_from_slice(&rect.p_width.to_ne_bytes());
                scratch.extend_from_slice(&rect.p_height.to_ne_bytes());
            }
        }
    }
    let (w, h, data) = canvas.rgba_pixels();
    size(w as u64, h as u64)?;
    render((w as u64, h as u64, data), kind, scratch, rgba, mode)
}
