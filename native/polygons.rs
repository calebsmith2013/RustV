// SPDX-License-Identifier: GPL-3.0-only
//! Shared by the desktop renderer, compiled games and the public playground.
//! Fill at pixel centers with the even-odd rule. A shared edge belongs to
//! one side only, so a fan of triangles cannot leave seams across the fill.

pub(super) type Point = [f32; 2];

pub(super) fn radial(
    [x, y]: Point,
    count: u64,
    radius: f32,
    angle: f32,
    star: bool,
) -> Result<Vec<Point>, String> {
    let n = if star {
        if !(3..=64).contains(&count) {
            return Err("a star needs 3 to 64 tips".into());
        }
        count * 2
    } else {
        if !(3..=128).contains(&count) {
            return Err("a polygon needs 3 to 128 sides".into());
        }
        count
    };
    if !(0.0..=4096.0).contains(&radius) || !angle.is_finite() {
        return Err("shape radius must be within 0..=4096 and the angle must be finite".into());
    }
    let turn = std::f64::consts::TAU;
    let start = f64::from(angle).rem_euclid(turn);
    Ok((0..n)
        .map(|i| {
            let a = start + turn * i as f64 / n as f64;
            let r = if star && i % 2 != 0 {
                radius * 0.45
            } else {
                radius
            };
            [x + a.cos() as f32 * r, y + a.sin() as f32 * r]
        })
        .collect())
}

pub(super) fn fill(
    points: &[Point],
    width: i32,
    height: i32,
    mut paint: impl FnMut(i32, i32, i32),
) -> Result<(), String> {
    if !(3..=128).contains(&points.len()) {
        return Err("a filled outline needs 3 to 128 vertices".into());
    }
    let pixel = |v: f64| (v - 0.5).ceil() as i32;
    let mut top = height;
    let mut bottom = 0;
    for &[x, y] in points {
        if !(x.abs() <= 16384.0 && y.abs() <= 16384.0) {
            return Err("Lantern coordinates must be finite and within ±16384 pixels".into());
        }
        let row = pixel(f64::from(y));
        top = top.min(row);
        bottom = bottom.max(row);
    }
    let mut crossings = [0.0_f64; 128];
    for row in top.max(0)..bottom.min(height) {
        let scan = f64::from(row) + 0.5;
        let mut count = 0;
        let mut previous = points[points.len() - 1];
        for &current in points {
            // Evaluate a shared edge from top to bottom for both windings.
            let [a, b] = if previous[1] < current[1] {
                [previous, current]
            } else {
                [current, previous]
            };
            previous = current;
            if f64::from(a[1]) <= scan && scan < f64::from(b[1]) {
                let [x, y] = a.map(f64::from);
                let [u, v] = b.map(f64::from);
                crossings[count] = x + (scan - y) * (u - x) / (v - y);
                count += 1;
            }
        }
        crossings[..count].sort_unstable_by(f64::total_cmp);
        for pair in crossings[..count].chunks_exact(2) {
            let left = pixel(pair[0]).max(0);
            let right = pixel(pair[1]).min(width);
            if right > left {
                paint(left, row, right - left);
            }
        }
    }
    Ok(())
}
