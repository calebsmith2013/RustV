// SPDX-License-Identifier: GPL-3.0-only
use super::light_pass::{Pass, LIGHT_ERROR};
use super::{rv_Frame, rv_Light};
use rustv_std::RvList;

fn apply(page: rv_Frame, pass: Pass<'_>) -> Result<(), String> {
    let mut frame = page.lock();
    let physical = (frame.width(), frame.height());
    let logical = frame.logical_extent();
    let mut pixels = frame.pixels().to_vec();
    pass.apply(&mut pixels, physical, logical)?;
    // Cover the entire physical buffer without resampling its contents at
    // the lower logical resolution of a high-density window.
    frame.blit_argb_scaled(0, 0, logical, physical, &pixels);
    drop(frame);
    page.select(true);
    Ok(())
}

fn lighting(
    page: rv_Frame,
    ambient: u64,
    lights: RvList<rv_Light>,
    glow: bool,
) -> Result<(), String> {
    if lights.len() > 64 {
        return Err(LIGHT_ERROR.into());
    }
    let mut lamps = Vec::with_capacity(lights.len() * 20);
    for light in lights.as_slice() {
        let color = u32::try_from(light.p_color).map_err(|_| LIGHT_ERROR)?;
        lamps.extend_from_slice(&light.p_center.p_x.to_ne_bytes());
        lamps.extend_from_slice(&light.p_center.p_y.to_ne_bytes());
        lamps.extend_from_slice(&light.p_radius.to_ne_bytes());
        lamps.extend_from_slice(&color.to_ne_bytes());
        lamps.extend_from_slice(&light.p_intensity.to_ne_bytes());
    }
    apply(
        page,
        Pass::Lighting {
            lamps: &lamps,
            ambient,
            glow,
        },
    )
}

pub async fn rv_illuminate(
    page: rv_Frame,
    ambient: u64,
    lights: RvList<rv_Light>,
) -> Result<(), String> {
    lighting(page, ambient, lights, false)
}

pub async fn rv_glow(page: rv_Frame, lights: RvList<rv_Light>) -> Result<(), String> {
    lighting(page, 0, lights, true)
}

pub async fn rv_grade(
    page: rv_Frame,
    saturation: f32,
    vignette: f32,
    scanlines: f32,
) -> Result<(), String> {
    apply(
        page,
        Pass::Grade {
            saturation,
            vignette,
            scanlines,
        },
    )
}
