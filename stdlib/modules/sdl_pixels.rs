// SPDX-License-Identifier: GPL-3.0-only
//! Validate complete RGB and video buffers before calling the RustV-SDL kernels.
use super::super::raster::size;
use super::{port, Arc, Image, PixelSpec};

pub(super) fn packed_format(name: &str) -> Result<[u8; 32], String> {
    let id = port::rv_sdl_rgb_format(name.as_bytes());
    if id == 0 || id & 255 > 4 {
        return Err(format!("unknown SDL packed pixel format '{name}'"));
    }
    let mut details = [0; 32];
    if !port::rv_sdl_init_format(&mut details, id, port::rv_sdl_pixel_masks(id)) {
        return Err("invalid SDL pixel layout".into());
    }
    Ok(details)
}

impl PixelSpec {
    fn image() -> Self {
        Self {
            p_format: "rgba32".into(),
            p_space: "srgb".into(),
        }
    }

    pub(super) fn layout(&self) -> Result<(u64, u64), String> {
        let video = port::rv_sdl_video_format(self.p_format.as_bytes());
        if video != 0 {
            let space = port::rv_sdl_video_space(self.p_space.as_bytes());
            if space == 0 {
                return Err("use bt601, bt601_full, bt709, bt709_full or bt2020_full for SDL video".into());
            }
            return Ok((video, space));
        }
        let format = port::rv_sdl_rgb_format(self.p_format.as_bytes());
        if format == 0 {
            return Err(format!("unknown SDL pixel format '{}'", self.p_format));
        }
        let transfer = port::rv_sdl_rgb_transfer(self.p_space.as_bytes());
        if transfer == 0 {
            return Err("use srgb, linear or hdr10 for the SDL color space".into());
        }
        Ok((format, transfer))
    }

    pub(super) fn bytes(&self, width: u64, height: u64) -> Result<u64, String> {
        size(width, height)?;
        self.layout()?;
        let count = port::rv_sdl_pixel_bytes(self.p_format.as_bytes(), width, height);
        if count == 0 {
            return Err("invalid SDL pixel layout".into());
        }
        if count > 256 * 1024 * 1024 {
            return Err("SDL pixel buffers are limited to 256 MiB each".into());
        }
        Ok(count)
    }
}

// A patch starts at a whole pixel. Fractional origins would shift a
// shared chroma sample, so reject them instead of silently rounding.
pub(super) fn update(
    data: Option<Arc<[u8]>>,
    width: u64,
    height: u64,
    spec: PixelSpec,
    area: super::Rect,
    patch: Arc<[u8]>,
    pitch: u64,
) -> Result<Arc<[u8]>, String> {
    let size = spec.bytes(width, height)? as usize;
    if data.as_ref().is_some_and(|base| base.len() != size) {
        return Err(format!("expected {size} bytes of tightly packed SDL pixels"));
    }
    if area.p_x.fract() != 0.0 || area.p_y.fract() != 0.0 || area.p_x < 0.0 || area.p_y < 0.0
        || area.p_width == 0 || area.p_height == 0 || area.p_width > width || area.p_height > height
        || area.p_x > (width - area.p_width) as f32 || area.p_y > (height - area.p_height) as f32
    {
        return Err("use a nonempty SDL pixel rectangle inside the image with whole coordinates".into());
    }
    let rect = port::rv_SdlRect(
        area.p_x as i64, area.p_y as i64, area.p_width as i64, area.p_height as i64,
    );
    let name = spec.p_format.as_bytes();
    let step = port::rv_sdl_row_bytes(name, area.p_width);
    if pitch != 0 && (pitch < step || pitch > i32::MAX as u64) {
        return Err(format!("expected an SDL row pitch of at least {step} bytes or zero for tight rows"));
    }
    let least = spec.bytes(area.p_width, area.p_height)? as usize;
    if patch.len() < least {
        return Err(format!("expected at least {least} bytes of SDL patch data"));
    }
    if data.is_none() && patch.len() == size && (pitch == 0 || pitch == step) {
        return Ok(patch);
    }
    let mut pixels = match data {
        Some(base) => base.to_vec(),
        None => vec![0; size],
    };
    if !port::rv_sdl_frame_update(&mut pixels, width, height, name, rect, &patch, pitch) {
        return Err("incomplete SDL pixel rows or invalid plane pitch".into());
    }
    Ok(pixels.into())
}

fn convert(
    data: &[u8],
    width: u64,
    height: u64,
    from: &PixelSpec,
    to: &PixelSpec,
) -> Result<Vec<u8>, String> {
    let expected = from.bytes(width, height)?;
    if data.len() as u64 != expected {
        return Err(format!(
            "expected {expected} bytes of tightly packed SDL pixels"
        ));
    }
    let mut result = vec![0; to.bytes(width, height)? as usize];
    // RGB work holds two format records and a transfer curve. Video
    // adds up to two 16-row strips so a whole intermediate never has to fit.
    let scratch = port::rv_sdl_frame_workspace(
        width,
        height,
        from.p_format.as_bytes(),
        from.p_space.as_bytes(),
        to.p_format.as_bytes(),
        to.p_space.as_bytes(),
    );
    if !port::rv_sdl_convert_frame(
        data,
        &mut result,
        width,
        height,
        from.p_format.as_bytes(),
        from.p_space.as_bytes(),
        to.p_format.as_bytes(),
        to.p_space.as_bytes(),
        &mut vec![0; scratch as usize],
        true,
    ) {
        return Err("SDL pixel conversion failed".into());
    }
    Ok(result)
}

pub(super) fn transcode(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    from: PixelSpec,
    to: PixelSpec,
) -> Result<Arc<[u8]>, String> {
    if from.layout()? == to.layout()? && from.bytes(width, height)? == data.len() as u64 {
        return Ok(data);
    }
    let result = convert(&data, width, height, &from, &to)?;
    drop(data);
    Ok(result.into())
}

pub(super) fn encode(source: Image, to: PixelSpec) -> Result<Arc<[u8]>, String> {
    let (width, height, data) = source.rgba_pixels();
    drop(source);
    let from = PixelSpec::image();
    if from.layout()? == to.layout()? {
        to.bytes(width as u64, height as u64)?;
        return Ok(data.into());
    }
    let result = convert(&data, width as u64, height as u64, &from, &to)?;
    drop(data);
    Ok(result.into())
}

pub(super) fn decode(
    data: Arc<[u8]>,
    width: u64,
    height: u64,
    from: PixelSpec,
) -> Result<Image, String> {
    let to = PixelSpec::image();
    if from.layout()? == to.layout()? {
        size(width, height)?;
        return Image::from_rgba(width, height, &data);
    }
    let result = convert(&data, width, height, &from, &to)?;
    drop(data);
    Image::from_rgba(width, height, &result)
}
