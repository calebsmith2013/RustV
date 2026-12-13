// SPDX-License-Identifier: GPL-3.0-only
//! Compare packed ARGB, split RGB/alpha and the worker's packed RGBA
//! tiles to an independent sampler that visits the entire destination.
#![forbid(unsafe_code)]
use rustv_modules::sdl::{
    stamp::{argb, Region},
    Rect,
};
use rustv_std::Image;

fn rect(x: f32, y: f32, w: usize, h: usize) -> Rect {
    Rect {
        p_x: x,
        p_y: y,
        p_width: w as u64,
        p_height: h as u64,
    }
}

fn reference(out: &mut [u8], src: &[u8], tint: [u8; 4], mode: &str) {
    let value = |i: usize| src[i] as u32 * tint[i] as u32 / 255;
    let a = value(3);
    for (i, lane) in out.iter_mut().take(3).enumerate() {
        let old = *lane as u32;
        let left = old * (255 - a) / 255;
        let ink = value(i);
        *lane = match mode {
            "none" => ink,
            "blend" => left + ink * a / 255,
            "blend-premultiplied" => left + ink,
            "add" => old + ink * a / 255,
            "add-premultiplied" => old + ink,
            "mul" => (ink * old + (255 - a) * old) / 255,
            "mod" => ink * old / 255,
            _ => unreachable!(),
        }
        .min(255) as u8;
    }
    if mode == "none" {
        out[3] = a as u8;
    } else if mode.starts_with("blend") {
        out[3] = (a + out[3] as u32 * (255 - a) / 255) as u8;
    }
}

#[test]
fn clipped_sheet_tiles_match_full_canvas_sampling() {
    let mut seed = 0x67d12917u32;
    let mut draw = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as usize % n
    };
    let modes = [
        "none",
        "blend",
        "blend-premultiplied",
        "add",
        "add-premultiplied",
        "mod",
        "mul",
    ];
    for test in 0..(2048 * modes.len()) {
        let mode = modes[test % modes.len()];
        let (w, h) = (1 + draw(21), 1 + draw(15));
        let (sw, sh) = (1 + draw(19), 1 + draw(23));
        let (sx, sy) = (draw(sw), draw(sh));
        let (cw, ch) = (1 + draw(sw - sx), 1 + draw(sh - sy));
        let crop = rect(sx as f32, sy as f32, cw, ch);
        let (tw, th) = (1 + draw(33), 1 + draw(29));
        let x = draw(w * 2 + tw * 2 + 4) as f32 * 0.5 - tw as f32;
        let y = draw(h * 2 + th * 2 + 4) as f32 * 0.5 - th as f32;
        let target = rect(x, y, tw, th);
        let mut bytes = |n| (0..n).map(|_| draw(256) as u8).collect::<Vec<_>>();
        let tint = if test % 3 == 0 {
            [255; 4]
        } else {
            bytes(4).try_into().unwrap()
        };
        let tint_word = u32::from_be_bytes(tint) as u64;
        let source = bytes(sw * sh * 4);
        let image = Image::from_rgba(sw as u64, sh as u64, &source).unwrap();
        let original = bytes(w * h * 4);
        let canvas = Image::from_rgba(w as u64, h as u64, &original).unwrap();
        let mut expected = original.clone();
        let mut count = 0;
        let nearest = |p: usize, extent: usize, dst: usize| {
            let step = extent * 65536 / dst;
            (p * step + step / 2) / 65536
        };
        for (i, pixel) in expected.chunks_exact_mut(4).enumerate() {
            let dx = (i % w) as i32 - x.round() as i32;
            let dy = (i / w) as i32 - y.round() as i32;
            if !(0..tw as i32).contains(&dx) || !(0..th as i32).contains(&dy) {
                continue;
            }
            let ix = sx + nearest(dx as usize, cw, tw);
            let iy = sy + nearest(dy as usize, ch, th);
            reference(pixel, &source[(iy * sw + ix) * 4..], tint, mode);
            count += 1;
        }
        let mut copy = canvas.clone();
        let plan = Region::new((sw, sh), (w, h), crop, target, tint_word, mode).unwrap();
        assert_eq!(plan.is_some(), count != 0);
        if let Some(plan) = plan {
            let [from, to] = plan.rects();
            assert_eq!(from, [sx, sy, cw, ch]);
            assert_eq!(to[2] * to[3], count);
            let mut dest = copy.rgba_region(to).unwrap();
            plan.paint(&image.rgba_region(from).unwrap(), &mut dest)
                .unwrap();
            copy = copy.with_rgba_region(to, &dest).unwrap();
        }
        assert_eq!(copy.rgba_pixels().2, expected, "RGBA case {test}, {mode}");
        assert_eq!(canvas.rgba_pixels().2, original);
        let mut frame = canvas.argb_pixels().2;
        let tile = argb(
            (&image.argb_pixels().2, sw, sh),
            (&frame, w, h),
            crop,
            target,
            tint_word,
            mode,
        )
        .unwrap();
        assert_eq!(tile.is_some(), count != 0);
        if let Some(tile) = tile {
            for (row, data) in tile.pixels.chunks_exact(tile.width).enumerate() {
                let first = (row + tile.y as usize) * w + tile.x as usize;
                frame[first..first + tile.width].copy_from_slice(data);
            }
        }
        let bytes: Vec<_> = frame
            .iter()
            .flat_map(|p| p.rotate_left(8).to_be_bytes())
            .collect();
        assert_eq!(bytes, expected, "ARGB case {test}, {mode}");
    }
}

