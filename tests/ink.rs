// SPDX-License-Identifier: GPL-3.0-only
//! The SDL differential tests cover integer rasterization. Here we check
//! the SDK's float rounding, scratch packing, colors and work limits.
use super::{plane, rustv::*};

fn format() -> [u8; 32] {
    let id = if cfg!(target_endian = "little") {
        0x16762004
    } else {
        0x16462004
    };
    let mut fmt = [0; 32];
    assert!(rv_sdl_init_format(&mut fmt, id, rv_sdl_pixel_masks(id)));
    fmt
}

fn point(x: f32, y: f32) -> Vec<u8> {
    [x.to_ne_bytes(), y.to_ne_bytes()].concat()
}

fn rect(x: f32, y: f32, w: u64, h: u64) -> Vec<u8> {
    let mut bytes = point(x, y);
    bytes.extend(w.to_ne_bytes());
    bytes.extend(h.to_ne_bytes());
    bytes
}

#[test]
fn ink_rejects_incomplete_or_over_budget_batches_atomically() {
    let fmt = format();
    let mut data = [0xa5; 4 * 3 * 4 + 7];
    let page = plane(4, 3, 0);
    let p = point(1.0, 2.0);
    let r = rect(-5.0, 0.0, 9, 4);
    let far = point(-16384.0, 2.0);
    let line = [far.clone(), point(16384.0, 2.0)].concat();
    for (kind, mut batch, budget, expected) in [
        (0, vec![], 11, 4),
        (1, p.repeat(4097), 8192, 1),
        (1, p.repeat(2), 1, 4),
        (2, p.clone(), 10, 1),
        (2, [p.clone(), point(0.0, f32::NAN)].concat(), 10, 2),
        (1, [p.clone(), point(f32::INFINITY, 0.0)].concat(), 10, 2),
        (1, [p.clone(), point(-16384.5, 0.0)].concat(), 10, 2),
        (2, line.clone(), 3, 4),
        (3, [r.clone(), rect(0.0, 0.0, 5, u64::MAX)].concat(), 100, 3),
        (3, [r.clone(), rect(0.0, 0.0, 16385, 0)].concat(), 100, 3),
        (3, r.repeat(2), 23, 4),
        (1, vec![0; 9], 10, 1),
        (3, vec![0; 32], 10, 1),
        (4, vec![], 10, 7),
    ] {
        let code = rv_ink_draw(
            &mut data, page, &fmt, &mut batch, kind, 0xff804020, b"blend", budget,
        );
        assert_eq!(code, expected);
        assert_eq!(data, [0xa5; 55]);
    }
    assert_eq!(
        rv_ink_draw(&mut data[..47], page, &fmt, &mut [], 0, 0, b"none", 12),
        7
    );
    assert_eq!(
        rv_ink_draw(&mut data, page, &fmt[..31], &mut [], 0, 0, b"none", 12),
        7
    );
    assert_eq!(
        rv_ink_draw(&mut data, page, &fmt, &mut [], 0, 1 << 32, b"none", 12),
        5
    );
    assert_eq!(
        rv_ink_draw(&mut data, page, &fmt, &mut [], 0, 0, b"none\0", 12),
        6
    );
    assert_eq!(
        rv_ink_draw(
            &mut data,
            page,
            &fmt,
            &mut far.repeat(4096),
            1,
            5,
            b"add",
            0
        ),
        0
    );
    assert_eq!(data, [0xa5; 55]);
    let mut edge = line;
    assert_eq!(
        rv_ink_draw(&mut data, page, &fmt, &mut edge, 2, 0x01020304, b"none", 4),
        0
    );
    assert_eq!(data[..32], [0xa5; 32]);
    assert_eq!(data[32..48], [1, 2, 3, 4].repeat(4));
    assert_eq!(data[48..], [0xa5; 7]);
}

fn mix(pixel: &mut [u8], ink: [u8; 4], mode: &str) {
    let a = u32::from(ink[3]);
    for i in 0..4 {
        let src = u32::from(ink[i]);
        let dst = u32::from(pixel[i]);
        let inv = dst * (255 - a) / 255;
        let out = match mode {
            "none" => src,
            "blend" | "blend-premultiplied" if i == 3 => a + inv,
            _ if i == 3 => dst,
            "blend" => src * a / 255 + inv,
            "add" => src * a / 255 + dst,
            "blend-premultiplied" => src + inv,
            "add-premultiplied" => src + dst,
            "mod" => src * dst / 255,
            "mul" => src * dst / 255 + inv,
            _ => unreachable!(),
        };
        pixel[i] = out.min(255) as u8;
    }
}

#[test]
fn ink_matches_clipped_box_and_dot_sampler() {
    let modes = [
        "none",
        "blend",
        "blend-premultiplied",
        "add",
        "add-premultiplied",
        "mod",
        "mul",
    ];
    let mut seed = 8917u32;
    let mut pick = |n: u32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) % n
    };
    let fmt = format();
    let mut page = [0; 7 * 5 * 4 + 7];
    for b in &mut page {
        *b = pick(256) as u8;
    }
    let mut reference = page;
    for round in 0..4096 {
        let color = std::array::from_fn(|_| pick(256) as u8);
        let mode = modes[round % modes.len()];
        let kind = if round % 2 == 0 { 1 } else { 3 };
        let mut batch = vec![];
        let mut visible = 0;
        for _ in 0..7 {
            let (x, y) = (pick(47) as f32 / 4.0 - 3.0, pick(45) as f32 / 4.0 - 3.0);
            let (w, h) = if kind == 3 {
                let (w, h) = (pick(8), pick(6));
                batch.extend(rect(x, y, w.into(), h.into()));
                (w, h)
            } else {
                batch.extend(point(x, y));
                (1, 1)
            };
            let (left, top) = (x.round() as i32, y.round() as i32);
            for i in 0..35 {
                if (left..left + w as i32).contains(&(i % 7))
                    && (top..top + h as i32).contains(&(i / 7))
                {
                    let offset = i as usize * 4;
                    mix(&mut reference[offset..offset + 4], color, mode);
                    visible += 1;
                }
            }
        }
        let code = rv_ink_draw(
            &mut page,
            plane(7, 5, 0),
            &fmt,
            &mut batch,
            kind,
            u32::from_be_bytes(color).into(),
            mode.as_bytes(),
            visible,
        );
        assert_eq!(code, 0);
        assert_eq!(page, reference, "round {round} mode {mode}");
    }
}
