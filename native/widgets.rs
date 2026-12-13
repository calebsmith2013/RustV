// SPDX-License-Identifier: GPL-3.0-only
//! Desktop presentation settings and rounded controls shared by RustV tools.
use super::{color, coordinate, dimensions, rv_Frame, rv_Window};
use lantern_engine::{FrameBlend, RoundedShadow};
use std::sync::Arc;

fn opacity(value: u64) -> Result<u8, String> {
    u8::try_from(value).map_err(|_| "Lantern alpha exceeds 255".into())
}

pub async fn rv_blend_rounded_rect(
    frame: rv_Frame,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    radius: u64,
    rgb: u64,
    alpha: u64,
) -> Result<(), String> {
    let (w, h) = dimensions(width, height)?;
    let radius = radius.min(width.min(height) / 2) as i32;
    frame.lock().blend_rounded_rect(
        coordinate(x)?,
        coordinate(y)?,
        w as i32,
        h as i32,
        radius,
        FrameBlend::new(color(rgb), opacity(alpha)?),
    );
    Ok(())
}

pub async fn rv_rounded_outline(
    frame: rv_Frame,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    radius: u64,
    rgb: u64,
) -> Result<(), String> {
    let (w, h) = dimensions(width, height)?;
    let radius = radius.min(width.min(height) / 2) as i32;
    frame.lock().rounded_rect_outline(
        coordinate(x)?,
        coordinate(y)?,
        w as i32,
        h as i32,
        radius,
        color(rgb),
    );
    Ok(())
}

pub async fn rv_rounded_shadow(
    frame: rv_Frame,
    x: f32,
    y: f32,
    width: u64,
    height: u64,
    radius: u64,
    spread: u64,
    rgb: u64,
    alpha: u64,
) -> Result<(), String> {
    let (w, h) = dimensions(width, height)?;
    let radius = radius.min(width.min(height) / 2) as i32;
    if spread > 16 {
        return Err("Lantern shadow spread exceeds 16 pixels".into());
    }
    let shadow = RoundedShadow::new(radius, spread as i32, color(rgb), opacity(alpha)?);
    frame
        .lock()
        .rounded_rect_shadow(coordinate(x)?, coordinate(y)?, w as i32, h as i32, shadow);
    Ok(())
}

pub async fn rv_with_icon(
    window: rv_Window,
    width: u64,
    height: u64,
    rgba: Arc<[u8]>,
) -> Result<rv_Window, String> {
    if !(1..=1024).contains(&width)
        || !(1..=1024).contains(&height)
        || rgba.len() as u64 != width * height * 4
    {
        return Err(
            "Lantern window icons need four RGBA bytes per pixel and sides of 1..=1024".into(),
        );
    }
    let mut window = window;
    window.icon = Some((width as u32, height as u32, rgba));
    Ok(window)
}

pub(super) fn check(window: &rv_Window) -> Result<(), String> {
    for (width, height, name) in [
        (
            window.p_min_width,
            window.p_min_height,
            "minimum window size",
        ),
        (window.p_drag_width, window.p_drag_height, "drag region"),
    ] {
        if width == 0 && height == 0 {
            continue;
        }
        if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
            return Err(format!("Lantern {name} needs two sides of 1..=8192 pixels"));
        }
    }
    if window.p_resize_border > 64 || (window.p_resize_border != 0 && window.p_drag_width == 0) {
        return Err("Lantern resize borders require a drag region and at most 64 pixels".into());
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn configure(engine: &mut super::Engine, window: &rv_Window) -> Result<(), String> {
    if window.p_min_width != 0 {
        engine.set_minimum_window_extent(window.p_min_width as u32, window.p_min_height as u32)?;
    }
    #[cfg(not(target_os = "emscripten"))]
    if window.p_drag_width != 0 {
        engine.set_window_drag_region(
            0,
            0,
            window.p_drag_width as u32,
            window.p_drag_height as u32,
            window.p_resize_border as u32,
        )?;
    }
    #[cfg(not(target_os = "emscripten"))]
    if let Some((w, h, pixels)) = &window.icon {
        if let Err(reason) = engine.set_window_icon_rgba(*w, *h, pixels) {
            eprintln!("Lantern kept the desktop icon: {reason}");
        }
    }
    Ok(())
}

// Keep the same shared Frame handle across a resize, including callbacks
// that retained it. Minimized windows can report zero for either extent.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn resize(
    frame: &rv_Frame,
    logical: (u32, u32),
    drawable: (u32, u32),
) -> Result<bool, String> {
    if [logical.0, logical.1, drawable.0, drawable.1].contains(&0) {
        return Ok(false);
    }
    let pixels = dimensions(drawable.0.into(), drawable.1.into())?;
    let logical = dimensions(logical.0.into(), logical.1.into())?;
    let mut page = frame.lock();
    if (page.width(), page.height()) != pixels {
        *page = super::Frame::new(pixels.0, pixels.1);
    } else if page.logical_extent() == logical {
        return Ok(false);
    }
    page.set_logical_extent(logical.0, logical.1);
    Ok(true)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{rv_frame, rv_height, rv_pixel, rv_set, rv_width, rv_window};

    #[test]
    fn resizing_preserves_handle_and_uses_logical_input_coordinates() {
        rustv_std::block_on(async {
            let frame = rv_frame(4, 3).await.unwrap();
            let retained = frame.clone();
            assert!(resize(&frame, (5, 4), (7, 6)).unwrap());
            assert_eq!(
                (
                    rv_width(retained.clone()).await,
                    rv_height(retained.clone()).await
                ),
                (5, 4)
            );
            rv_set(frame.clone(), 4.0, 3.0, 0xaabbcc).await.unwrap();
            assert_eq!(rv_pixel(retained.clone(), 4, 3).await, Some(0xaabbccff));
            assert!(rv_pixel(retained.clone(), 5, 3).await.is_none());
            assert!(!resize(&frame, (5, 4), (7, 6)).unwrap());
            assert!(!resize(&frame, (0, 0), (0, 0)).unwrap());
            assert!(resize(&frame, (4, 3), (0xffffffff, 6)).is_err());
            assert_eq!(rv_pixel(retained, 4, 3).await, Some(0xaabbccff));
        });
    }

    #[test]
    fn validates_icons_and_hit_test_rectangles() {
        rustv_std::block_on(async {
            let mut window = rv_window("desktop".into(), 420, 640).await;
            assert!(check(&window).is_ok());
            window.p_drag_width = 220;
            assert!(check(&window).is_err());
            window.p_drag_height = 56;
            window.p_resize_border = 7;
            assert!(check(&window).is_ok());
            assert!(rv_with_icon(window.clone(), 1, 1, Arc::from([0u8; 4]))
                .await
                .is_ok());
            assert!(rv_with_icon(window, 1024, u64::MAX, Arc::from([0u8; 4]))
                .await
                .is_err());
        });
    }
}
