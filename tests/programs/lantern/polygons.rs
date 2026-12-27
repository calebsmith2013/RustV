// SPDX-License-Identifier: GPL-3.0-only
//! A per-pixel integer crossing oracle independent of the span generator.
#[path = "../../../build/visual/polygons.rs"]
mod polygons;
use polygons::Point;

fn raster(points: &[Point]) -> Vec<bool> {
    let mut cells = vec![false; 17 * 13];
    polygons::fill(points, 17, 13, |x, y, width| {
        assert!(x >= 0 && width > 0 && x + width <= 17 && (0..13).contains(&y));
        for i in x..x + width {
            let slot = &mut cells[(y * 17 + i) as usize];
            assert!(!*slot, "pixel was filled twice");
            *slot = true;
        }
    })
    .unwrap();
    cells
}

fn crosses(mut a: [i32; 2], mut b: [i32; 2], x: i32, y: i32) -> bool {
    if a[1] > b[1] {
        std::mem::swap(&mut a, &mut b);
    }
    a[1] <= y && y < b[1] && (y - a[1]) * (b[0] - a[0]) > (x - a[0]) * (b[1] - a[1])
}

#[test]
fn winding_clipping_and_shared_edges() {
    let mut seed = 793_u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 24) % 58) as i32 - 12
    };
    for n in (3..=29).chain([64, 127, 128]) {
        for _ in 0..32 {
            let edges: Vec<_> = (0..n).map(|_| [next(), next()]).collect();
            let mut path: Vec<_> = edges.iter().map(|p| p.map(|c| c as f32 * 0.5)).collect();
            let image = raster(&path);
            path.reverse();
            assert_eq!(image, raster(&path));
            for (index, &pixel) in image.iter().enumerate() {
                let x = (index % 17) as i32 * 2 + 1;
                let y = (index / 17) as i32 * 2 + 1;
                let inside = (0..n).fold(false, |inside, i| {
                    inside ^ crosses(edges[i], edges[(i + 1) % n], x, y)
                });
                assert_eq!(pixel, inside, "{path:?} at {x}/2, {y}/2");
            }
        }
    }
}

#[test]
fn shapes_and_limits() {
    for star in [true, false] {
        let max = if star { 64 } else { 128 };
        let shape = |n, radius, angle| polygons::radial([8.0, 6.0], n, radius, angle, star);
        assert_eq!(shape(max, 3.0, 0.0).unwrap().len(), 128);
        let p = shape(5, 6.0, 0.0).unwrap();
        assert_eq!(p[0], [14.0, 6.0]);
        assert!(raster(&p)[6 * 17 + 8]);
        assert!(!raster(&shape(3, 0.0, 0.0).unwrap()).contains(&true));
        for n in [0, 1, 2, max + 1, u64::MAX] {
            assert!(shape(n, 2.0, 0.0).is_err());
        }
        for radius in [-1.0, 4096.5, f32::INFINITY, f32::NAN] {
            assert!(shape(3, radius, 0.0).is_err());
        }
        assert!(shape(3, 2.0, f32::NAN).is_err());
    }
    for bad in [
        vec![],
        vec![[0.0; 2]; 129],
        vec![[1.0, f32::NAN]; 3],
        vec![[16385.0, 0.0]; 3],
    ] {
        assert!(polygons::fill(&bad, 17, 13, |_, _, _| panic!("drew an invalid outline")).is_err());
    }
}
