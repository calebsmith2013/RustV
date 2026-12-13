// SPDX-License-Identifier: GPL-3.0-only
//! Transfer checked vertex and pixel data to core/mesh.rv. The native and
//! WebAssembly hosts use the same topology, coverage and compositing rules.
use super::{plane, port, RvList, Vertex, DRAW_LIMIT};

const TOPOLOGY: &str = "use 3 to 4096 vertices and up to 12288 indices in groups of three";

pub(super) fn pack(
    vertices: RvList<Vertex>,
    indices: RvList<u64>,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    if vertices.len() > 4096 || indices.len() > 12288 {
        return Err(TOPOLOGY.into());
    }
    let mut points = Vec::with_capacity(vertices.len() * 24);
    for v in vertices.elements() {
        for field in [v.p_x, v.p_y, v.p_u, v.p_v] {
            points.extend_from_slice(&field.to_ne_bytes());
        }
        points.extend_from_slice(&v.p_rgba.to_ne_bytes());
    }
    let mut order = Vec::with_capacity(indices.len() * 8);
    for i in indices.elements() {
        order.extend_from_slice(&i.to_ne_bytes());
    }
    Ok((points, order))
}

fn plan(v: &[u8], i: &[u8], w: usize, h: usize) -> Result<port::rv_MeshPlan, String> {
    let layout = port::rv_mesh_plan(v, i, w as u64, h as u64, DRAW_LIMIT);
    let error = match layout.p_error {
        0 => return Ok(layout),
        1 => TOPOLOGY,
        2 => "mesh positions must be finite and within ±16384 pixels",
        3 => "mesh texture coordinates must be finite and between 0 and 1",
        4 => "expected a mesh tint in 0xRRGGBBAA form",
        5 => "mesh index is outside the vertex list",
        _ => "mesh exceeds the drawing budget",
    };
    Err(error.to_string())
}

fn paint(
    v: &[u8],
    i: &[u8],
    (input, sw, sh): (&[u8], usize, usize),
    (output, w, h): (&mut [u8], usize, usize),
    x: usize,
    y: usize,
) -> Result<(), String> {
    if !port::rv_mesh_paint(
        v, i, input, plane(sw as u64, sh as u64),
        output, plane(w as u64, h as u64), x as u64, y as u64, DRAW_LIMIT,
    ) {
        return Err("invalid mesh surface".into());
    }
    Ok(())
}

pub fn rgba(
    v: &[u8],
    i: &[u8],
    source: (&[u8], usize, usize),
    target: (&mut [u8], usize, usize),
) -> Result<usize, String> {
    let layout = plan(v, i, target.1, target.2)?;
    if layout.p_work != 0 {
        paint(v, i, source, target, 0, 0)?;
    }
    Ok(layout.p_work as usize)
}

pub struct Tile {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

fn pixel(word: &u32) -> [u8; 4] {
    word.rotate_left(8).to_be_bytes()
}

// The mesh and sprite copy paths share this conversion. The RustV
// planners have already clipped and validated the rectangle.
pub(super) fn read_rect(canvas: &[u32], pitch: usize, r: port::rv_SdlRect) -> Vec<u8> {
    let (x, y, w, h) = (r.p_x as usize, r.p_y as usize, r.p_w as usize, r.p_h as usize);
    let mut tile = Vec::with_capacity(w * h * 4);
    for row in y..y + h {
        let start = row * pitch + x;
        tile.extend(canvas[start..start + w].iter().flat_map(pixel));
    }
    tile
}

impl Tile {
    pub(super) fn from_rgba(r: port::rv_SdlRect, data: &[u8]) -> Self {
        let pixels = data.chunks_exact(4)
            .map(|q| u32::from_be_bytes([q[3], q[0], q[1], q[2]]))
            .collect();
        Self { x: r.p_x as i32, y: r.p_y as i32, width: r.p_w as usize, height: r.p_h as usize, pixels }
    }
}

// LanternEngine stores ARGB words. Work only on the visible part of the
// mesh so a small animated sign doesn't copy the whole game frame.
pub fn argb(
    vertices: RvList<Vertex>,
    indices: RvList<u64>,
    (sprite, sw, sh): (&[u32], usize, usize),
    (canvas, w, h): (&[u32], usize, usize),
) -> Result<Option<Tile>, String> {
    let (v, i) = pack(vertices, indices)?;
    let layout = plan(&v, &i, w, h)?;
    if layout.p_work == 0 {
        return Ok(None);
    }
    if w.checked_mul(h) != Some(canvas.len()) || sw.checked_mul(sh) != Some(sprite.len()) {
        return Err("invalid mesh surface".into());
    }
    let r = layout.p_bounds;
    let mut tile = read_rect(canvas, w, r);
    let image: Vec<u8> = sprite.iter().flat_map(pixel).collect();
    paint(&v, &i, (&image, sw, sh), (&mut tile, r.p_w as usize, r.p_h as usize), r.p_x as usize, r.p_y as usize)?;
    Ok(Some(Tile::from_rgba(r, &tile)))
}
