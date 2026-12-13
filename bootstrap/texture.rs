use std::io::Read;

#[derive(Clone)]
pub struct Image {
    width: usize,
    height: usize,
    rgb: Arc<[u8]>,
    alpha: Arc<[u8]>,
}

impl Image {
    pub fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    fn check_region(&self, [x, y, w, h]: [usize; 4]) -> Result<(), String> {
        if w == 0 || h == 0 || x > self.width || y > self.height
            || w > self.width - x || h > self.height - y
        {
            return Err("image region outside the image".into());
        }
        Ok(())
    }

    /// Gather only the requested rows of a sprite sheet. The returned
    /// region is tightly packed even if the source is much wider.
    pub fn rgba_region(&self, rect: [usize; 4]) -> Result<Vec<u8>, String> {
        self.check_region(rect)?;
        let [x, y, w, h] = rect;
        let mut bytes = Vec::with_capacity(4 * w * h);
        for row in y..y + h {
            let first = row * self.width + x;
            for i in first..first + w {
                bytes.extend_from_slice(&self.rgb[i * 3..i * 3 + 3]);
                bytes.push(self.alpha.get(i).copied().unwrap_or(255));
            }
        }
        Ok(bytes)
    }

    /// Copy on write keeps earlier frames and the original sheet intact.
    pub fn with_rgba_region(mut self, rect: [usize; 4], data: &[u8]) -> Result<Self, String> {
        self.check_region(rect)?;
        let [x, y, w, h] = rect;
        if data.len() != 4 * w * h {
            return Err("expected four bytes per RGBA pixel".into());
        }
        let rgb = Arc::make_mut(&mut self.rgb);
        if self.alpha.is_empty() && data.chunks_exact(4).any(|p| p[3] != 255) {
            self.alpha = vec![255; self.width * self.height].into();
        }
        let alpha = Arc::make_mut(&mut self.alpha);
        for (row, scan) in data.chunks_exact(4 * w).enumerate() {
            let first = (row + y) * self.width + x;
            for (i, pixel) in scan.chunks_exact(4).enumerate() {
                let index = first + i;
                rgb[index * 3..index * 3 + 3].copy_from_slice(&pixel[..3]);
                if !alpha.is_empty() {
                    alpha[index] = pixel[3];
                }
            }
        }
        Ok(self)
    }

    /// Check both dimensions before multiplying or allocating.
    pub fn rgba_count(width: u64, height: u64) -> Result<usize, String> {
        if !(1..=16384).contains(&width)
            || !(1..=16384).contains(&height)
            || width * height > 64 * 1024 * 1024
        {
            return Err("invalid RGBA image dimensions".into());
        }
        Ok((width * height) as usize)
    }

    /// The standard texture format stores alpha separately. Keep the conversion
    /// in one place for importers and native renderers.
    pub fn from_rgba(width: u64, height: u64, data: &[u8]) -> Result<Self, String> {
        let count = Self::rgba_count(width, height)?;
        if data.len() != count * 4 {
            return Err("expected four bytes per RGBA pixel".into());
        }
        let mut rgb = Vec::with_capacity(count * 3);
        let mut alpha = Vec::with_capacity(count);
        for pixel in data.chunks_exact(4) {
            rgb.extend_from_slice(&pixel[..3]);
            alpha.push(pixel[3]);
        }
        Ok(Self {
            width: width as usize,
            height: height as usize,
            rgb: rgb.into(),
            alpha: alpha.into(),
        })
    }

    pub fn argb_pixels(&self) -> (usize, usize, Vec<u32>) {
        let pixels = self.rgb.chunks_exact(3).enumerate().map(|(i, rgb)| {
            u32::from_be_bytes([
                self.alpha.get(i).copied().unwrap_or(255), rgb[0], rgb[1], rgb[2],
            ])
        }).collect();
        (self.width, self.height, pixels)
    }

    pub fn rgba_pixels(&self) -> (usize, usize, Vec<u8>) {
        let mut bytes = Vec::with_capacity(self.width * self.height * 4);
        for (i, rgb) in self.rgb.chunks_exact(3).enumerate() {
            bytes.extend_from_slice(rgb);
            bytes.push(self.alpha.get(i).copied().unwrap_or(255));
        }
        (self.width, self.height, bytes)
    }
}

pub async fn rv_image_rgba(width: u64, height: u64, data: Arc<[u8]>) -> Result<Image, String> {
    worker(move || Image::from_rgba(width, height, &data)).await
}

