// SPDX-License-Identifier: GPL-3.0-only
//! Split and mirror immutable sprites at load time. Sampling an animation
//! only clones the selected frame's shared pixel reference.
use super::{rv_Frame, rv_Sprite, rv_Vec2, rv_blit};
use rustv_std::RvList;
#[cfg(target_arch = "wasm32")]
use crate::{raster, sdl};
#[cfg(not(target_arch = "wasm32"))]
use rustv_modules::{raster, sdl};
use std::sync::Arc;

/// Decode an image file directly into a sprite. Use once when loading assets.
pub async fn rv_decode_sprite(data: Arc<[u8]>) -> Result<rv_Sprite, String> {
    let image = raster::rv_decode(data).await?;
    Ok(super::rv_sprite(image).await)
}

/// Build a sprite directly from tightly packed, top-down RGBA rows.
pub async fn rv_rgba_sprite(width: u64, height: u64, data: Arc<[u8]>) -> Result<rv_Sprite, String> {
    let count = super::Image::rgba_count(width, height)?;
    if data.len() != count * 4 {
        return Err("expected four bytes per RGBA pixel".into());
    }
    rustv_std::worker(move || {
        let pixels: Vec<_> = data.chunks_exact(4)
            .map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]]))
            .collect();
        Ok(rv_Sprite(width as usize, height as usize, pixels.into()))
    }).await
}

pub async fn rv_indexed_sprite(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    spec: sdl::IndexSpec,
    palette: RvList<u64>,
) -> Result<rv_Sprite, String> {
    rustv_std::worker(move || {
        let pixels = sdl::index::argb(&data, width, height, &spec, palette)?;
        Ok(rv_Sprite(width as usize, height as usize, pixels.into()))
    })
    .await
}

pub async fn rv_draw_region(
    frame: rv_Frame,
    sprite: rv_Sprite,
    crop: sdl::Rect,
    target: sdl::Rect,
    tint: u64,
    mode: String,
) -> Result<(), String> {
    let mut output = frame.lock();
    if let Some(tile) = sdl::stamp::argb(
        (&sprite.2, sprite.0, sprite.1),
        (output.pixels(), output.width(), output.height()),
        crop, target, tint, &mode,
    )? {
        output.blit_argb(tile.x, tile.y, tile.width, tile.height, &tile.pixels);
    }
    frame.select(true);
    Ok(())
}

pub async fn rv_draw_mesh(
    frame: rv_Frame,
    sprite: rv_Sprite,
    vertices: RvList<sdl::Vertex>,
    indices: RvList<u64>,
) -> Result<(), String> {
    let mut output = frame.lock();
    if let Some(tile) = sdl::mesh::argb(
        vertices, indices, (&sprite.2, sprite.0, sprite.1),
        (output.pixels(), output.width(), output.height()),
    )? {
        output.blit_argb(tile.x, tile.y, tile.width, tile.height, &tile.pixels);
    }
    frame.select(true);
    Ok(())
}

pub async fn rv_rotate_sprite(
    sprite: rv_Sprite,
    degrees: f32,
    filter: String,
) -> Result<rv_Sprite, String> {
    let large = sprite.2.len() > 16_384;
    let rotate = move || {
        let bytes: Vec<_> = sprite.2.iter().flat_map(|p| p.to_ne_bytes()).collect();
        let (w, h, out) = sdl::rotate_pixels(&bytes, sprite.0, sprite.1, degrees, &filter)?;
        let pixels = out.chunks_exact(4)
            .map(|p| u32::from_ne_bytes([p[0], p[1], p[2], p[3]]))
            .collect();
        Ok(rv_Sprite(w, h, pixels))
    };
    if large { rustv_std::worker(rotate).await } else { rotate() }
}

pub async fn rv_sprite_size(sprite: rv_Sprite) -> rv_Vec2 {
    rv_Vec2 {
        p_x: sprite.0 as f32,
        p_y: sprite.1 as f32,
    }
}

pub async fn rv_draw_centered(
    frame: rv_Frame,
    sprite: rv_Sprite,
    center: rv_Vec2,
) -> Result<(), String> {
    let (w, h) = (sprite.0, sprite.1);
    rv_blit(
        frame,
        sprite,
        center.p_x - (w / 2) as f32,
        center.p_y - (h / 2) as f32,
        w as u64,
        h as u64,
    )
    .await
}

pub async fn rv_sheet(
    sprite: rv_Sprite,
    columns: u64,
    rows: u64,
) -> Result<RvList<rv_Sprite>, String> {
    if !(1..=4096).contains(&columns) || !(1..=4096).contains(&rows) || columns * rows > 4096 {
        return Err("a Lantern sheet must have 1 to 4096 cells".into());
    }
    let (cols, rows) = (columns as usize, rows as usize);
    if sprite.0 % cols != 0 || sprite.1 % rows != 0 {
        return Err("the grid must divide the sprite into equal cells".into());
    }
    if cols * rows == 1 {
        return Ok(RvList::from_vec(vec![sprite]));
    }
    rustv_std::worker(move || {
        let (w, h) = (sprite.0 / cols, sprite.1 / rows);
        let mut frames = Vec::with_capacity(cols * rows);
        for y in 0..rows {
            for x in 0..cols {
                let mut pixels = Vec::with_capacity(w * h);
                for line in 0..h {
                    let first = (y * h + line) * sprite.0 + x * w;
                    pixels.extend_from_slice(&sprite.2[first..first + w]);
                }
                frames.push(rv_Sprite(w, h, pixels.into()));
            }
        }
        Ok(RvList::from_vec(frames))
    })
    .await
}

pub async fn rv_flip_sprite(sprite: rv_Sprite, horizontal: bool, vertical: bool) -> rv_Sprite {
    if !horizontal && !vertical {
        return sprite;
    }
    rustv_std::worker(move || {
        let (w, h) = (sprite.0, sprite.1);
        let mut pixels = Vec::with_capacity(w * h);
        for y in 0..h {
            let first = (if vertical { h - y - 1 } else { y }) * w;
            let row = &sprite.2[first..first + w];
            if horizontal {
                pixels.extend(row.iter().rev().copied());
            } else {
                pixels.extend_from_slice(row);
            }
        }
        rv_Sprite(w, h, pixels.into())
    })
    .await
}

pub async fn rv_animate(
    frames: RvList<rv_Sprite>,
    seconds: f32,
    fps: f32,
) -> Result<rv_Sprite, String> {
    if frames.len() == 0 || !seconds.is_finite() || seconds < 0.0 || !fps.is_finite() || fps <= 0.0
    {
        return Err("animate needs frames, nonnegative seconds and a positive rate".into());
    }
    let current = (f64::from(seconds) * f64::from(fps)).floor() % frames.len() as f64;
    Ok(frames.element(current as u64))
}
