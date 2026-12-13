// SPDX-License-Identifier: GPL-3.0-only
//! Byte-aligned rows for indexed sprites. The port owns bit order, packing,
//! palette lookup and nearest-color selection on every target.
use super::super::raster::size;
use super::{palette_bytes, port, Image, IndexSpec, RvList};

impl IndexSpec {
    pub(super) fn bitmap(&self) -> Result<port::rv_SdlBitmap, String> {
        let low_first = match self.p_order.as_str() {
            "msb" => false,
            "lsb" => true,
            _ => return Err("use msb or lsb for the bit order".into()),
        };
        let bitmap = port::rv_SdlBitmap {
            p_bits: self.p_bits,
            p_low_first: low_first,
            p_leading: 0,
        };
        if port::rv_sdl_index_bytes(1, 1, bitmap) == 0 {
            return Err("use 1, 2, 4 or 8 bits per palette index".into());
        }
        Ok(bitmap)
    }

    pub(super) fn bytes(&self, width: u64, height: u64) -> Result<u64, String> {
        size(width, height)?;
        Ok(port::rv_sdl_index_bytes(width, height, self.bitmap()?))
    }

    fn palette(&self, colors: &[u8]) -> Result<(), String> {
        self.bitmap()?;
        if colors.len() / 4 > 1 << self.p_bits {
            return Err("palette has too many colors for the index depth".into());
        }
        Ok(())
    }
}

pub(super) fn pack(
    data: &[u8],
    width: u64,
    height: u64,
    spec: &IndexSpec,
) -> Result<Vec<u8>, String> {
    let length = spec.bytes(width, height)?;
    if data.len() as u64 != width * height {
        return Err("supply one palette index per pixel".into());
    }
    let mut out = vec![0; length as usize];
    if !port::rv_sdl_pack_indices(data, width, height, spec.bitmap()?, &mut out) {
        return Err("palette index does not fit the selected depth".into());
    }
    Ok(out)
}

fn check_packed(data: &[u8], width: u64, height: u64, spec: &IndexSpec) -> Result<(), String> {
    let expected = spec.bytes(width, height)?;
    if data.len() as u64 != expected {
        return Err(format!(
            "expected {expected} bytes of packed palette indices"
        ));
    }
    Ok(())
}

pub(super) fn unpack(
    data: &[u8],
    width: u64,
    height: u64,
    spec: &IndexSpec,
) -> Result<Vec<u8>, String> {
    check_packed(data, width, height, spec)?;
    let mut out = vec![0; (width * height) as usize];
    if !port::rv_sdl_unpack_indices(data, width, height, spec.bitmap()?, &mut out) {
        return Err("invalid packed palette indices".into());
    }
    Ok(out)
}

pub(super) fn expand(
    data: &[u8],
    width: u64,
    height: u64,
    spec: &IndexSpec,
    colors: &[u8],
) -> Result<Image, String> {
    Image::from_rgba(width, height, &rgba(data, width, height, spec, colors)?)
}

/// Expand straight into a worker sprite without allocating an image handle.
pub fn rgba(
    data: &[u8],
    width: u64,
    height: u64,
    spec: &IndexSpec,
    colors: &[u8],
) -> Result<Vec<u8>, String> {
    if colors.is_empty() || colors.len() % 4 != 0 {
        return Err("supply at least one complete RGBA color".into());
    }
    check_packed(data, width, height, spec)?;
    spec.palette(colors)?;
    let mut rgba = vec![0; (width * height * 4) as usize];
    if !port::rv_sdl_expand_indices(data, width, height, spec.bitmap()?, colors, &mut rgba) {
        return Err("sprite uses a missing palette color".into());
    }
    Ok(rgba)
}

/// Native Lantern sprites store each pixel as an ARGB word.
pub fn argb(
    data: &[u8],
    width: u64,
    height: u64,
    spec: &IndexSpec,
    palette: RvList<u64>,
) -> Result<Vec<u32>, String> {
    let pixels = rgba(data, width, height, spec, &palette_bytes(palette)?)?;
    Ok(pixels
        .chunks_exact(4)
        .map(|p| u32::from_be_bytes([p[3], p[0], p[1], p[2]]))
        .collect())
}

pub(super) fn encode(source: Image, spec: &IndexSpec, colors: &[u8]) -> Result<Vec<u8>, String> {
    spec.palette(colors)?;
    let (w, h, pixels) = source.rgba_pixels();
    size(w as u64, h as u64)?;
    let mut data = vec![0; w * h];
    if !port::rv_sdl_palette_indices(&pixels, colors, &mut data, &mut [0; 2048]) {
        return Err("invalid indexed sprite".into());
    }
    if spec.p_bits == 8 {
        return Ok(data);
    }
    pack(&data, w as u64, h as u64, spec)
}

pub(super) fn quantize(source: Image, colors: &[u8]) -> Result<Image, String> {
    let spec = IndexSpec {
        p_bits: 8,
        p_order: "msb".into(),
    };
    let (width, height) = source.dimensions();
    let packed = encode(source, &spec, colors)?;
    expand(&packed, width as u64, height as u64, &spec, colors)
}