// The inverse of image_pixel. Keep untrusted dimensions out of allocation
// arithmetic until the range and exact pixel count have been checked.
pub async fn rv_image_from_pixels(
    width: u64, height: u64, pixels: RvList<u64>,
) -> Result<Image, String> {
    if pixels.len() != Image::rgba_count(width, height)? {
        return Err("expected one RGBA value per pixel".into());
    }
    worker(move || {
        let mut rgb = Vec::with_capacity(pixels.len() * 3);
        let mut alpha = Vec::with_capacity(pixels.len());
        for pixel in pixels.elements() {
            let bytes = u32::try_from(pixel)
                .map_err(|_| "expected RGBA pixels in 0xRRGGBBAA form")?
                .to_be_bytes();
            rgb.extend_from_slice(&bytes[..3]);
            alpha.push(bytes[3]);
        }
        Ok(Image { width: width as usize, height: height as usize,
            rgb: rgb.into(), alpha: alpha.into() })
    }).await
}

pub async fn rv_image_bytes(image: Image) -> Arc<[u8]> {
    worker(move || Arc::from(image.rgba_pixels().2)).await
}

struct Ppm<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Ppm<'a> {
    fn token(&mut self) -> Result<&'a [u8], String> {
        loop {
            while self.data.get(self.pos).is_some_and(u8::is_ascii_whitespace) {
                self.pos += 1;
            }
            if self.data.get(self.pos) != Some(&b'#') {
                break;
            }
            while self.pos < self.data.len() && self.data[self.pos] != b'\n' {
                self.pos += 1;
            }
        }
        let start = self.pos;
        while self
            .data
            .get(self.pos)
            .is_some_and(|b| !b.is_ascii_whitespace())
        {
            self.pos += 1;
        }
        if start == self.pos {
            return Err("missing PPM token".into());
        }
        Ok(&self.data[start..self.pos])
    }

    fn number(&mut self) -> Result<usize, String> {
        std::str::from_utf8(self.token()?)
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| "invalid PPM integer".into())
    }

    fn decode(mut self) -> Result<Image, String> {
        let magic = self.token()?;
        if !matches!(magic, b"P6" | b"P3") {
            return Err("unsupported PPM format".into());
        }
        let width = self.number()?;
        let height = self.number()?;
        if self.number()? != 255 {
            return Err("PPM requires 8-bit channels".into());
        }
        if !(1..=16384).contains(&width)
            || !(1..=16384).contains(&height)
            || width * height > 64 * 1024 * 1024
        {
            return Err("invalid PPM dimensions".into());
        }
        let size = width * height * 3;
        let rgb = if magic == b"P3" {
            let mut rgb = Vec::new();
            for _ in 0..size {
                rgb.push(u8::try_from(self.number()?).map_err(|_| "invalid PPM channel")?);
            }
            Arc::from(rgb)
        } else {
            let rest = &self.data[self.pos..];
            let pixels = if let Some(raster) = rest.strip_prefix(b"\r\n") {
                raster
            } else if rest.first().is_some_and(u8::is_ascii_whitespace) {
                &rest[1..]
            } else {
                return Err("missing PPM raster separator".into());
            };
            Arc::from(pixels.get(..size).ok_or("truncated PPM raster")?)
        };
        Ok(Image {
            width,
            height,
            rgb,
            alpha: Arc::from([]),
        })
    }
}

fn read_asset_file(path: &str) -> Result<Vec<u8>, String> {
    const LIMIT: u64 = 512 * 1024 * 1024;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > LIMIT {
        return Err("asset exceeds source limit".into());
    }
    let mut data = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > LIMIT {
        return Err("asset exceeds source limit".into());
    }
    Ok(data)
}

fn load_ppm(path: &str) -> Result<Image, String> {
    let data = read_asset_file(path)?;
    Ppm {
        data: &data,
        pos: 0,
    }
    .decode()
}

pub async fn rv_load_ppm(path: String) -> Image {
    worker(move || load_ppm(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).await
}

pub async fn rv_image_width(image: Image) -> u64 {
    image.width as u64
}
pub async fn rv_image_height(image: Image) -> u64 {
    image.height as u64
}
pub async fn rv_image_pixel(image: Image, x: u64, y: u64) -> u64 {
    assert!(
        x < image.width as u64 && y < image.height as u64,
        "pixel outside image"
    );
    let i = 3 * (image.width * y as usize + x as usize);
    u32::from_be_bytes([
        image.rgb[i],
        image.rgb[i + 1],
        image.rgb[i + 2],
        image.alpha.get(i / 3).copied().unwrap_or(255),
    ])
    .into()
}
