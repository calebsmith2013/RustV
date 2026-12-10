use std::io::Read;

#[derive(Clone)]
pub struct Image {
    width: usize,
    height: usize,
    rgb: Arc<[u8]>,
    alpha: Arc<[u8]>,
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
