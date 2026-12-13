// SPDX-License-Identifier: GPL-3.0-only
//! Compare the RustV slice renderer to independent pixel samplers. No
//! engine, graphics drivers or Rust dependencies are needed.
#![forbid(unsafe_code)]

include!("../build/sdl_slices.rs");
use rustv::{rv_SdlPlane as Plane, rv_mesh_paint as paint, rv_mesh_plan as plan};
mod ink;
mod pixels;

fn plane(width: usize, height: usize, padding: usize) -> Plane {
    Plane {
        p_width: width as u64,
        p_height: height as u64,
        p_pitch: (4 * width + padding) as u64,
    }
}

fn vertex(points: &mut Vec<u8>, x: i32, y: i32, u: f32, v: f32, tint: [u8; 4]) {
    for value in [x as f32, y as f32, u, v] {
        points.extend(value.to_ne_bytes());
    }
    points.extend((u32::from_be_bytes(tint) as u64).to_ne_bytes());
}

fn over(pixel: &mut [u8], source: &[u8], tint: [u8; 4]) {
    let color = |i: usize| source[i] as u32 * tint[i] as u32 / 255;
    let a = color(3);
    if a == 0 {
        return;
    }
    let old = pixel[3] as u32;
    let weight = old * (255 - a);
    let total = a * 255 + weight;
    for i in 0..3 {
        let (s, d) = (color(i), pixel[i] as u32);
        pixel[i] = if old == 255 {
            (d as f32 + (s as f32 - d as f32) * (a as f32 / 255.0)) as u8
        } else {
            ((s * a * 255 + d * weight + total / 2) / total) as u8
        };
    }
    pixel[3] = ((total + 127) / 255) as u8;
}

#[test]
fn clipped_quads() {
    let mut seed = 13937u32;
    let mut pick = |n: i32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 8) % n as u32) as i32
    };
    let mut tex = [0; 5 * 23];
    for byte in &mut tex {
        *byte = pick(256) as u8;
    }
    let src = plane(5, 5, 3);
    let dst = plane(23, 17, 5);
    for id in 0..4096 {
        let (x, y, w, h) = (pick(47) - 20, pick(35) - 15, pick(34) + 1, pick(24) + 1);
        let (left, top) = (pick(6), pick(5));
        // Vary the tint across columns so its exact value is independent
        // of the diagonal. Each interpolated value is rounded down.
        let mut tint = || std::array::from_fn(|_| pick(256) as u8);
        let (a, b) = match id % 4 {
            0 => ([255; 4], [255; 4]),
            1 => {
                let c = tint();
                (c, c)
            }
            2 => ([51, 51, 51, 255], [254, 254, 254, 255]),
            _ => (tint(), tint()),
        };
        let mut v = Vec::new();
        vertex(&mut v, x, y, 0., 0., a);
        vertex(&mut v, x + w, y, 1., 0., b);
        vertex(&mut v, x + w, y + h, 1., 1., b);
        vertex(&mut v, x, y + h, 0., 1., a);
        let mut expected = [0x5a; 17 * 97 + 15];
        for pixel in expected.chunks_exact_mut(4) {
            pixel[3] = [0, 255, pick(256) as u8][(id / 4) % 3];
        }
        let actual = expected;
        for j in 0..17 {
            for i in 0..23 {
                let (dx, dy) = (i + left - x, j + top - y);
                if dx < 0 || dy < 0 || dx >= w || dy >= h {
                    continue;
                }
                let (rx, ry) = (2 * dx + 1, 2 * dy + 1);
                let color = std::array::from_fn(|k| {
                    ((a[k] as i32 * (2 * w - rx) + b[k] as i32 * rx) / (2 * w)) as u8
                });
                let s = ((ry * 5 / (2 * h)) * 23 + (rx * 5 / (2 * w)) * 4) as usize;
                let d = (97 * j + 4 * i) as usize;
                over(&mut expected[d..], &tex[s..], color);
            }
        }
        for order in [
            [0, 1, 2, 0, 2, 3],
            [3, 2, 0, 2, 1, 0],
            [0, 1, 3, 1, 2, 3],
            [3, 1, 0, 3, 2, 1],
        ] {
            let indices: Vec<_> = order.into_iter().flat_map(u64::to_ne_bytes).collect();
            let mut result = actual;
            assert!(paint(
                &v,
                &indices,
                &tex,
                src,
                &mut result,
                dst,
                left as u64,
                top as u64,
                9999
            ));
            if let Some(k) = result.iter().zip(expected).position(|(&r, e)| r != e) {
                panic!(
                    "quad {id}, {order:?}, byte {k}, got {}, expected {}",
                    result[k], expected[k]
                );
            }
        }
    }
}

#[test]
fn late_errors_leave_the_target_intact() {
    let mut v = Vec::new();
    vertex(&mut v, 0, 0, 0., 0., [255; 4]);
    vertex(&mut v, 8, 0, 1., 0., [255; 4]);
    vertex(&mut v, 0, 8, 0., 1., [255; 4]);
    let mut out = [0u8; 256];
    let mut order: Vec<_> = [0, 1, 2, 2, 1, 0]
        .into_iter()
        .flat_map(u64::to_ne_bytes)
        .collect();
    assert_eq!(plan(&v, &order, 8, 8, 128).p_work, 128);
    let dest = plane(8, 8, 0);
    let source = plane(1, 1, 0);
    for (limit, size, error) in [(127, 256, 6), (128, 255, 0), (128, 256, 5)] {
        if error == 5 {
            order[40..].copy_from_slice(&u64::MAX.to_ne_bytes());
        }
        assert_eq!(plan(&v, &order, 8, 8, limit).p_error, error);
        assert!(!paint(
            &v,
            &order,
            &[255; 4],
            source,
            &mut out[..size],
            dest,
            0,
            0,
            limit
        ));
        assert_eq!(out, [0; 256]);
    }
}
