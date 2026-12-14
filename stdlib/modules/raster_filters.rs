// SPDX-License-Identifier: GPL-3.0-only
// Shared by native programs, the playground and compiled web applications.
// Use the same rounded integer operations on every target.

fn map_rgba(source: Image, change: impl Fn(&mut [u8; 4])) -> Result<Image, String> {
    let mut out = pixels(source)?;
    for p in out.pixels_mut() {
        change(&mut p.0);
    }
    texture(out)
}

fn luma([r, g, b, _]: [u8; 4]) -> u8 {
    ((2126 * u32::from(r) + 7152 * u32::from(g) + 722 * u32::from(b) + 5000) / 10000) as u8
}

pub fn rv_grayscale(source: Image) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        map_rgba(source, |p| {
            let y = luma(*p);
            p[..3].fill(y);
        })
    }))
}

pub fn rv_threshold(source: Image, cutoff: u64) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let cutoff = u8::try_from(cutoff).map_err(|_| "expected a cutoff from 0 to 255")?;
        map_rgba(source, |p| {
            let y = if luma(*p) >= cutoff { 255 } else { 0 };
            p[..3].fill(y);
        })
    }))
}

pub fn rv_tint(source: Image, color: u64) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let tint = u32::try_from(color)
            .map_err(|_| "expected an RGBA color in 0xRRGGBBAA order")?
            .to_be_bytes();
        map_rgba(source, |p| {
            for (channel, factor) in p.iter_mut().zip(tint) {
                *channel = ((u16::from(*channel) * u16::from(factor) + 127) / 255) as u8;
            }
        })
    }))
}

// Sum the premultiplied channels, keeping full precision until the final
// division. With the image size limit each sum fits within 42 bits.
#[derive(Clone, Copy, Default)]
struct ColorSum([u64; 4]);

impl ColorSum {
    fn sample(pixel: image::Rgba<u8>) -> Self {
        let [r, g, b, a] = pixel.0.map(u64::from);
        Self([r * a, g * a, b * a, a])
    }

    fn add(&mut self, other: Self) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a += b;
        }
    }

    fn remove(&mut self, other: Self) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a -= b;
        }
    }

    fn average(self, count: u32) -> image::Rgba<u8> {
        let count = u64::from(count);
        let sum = self.0[3];
        let alpha = ((sum + count / 2) / count) as u8;
        if alpha == 0 {
            return image::Rgba([0; 4]);
        }
        let [r, g, b, _] = self.0.map(|x| ((x + sum / 2) / sum) as u8);
        image::Rgba([r, g, b, alpha])
    }
}

pub fn rv_pixelate(source: Image, block: u64) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        if block == 0 {
            return Err("expected a positive pixel block size".into());
        }
        let mut out = pixels(source)?;
        if block == 1 {
            return texture(out);
        }
        let (width, height) = out.dimensions();
        let block = block.min(EDGE) as u32;
        for top in (0..height).step_by(block as usize) {
            let bottom = height.min(top + block);
            for left in (0..width).step_by(block as usize) {
                let right = width.min(left + block);
                let mut sum = ColorSum::default();
                for y in top..bottom {
                    for x in left..right {
                        sum.add(ColorSum::sample(*out.get_pixel(x, y)));
                    }
                }
                let average = sum.average((right - left) * (bottom - top));
                for y in top..bottom {
                    for x in left..right {
                        out.put_pixel(x, y, average);
                    }
                }
            }
        }
        texture(out)
    }))
}

// Slide a row of column sums across the image. Even a full-image
// radius takes linear work and one accumulator per input column.
fn box_blur(input: &RgbaImage, radius: u32) -> RgbaImage {
    let (width, height) = input.dimensions();
    let mut out = RgbaImage::new(width, height);
    let mut columns = vec![ColorSum::default(); width as usize];
    for row in input.rows().take(radius as usize) {
        for (x, pixel) in row.enumerate() {
            columns[x].add(ColorSum::sample(*pixel));
        }
    }
    for y in 0..height {
        for (x, column) in columns.iter_mut().enumerate() {
            if y > radius {
                column.remove(ColorSum::sample(*input.get_pixel(x as u32, y - radius - 1)));
            }
            if y + radius < height {
                column.add(ColorSum::sample(*input.get_pixel(x as u32, y + radius)));
            }
        }
        let rows = height.min(y + radius + 1) - y.saturating_sub(radius);
        let mut sum = ColorSum::default();
        for column in columns.iter().take(radius as usize) {
            sum.add(*column);
        }
        for x in 0..width {
            if x > radius {
                sum.remove(columns[(x - radius - 1) as usize]);
            }
            if x + radius < width {
                sum.add(columns[(x + radius) as usize]);
            }
            let cols = width.min(x + radius + 1) - x.saturating_sub(radius);
            out.put_pixel(x, y, sum.average(rows * cols));
        }
    }
    out
}

pub fn rv_blur(source: Image, radius: u64) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let input = pixels(source)?;
        if radius == 0 {
            return texture(input);
        }
        texture(box_blur(&input, radius.min(EDGE) as u32))
    }))
}

fn source_over(target: &mut [u8; 4], over: [u8; 4]) {
    if over[3] == 0 {
        return;
    }
    let top = u32::from(over[3]) * 255;
    let bottom = u32::from(target[3]) * (255 - u32::from(over[3]));
    let total = top + bottom;
    for i in 0..3 {
        let mixed = u32::from(over[i]) * top + u32::from(target[i]) * bottom;
        target[i] = ((mixed + total / 2) / total) as u8;
    }
    target[3] = ((total + 127) / 255) as u8;
}

pub fn rv_overlay(base: Image, layer: Image, x: i64, y: i64) -> TaskFuture<Result<Image, String>> {
    Box::pin(worker(move || {
        let mut out = pixels(base)?;
        let layer = pixels(layer)?;
        // Clip before subtracting offsets, including i64::MIN.
        let right = x
            .saturating_add(i64::from(layer.width()))
            .min(i64::from(out.width()));
        let bottom = y
            .saturating_add(i64::from(layer.height()))
            .min(i64::from(out.height()));
        for row in y.max(0)..bottom {
            for col in x.max(0)..right {
                let pixel = layer.get_pixel((col - x) as u32, (row - y) as u32);
                source_over(&mut out.get_pixel_mut(col as u32, row as u32).0, pixel.0);
            }
        }
        texture(out)
    }))
}