#[test]
fn reject_invalid_crops_and_partial_rows_before_writing() {
    let full = rect(0.0, 0.0, 4, 3);
    let region = |src, dst, ink, op| Region::new((4, 3), (4, 3), src, dst, ink, op);
    for invalid in [
        rect(0.0, 0.0, 0, 1),
        rect(0.0, 0.0, 4, 0),
        rect(-16384.5, 0.0, 1, 1),
        rect(0.0, f32::NAN, 1, 1),
        rect(f32::INFINITY, 0.0, 1, 1),
        rect(0.0, 0.0, usize::MAX, 1),
    ] {
        assert!(region(invalid, full, 0, "blend").is_err());
        assert!(region(full, invalid, 0, "blend").is_err());
    }
    for outside in [
        rect(-0.5, 0.0, 3, 1),
        rect(0.0, 2.5, 1, 1),
        rect(1.0, 1.0, 4, 3),
    ] {
        assert!(region(outside, full, 0, "blend").is_err());
    }
    let hidden = rect(30.0, -9.0, 1, 1);
    assert!(region(full, hidden, 0, "none").unwrap().is_none());
    assert!(region(full, hidden, 1 << 32, "none").is_err());
    assert!(region(full, hidden, 0, "unknown").is_err());
    assert!(Region::new((0, 0), (4, 3), full, full, 0, "none").is_err());
    assert!(Region::new((4, 3), (16384, 16384), full, full, 0, "none").is_err());
    let plan = region(full, full, 0, "none").unwrap().unwrap();
    let mut canvas = [0x56; 48];
    for (src, dst) in [(47, 48), (49, 48), (48, 47), (0, 0)] {
        assert!(plan.paint(&[0; 49][..src], &mut canvas[..dst]).is_err());
        assert_eq!(canvas, [0x56; 48]);
    }
    assert!(argb((&[0; 11], 4, 3), (&[0; 12], 4, 3), full, full, 0, "none").is_err());
    let image = Image::from_rgba(4, 3, &canvas).unwrap();
    for bad in [
        [0, 0, 0, 1],
        [1, 0, 4, 3],
        [usize::MAX, 0, 3, 1],
        [0, 1, 2, usize::MAX],
    ] {
        assert!(image.rgba_region(bad).is_err());
        assert!(image.clone().with_rgba_region(bad, &[]).is_err());
    }
    assert!(image
        .clone()
        .with_rgba_region([0, 0, 2, 2], &[0; 15])
        .is_err());
    assert_eq!(image.rgba_pixels().2, canvas);
}
