// SPDX-License-Identifier: GPL-3.0-only
//! Immutable QR symbols with independent text, vector and pixel renderers.
use super::raster;
use image::{DynamicImage, Rgba};
use qrcode::{
    render::{svg, unicode::Dense1x2, Renderer},
    Color, EcLevel, QrCode,
};
use rustv_std::{prelude::TaskFuture, worker, Image, RvList};
use std::sync::Arc;

#[derive(Clone)]
pub struct Code {
    width: usize,
    cells: Arc<[Color]>,
    level: EcLevel,
}

pub fn rv_encode(data: Arc<[u8]>, level: String) -> TaskFuture<Result<Code, String>> {
    Box::pin(worker(move || {
        let level = match level.to_ascii_lowercase().as_str() {
            "low" | "l" => EcLevel::L,
            "medium" | "m" => EcLevel::M,
            "quartile" | "q" => EcLevel::Q,
            "high" | "h" => EcLevel::H,
            _ => return Err(format!("unknown QR error correction level '{level}'")),
        };
        // Even a version 40 symbol at the lowest correction level holds
        // at most 7,089 numeric characters. Reject larger inputs up front.
        if data.len() > 7089 {
            return Err("data too long".into());
        }
        let code = QrCode::with_error_correction_level(&data, level).map_err(|e| e.to_string())?;
        Ok(Code {
            width: code.width(),
            cells: code.into_colors().into(),
            level,
        })
    }))
}

/// Number of modules along one side, excluding the quiet zone.
pub async fn rv_size(code: Code) -> u64 {
    code.width as u64
}

pub async fn rv_version(code: Code) -> u64 {
    ((code.width - 17) / 4) as u64
}

pub async fn rv_level(code: Code) -> String {
    match code.level {
        EcLevel::L => "low",
        EcLevel::M => "medium",
        EcLevel::Q => "quartile",
        EcLevel::H => "high",
    }
    .into()
}

pub async fn rv_dark(code: Code, x: u64, y: u64) -> Option<bool> {
    if x >= code.width as u64 || y >= code.width as u64 {
        return None;
    }
    Some(code.cells[y as usize * code.width + x as usize] == Color::Dark)
}

fn layout(code: &Code, margin: u64, scale: u64) -> Result<(u32, u32), String> {
    let edge = margin
        .checked_mul(2)
        .and_then(|padding| padding.checked_add(code.width as u64))
        .and_then(|modules| modules.checked_mul(scale))
        .ok_or("QR layout too large")?;
    raster::size(edge, edge)?;
    Ok((margin as u32, scale as u32))
}

pub fn rv_image(
    code: Code,
    margin: u64,
    scale: u64,
    invert: bool,
) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let (margin, scale) = layout(&code, margin, scale)?;
        let mut renderer = Renderer::<Rgba<u8>>::new(&code.cells, code.width, margin);
        if invert {
            renderer
                .dark_color(Rgba([255, 255, 255, 255]))
                .light_color(Rgba([0, 0, 0, 255]));
        }
        raster::texture(renderer.module_dimensions(scale, scale).build())
    }))
}

pub fn rv_svg(code: Code, margin: u64, invert: bool) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let (margin, _) = layout(&code, margin, 8)?;
        let (dark, light) = if invert {
            ("white", "black")
        } else {
            ("black", "white")
        };
        Ok(
            Renderer::<svg::Color<'_>>::new(&code.cells, code.width, margin)
                .dark_color(svg::Color(dark))
                .light_color(svg::Color(light))
                .build(),
        )
    }))
}

pub fn rv_unicode(code: Code, margin: u64, invert: bool) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        let (margin, _) = layout(&code, margin, 1)?;
        // Dense terminal mode assumes light ink on a dark background.
        let (dark, light) = if invert {
            (Dense1x2::Dark, Dense1x2::Light)
        } else {
            (Dense1x2::Light, Dense1x2::Dark)
        };
        Ok(Renderer::<Dense1x2>::new(&code.cells, code.width, margin)
            .dark_color(dark)
            .light_color(light)
            .build())
    }))
}

fn scan(source: Image) -> Result<Vec<Vec<u8>>, String> {
    let gray = DynamicImage::ImageRgba8(raster::pixels(source)?).into_luma8();
    if gray.width() < 21 || gray.height() < 21 {
        return Ok(Vec::new());
    }
    let mut scanner = rqrr::PreparedImage::prepare(gray);
    scanner
        .detect_grids()
        .into_iter()
        .map(|grid| {
            let mut bytes = Vec::new();
            grid.decode_to(&mut bytes).map_err(|e| e.to_string())?;
            Ok(bytes)
        })
        .collect()
}

pub fn rv_read_bytes(source: Image) -> TaskFuture<Result<RvList<Arc<[u8]>>, String>> {
    Box::pin(worker(move || {
        Ok(RvList::from_vec(
            scan(source)?.into_iter().map(Arc::from).collect(),
        ))
    }))
}

pub fn rv_read(source: Image) -> TaskFuture<Result<RvList<String>, String>> {
    Box::pin(worker(move || {
        let text = scan(source)?
            .into_iter()
            .map(String::from_utf8)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(RvList::from_vec(text))
    }))
}
