// SPDX-License-Identifier: GPL-3.0-only
//! Adapter shared by the window, compiled web runtime and playground.
mod generated {
    include!("../build/light_pass.rs");
}

pub(crate) enum Pass<'a> {
    Lighting {
        lamps: &'a [u8],
        ambient: u64,
        glow: bool,
    },
    Grade {
        saturation: f32,
        vignette: f32,
        scanlines: f32,
    },
}

pub(crate) const LIGHT_ERROR: &str = "expected up to 64 lights, coordinates within ±16384, radius 0.125..16384, 24-bit RGB and intensity 0..4";

impl Pass<'_> {
    pub(crate) fn apply(
        &self,
        pixels: &mut [u32],
        (width, height): (usize, usize),
        (logical_w, logical_h): (usize, usize),
    ) -> Result<u64, String> {
        let (w, h) = (width as u64, height as u64);
        let (lw, lh) = (logical_w as u64, logical_h as u64);
        match *self {
            Pass::Lighting {
                lamps,
                ambient,
                glow,
            } => {
                let mut scratch = vec![0; 3 * width];
                let work = generated::rustv::rv_illuminate(
                    pixels,
                    w,
                    h,
                    lw,
                    lh,
                    lamps,
                    &mut scratch,
                    ambient,
                    glow,
                );
                if work == 0 {
                    return Err(LIGHT_ERROR.into());
                }
                Ok(work)
            }
            Pass::Grade {
                saturation,
                vignette,
                scanlines,
            } => {
                if !generated::rustv::rv_grade(pixels, w, h, lh, saturation, vignette, scanlines) {
                    return Err("expected saturation 0..2, vignette and scanlines 0..1".into());
                }
                Ok(w * h)
            }
        }
    }
}
