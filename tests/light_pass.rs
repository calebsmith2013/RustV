// SPDX-License-Identifier: GPL-3.0-only
//! Exercise the RustV slice implementation without an engine or a window.
include!("../build/light_pass.rs");

fn lamp(x: f32, y: f32, radius: f32, color: u32, strength: f32) -> Vec<u8> {
    [
        x.to_bits(),
        y.to_bits(),
        radius.to_bits(),
        color,
        strength.to_bits(),
    ]
    .into_iter()
    .flat_map(u32::to_ne_bytes)
    .collect()
}

#[test]
fn clipped_circle_at_multiple_pixel_densities() {
    // Use a separate f64 calculation with no row culling. The light also
    // illuminates the frame when its center is just outside the image.
    for (w, h) in [(31, 19), (62, 38), (47, 32), (16, 10), (1, 1)] {
        for (x, y, radius) in [
            (-1.0, 0.25, 5.75),
            (9.5, 7.0, 12.0),
            (30.0, 18.0, 0.125),
            (31.0, 21.0, 10.0),
            (20.0, 4.0, 3.1),
            (400.0, 0.0, 2.0),
        ] {
            let lamps = lamp(x, y, radius, 0xff8000, 0.75);
            let mut samples = vec![0x80ffffff; (w * h) as usize];
            let mut row = vec![0; 3 * w as usize];
            let cost = rustv::rv_illuminate(
                &mut samples,
                w,
                h,
                31,
                19,
                &lamps,
                &mut row,
                0x001020,
                false,
            );
            assert!((w * h..=2 * w * h).contains(&cost));
            for (i, pixel) in samples.into_iter().enumerate() {
                let px = (i as u64 % w) as f64;
                let py = (i as u64 / w) as f64;
                let dx = (px + 0.5) * 31.0 / w as f64 - 0.5 - f64::from(x);
                let dy = (py + 0.5) * 19.0 / h as f64 - 0.5 - f64::from(y);
                let d = dx.hypot(dy) / f64::from(radius);
                let t = (1.0 - d * d).max(0.0).powi(2) * 0.75;
                let [a, r, g, b] = pixel.to_be_bytes();
                assert_eq!((a, b), (128, 32));
                assert!(r.abs_diff((t * 255.0).round() as u8) <= 1, "{w}x{h} {i}");
                assert!(
                    g.abs_diff((16.0 + t * 128.0).round() as u8) <= 1,
                    "{w}x{h} {i}"
                );
            }
        }
    }
}

#[test]
fn invalid_inputs_are_atomic() {
    let mut pixels = [0x80ff6688, 0x00553322];
    let original = pixels;
    let good = lamp(0.0, 0.0, 1.0, 0xffffff, 1.0);
    for bad in [
        vec![0; 19],
        good.repeat(64),
        lamp(f32::NAN, 0.0, 10.0, 0, 1.0),
        lamp(0.0, 0.0, 0.0, 0, 1.0),
        lamp(0.0, 0.0, 1.0, 0xff000000, 1.0),
        lamp(0.0, 0.0, 1.0, 0, f32::INFINITY),
        lamp(0.0, 0.0, 1.0, 0, -1.0),
    ] {
        let lights = [good.clone(), bad].concat();
        assert_eq!(
            rustv::rv_illuminate(&mut pixels, 2, 1, 2, 1, &lights, &mut [0; 6], 0, false),
            0
        );
        assert_eq!(pixels, original);
    }
    assert_eq!(
        rustv::rv_illuminate(&mut pixels, 2, 1, 2, 1, &good, &mut [0; 5], 0, false),
        0
    );
    assert_eq!(
        rustv::rv_illuminate(&mut pixels, 1, 1, 1, 1, &good, &mut [0; 6], 0, false),
        0
    );
    assert!(!rustv::rv_grade(&mut pixels, 2, 1, 1, 1.0, f32::NAN, 0.0));
    assert!(!rustv::rv_grade(&mut pixels, 2, 1, 1, 1.0, 0.0, 1.01));
    assert!(!rustv::rv_grade(&mut pixels, 0, 1, 1, 1.0, 0.0, 0.0));
    assert_eq!(pixels, original);
}

#[test]
fn colors_saturate_without_changing_alpha() {
    let blue = lamp(0.0, 0.0, 1.0, 0x0000ff, 4.0);
    let red = lamp(0.0, 0.0, 1.0, 0xff0000, 4.0);
    let both = [blue.clone(), red.clone()].concat().repeat(32);
    let other = [red, blue].concat().repeat(32);
    for glow in [true, false] {
        for lights in [&both, &other] {
            let mut pixels = [0x8a203040];
            let work = rustv::rv_illuminate(&mut pixels, 1, 1, 1, 1, lights, &mut [0; 3], 0, glow);
            assert_eq!(work, 65);
            assert_eq!(pixels[0], if glow { 0x8aff30ff } else { 0x8aff00ff });
        }
    }
}

#[test]
fn grade_preserves_texels_and_uses_logical_scanlines() {
    let mut pixels = [0x80ff0000; 16];
    assert!(rustv::rv_grade(&mut pixels, 4, 4, 2, 1.0, 0.0, 0.0));
    assert_eq!(pixels, [0x80ff0000; 16]);
    assert!(rustv::rv_grade(&mut pixels, 4, 4, 2, 0.0, 0.0, 1.0));
    assert_eq!(pixels[..8], [0x80363636; 8]);
    assert_eq!(pixels[8..], [0x80000000; 8]);
    let mut paper = [0xffffffff; 9];
    assert!(rustv::rv_grade(&mut paper, 3, 3, 3, 1.0, 1.0, 0.0));
    assert_eq!(paper[0], 0xff000000);
    assert_eq!(paper[4], 0xffffffff);
    assert_eq!(paper[8], paper[0]);
}
