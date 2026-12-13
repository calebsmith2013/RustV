// SPDX-License-Identifier: GPL-3.0-only
//! Shared by native raster, the playground and compiled Lantern Web.
use super::super::raster::size;
use super::{port, Arc, Image};

fn message(code: u64) -> String {
    String::from_utf8_lossy(port::rv_sdl_bmp_message(code)).into_owned()
}

pub(crate) fn decode(data: &[u8]) -> Result<Image, String> {
    let file = port::rv_sdl_bmp_open(data);
    if file.p_error != 0 {
        return Err(message(file.p_error));
    }
    let (w, h) = (file.p_width, file.p_height);
    size(w, h)?;
    if port::rv_sdl_bmp_required(file) > data.len() as u64 {
        return Err(message(2));
    }
    let mut rgba = vec![0; (w * h * 4) as usize];
    let mut scratch = vec![0; port::rv_sdl_bmp_workspace(file) as usize];
    let code = port::rv_sdl_bmp_decode(data, &mut rgba, &mut scratch);
    if code != 0 {
        return Err(message(code));
    }
    Image::from_rgba(w, h, &rgba)
}

pub(crate) fn encode(image: Image) -> Result<Arc<[u8]>, String> {
    let (width, height, rgba) = image.rgba_pixels();
    let (w, h) = (width as u64, height as u64);
    size(w, h)?;
    let plan = port::rv_sdl_bmp_save_plan(w, h, 32, 0, false);
    let mut data = vec![0; plan.p_size as usize];
    if !port::rv_sdl_bmp_encode(w, h, &rgba, &mut data) {
        return Err(message(12));
    }
    Ok(Arc::from(data))
}
