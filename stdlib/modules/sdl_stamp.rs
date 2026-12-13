// SPDX-License-Identifier: GPL-3.0-only
//! Bridge the standard image and Lantern frame layouts to the same
//! validated RustV-SDL nearest-neighbor copy.
use super::mesh::{self, Tile};
use super::{details, port, Image, Rect, DRAW_LIMIT};

fn request(r: Rect) -> port::rv_StampRect {
    port::rv_StampRect(r.p_x, r.p_y, r.p_width, r.p_height)
}

/// A checked crop, visible rectangle and fixed-point sampling phase.
/// Hosts can move the two tightly packed tiles without serializing
/// the entire atlas and canvas on every call.
pub struct Region(port::rv_StampPlan);

impl Region {
    pub fn new(
        source: (usize, usize),
        target: (usize, usize),
        crop: Rect,
        to: Rect,
        tint: u64,
        mode: &str,
    ) -> Result<Option<Self>, String> {
        let p = port::rv_stamp_plan(
            source.0 as u64,
            source.1 as u64,
            target.0 as u64,
            target.1 as u64,
            request(crop),
            request(to),
            tint,
            mode.as_bytes(),
            DRAW_LIMIT,
        );
        let msg = match p.p_error {
            0 => return Ok((p.p_visible.p_w > 0).then_some(Self(p))),
            1 => "invalid sprite or canvas size",
            2 => "use finite positions within ±16384 and rectangle sides from 1 to 16384",
            3 => "expected a tint in 0xRRGGBBAA form",
            4 => "use none, blend, add, mod, mul, blend-premultiplied or add-premultiplied",
            5 => "source rectangle must fit inside the sprite",
            _ => "sprite exceeds the drawing budget",
        };
        Err(msg.into())
    }

    pub fn rects(&self) -> [[usize; 4]; 2] {
        [self.0.p_crop, self.0.p_visible].map(|r| {
            [
                r.p_x as usize,
                r.p_y as usize,
                r.p_w as usize,
                r.p_h as usize,
            ]
        })
    }

    pub fn paint(&self, src: &[u8], dst: &mut [u8]) -> Result<(), String> {
        let [[_, _, sw, sh], [_, _, w, h]] = self.rects();
        if 4 * sw * sh != src.len() || 4 * w * h != dst.len() {
            return Err("invalid SDL sprite surface".into());
        }
        let p = &self.0;
        let fmt = details("rgba32")?;
        let rows = |x, y| port::rv_SdlRows(super::plane(x as u64, y as u64), false);
        let ok = port::rv_sdl_blit_window(
            src,
            rows(sw, sh),
            &fmt,
            &[],
            dst,
            rows(w, h),
            &fmt,
            &[],
            p.p_op,
            &mut [],
            p.p_window,
        );
        ok.then_some(())
            .ok_or_else(|| "invalid SDL sprite surface".into())
    }
}

// LanternEngine stores ARGB words. Only gather the requested part of
// the sprite sheet and the visible part of the frame.
pub fn argb(
    (sprite, sw, sh): (&[u32], usize, usize),
    (canvas, w, h): (&[u32], usize, usize),
    crop: Rect,
    to: Rect,
    tint: u64,
    mode: &str,
) -> Result<Option<Tile>, String> {
    let Some(region) = Region::new((sw, sh), (w, h), crop, to, tint, mode)? else {
        return Ok(None);
    };
    if sw * sh != sprite.len() || w * h != canvas.len() {
        return Err("invalid SDL sprite surface".into());
    }
    let source = mesh::read_rect(sprite, sw, region.0.p_crop);
    let mut tile = mesh::read_rect(canvas, w, region.0.p_visible);
    region.paint(&source, &mut tile)?;
    Ok(Some(Tile::from_rgba(region.0.p_visible, &tile)))
}

pub(super) fn copy(
    canvas: Image,
    source: Image,
    crop: Option<Rect>,
    to: Rect,
    tint: u64,
    mode: &str,
) -> Result<Image, String> {
    let (sw, sh) = source.dimensions();
    let (w, h) = canvas.dimensions();
    super::super::raster::size(sw as u64, sh as u64)?;
    super::super::raster::size(w as u64, h as u64)?;
    let area = crop.unwrap_or(Rect {
        p_x: 0.0,
        p_y: 0.0,
        p_width: sw as u64,
        p_height: sh as u64,
    });
    let Some(region) = Region::new((sw, sh), (w, h), area, to, tint, mode)? else {
        return Ok(canvas);
    };
    let [from, visible] = region.rects();
    let sprite = source.rgba_region(from)?;
    let mut dest = canvas.rgba_region(visible)?;
    region.paint(&sprite, &mut dest)?;
    canvas.with_rgba_region(visible, &dest)
}
