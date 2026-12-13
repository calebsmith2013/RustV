// SPDX-License-Identifier: GPL-3.0-only
//! Proportional text on a Lantern frame. A font is an immutable, shared face.
use super::{color, coordinate, dimensions, rv_Frame, rv_Vec2, RvList};
use lantern_engine::{TextClip, TrueTypeFont};
use std::sync::Arc;

#[derive(Clone)]
pub struct rv_Font(Arc<TrueTypeFont>);

pub async fn rv_font(bytes: Arc<[u8]>) -> Result<rv_Font, String> {
    if bytes.is_empty() || bytes.len() > 32 * 1024 * 1024 {
        return Err("Lantern needs a nonempty font up to 32 MiB".into());
    }
    rustv_std::worker(move || TrueTypeFont::from_bytes(bytes).map(|face| rv_Font(Arc::new(face))))
        .await
}

pub async fn rv_font_stack_supported() -> bool {
    cfg!(lantern_font_stack)
}

pub async fn rv_font_stack(faces: RvList<Arc<[u8]>>) -> Result<rv_Font, String> {
    if faces.len() == 1 {
        return rv_font(faces.element(0)).await;
    }
    if !(2..=8).contains(&faces.len()) {
        return Err("Lantern requires one to eight faces per font stack".into());
    }
    let mut budget = 64 * 1024 * 1024;
    for file in faces.elements() {
        if file.is_empty() || file.len() > 32 * 1024 * 1024 || file.len() > budget {
            return Err("Lantern needs nonempty fonts up to 32 MiB each and 64 MiB total".into());
        }
        budget -= file.len();
    }
    #[cfg(lantern_font_stack)]
    return rustv_std::worker(move || {
        TrueTypeFont::from_faces(faces.elements()).map(|face| rv_Font(Arc::new(face)))
    })
    .await;
    #[cfg(not(lantern_font_stack))]
    Err("this LanternEngine revision supports only a single font face".into())
}

fn check_text(px: f32, value: &str) -> Result<(), String> {
    if !(1.0..=256.0).contains(&px) || value.len() > 65536 {
        return Err("Lantern requires a font size of 1..=256 and at most 65536 text bytes".into());
    }
    Ok(())
}

pub async fn rv_font_measure(font: rv_Font, px: f32, value: String) -> Result<rv_Vec2, String> {
    check_text(px, &value)?;
    let metrics = font.0.measure(&value, px);
    Ok(rv_Vec2 {
        p_x: metrics.width as f32,
        p_y: metrics.height as f32,
    })
}

pub async fn rv_font_draw(
    frame: rv_Frame,
    font: rv_Font,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    px: f32,
    value: String,
    rgb: u64,
) -> Result<(), String> {
    check_text(px, &value)?;
    let (x, y) = (coordinate(x)?, coordinate(y)?);
    let (width, height) = dimensions(width, height)?;
    font.0.draw_clipped(
        &mut frame.lock(),
        (x, y),
        &value,
        px,
        color(rgb),
        TextClip::new(x, y, width as i32, height as i32),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::check_text;

    #[test]
    fn bounded_font_inputs() {
        for px in [f32::NAN, 0.0, f32::INFINITY, 256.1] {
            assert!(check_text(px, "a").is_err());
        }
        assert!(check_text(13.5, &"é".repeat(32_768)).is_ok());
        assert!(check_text(14.0, &"é".repeat(32_769)).is_err());
    }
}
