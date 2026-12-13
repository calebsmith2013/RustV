mod png {
    use super::Image;
    use std::sync::Arc;

    fn word(bytes: &[u8]) -> usize {
        u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize
    }

    fn crc(bytes: &[u8]) -> u32 {
        const TABLE: [u32; 256] = {
            let mut table = [0; 256];
            let mut i = 0;
            while i < 256 {
                let mut v = i as u32;
                let mut bit = 0;
                while bit < 8 {
                    v = if v & 1 != 0 {
                        (v >> 1) ^ 0xedb88320
                    } else {
                        v >> 1
                    };
                    bit += 1;
                }
                table[i] = v;
                i += 1;
            }
            table
        };
        let mut crc = u32::MAX;
        for &b in bytes {
            crc = (crc >> 8) ^ TABLE[usize::from(crc as u8 ^ b)];
        }
        !crc
    }

    fn paeth(a: u8, b: u8, c: u8) -> u8 {
        let p = i32::from(a) + i32::from(b) - i32::from(c);
        let (x, y, z) = (
            (p - i32::from(a)).abs(),
            (p - i32::from(b)).abs(),
            (p - i32::from(c)).abs(),
        );
        if x <= y && x <= z {
            a
        } else if y <= z {
            b
        } else {
            c
        }
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let checksum = crc(&out[start..]);
        out.extend_from_slice(&checksum.to_be_bytes());
    }

    // Stored DEFLATE blocks let the bootstrap encoder bound temporary storage
    // to one block and preserve every channel exactly.
    pub fn encode(image: &Image) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let rgba = !image.alpha.is_empty();
        let mut header = Vec::with_capacity(13);
        header.extend_from_slice(&(image.width as u32).to_be_bytes());
        header.extend_from_slice(&(image.height as u32).to_be_bytes());
        header.extend_from_slice(&[8, if rgba { 6 } else { 2 }, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &header);
        chunk(&mut out, b"IDAT", &[0x78, 0x01]);
        let mut block = Vec::with_capacity(65540);
        block.resize(5, 0);
        let (mut a, mut b) = (1u32, 0u32);
        let channels = if rgba { 4 } else { 3 };
        let row_bytes = 1 + image.width * channels;
        let total = image.height * row_bytes;
        for offset in 0..total {
            let x = offset % row_bytes;
            let byte = if x == 0 {
                0
            } else {
                let pixel = (offset / row_bytes) * image.width + (x - 1) / channels;
                let channel = (x - 1) % channels;
                if channel == 3 {
                    image.alpha[pixel]
                } else {
                    image.rgb[3 * pixel + channel]
                }
            };
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
            block.push(byte);
            let last = offset + 1 == total;
            if block.len() == 65540 || last {
                let len = (block.len() - 5) as u16;
                block[0] = u8::from(last);
                block[1..3].copy_from_slice(&len.to_le_bytes());
                block[3..5].copy_from_slice(&(!len).to_le_bytes());
                chunk(&mut out, b"IDAT", &block);
                block.truncate(5);
            }
        }
        chunk(&mut out, b"IDAT", &((b << 16) | a).to_be_bytes());
        chunk(&mut out, b"IEND", &[]);
        out
    }

    pub fn decode(source: &[u8]) -> Result<Image, &'static str> {
        let mut rest = source
            .strip_prefix(b"\x89PNG\r\n\x1a\n")
            .ok_or("invalid PNG signature")?;
        let (mut width, mut height, mut color, mut channels) = (0, 0, 0, 0);
        let (mut depth, mut interlaced) = (0usize, false);
        let mut palette: &[u8] = &[];
        let mut transparency = None;
        let mut idat = Vec::new();
        let (mut started, mut ended) = (false, false);
        loop {
            if rest.len() < 12 {
                return Err("truncated PNG chunk");
            }
            let n = word(rest);
            if n > rest.len() - 12 {
                return Err("invalid PNG chunk length");
            }
            let chunk = &rest[4..8 + n];
            if crc(chunk) != word(&rest[8 + n..]) as u32 {
                return Err("invalid PNG CRC");
            }
            rest = &rest[n + 12..];
            let (name, data) = chunk.split_at(4);
            if width == 0 && name != b"IHDR" {
                return Err("expected PNG header");
            }
            if started && name != b"IDAT" {
                ended = true;
            }
            match name {
                b"IHDR" => {
                    if width != 0 || n != 13 {
                        return Err("invalid PNG header");
                    }
                    width = word(data);
                    height = word(&data[4..]);
                    if !(1..=16384).contains(&width)
                        || !(1..=16384).contains(&height)
                        || width * height > 64 * 1024 * 1024
                    {
                        return Err("invalid PNG dimensions");
                    }
                    depth = usize::from(data[8]);
                    color = data[9];
                    if !matches!(
                        (color, depth),
                        (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) | (2 | 4 | 6, 8 | 16)
                    ) || data[10..12] != [0, 0]
                        || data[12] > 1
                    {
                        return Err("invalid PNG sample format");
                    }
                    interlaced = data[12] == 1;
                    channels = match color {
                        0 | 3 => 1,
                        2 => 3,
                        4 => 2,
                        6 => 4,
                        _ => return Err("invalid PNG color type"),
                    };
                }
                b"PLTE" => {
                    if started
                        || !palette.is_empty()
                        || !(3..=768).contains(&n)
                        || n % 3 != 0
                        || (color == 3 && n / 3 > 1 << depth)
                        || matches!(color, 0 | 4)
                    {
                        return Err("invalid PNG palette");
                    }
                    palette = data;
                }
                b"tRNS" => {
                    if started
                        || transparency.is_some()
                        || !match color {
                            0 => n == 2,
                            2 => n == 6,
                            3 => n > 0 && n <= palette.len() / 3,
                            _ => false,
                        }
                    {
                        return Err("invalid PNG transparency");
                    }
                    transparency = Some(data);
                }
                b"IDAT" => {
                    if ended || color == 3 && palette.is_empty() {
                        return Err("invalid PNG image data order");
                    }
                    started = true;
                    idat.extend_from_slice(data);
                }
                b"IEND" if n == 0 && started && rest.is_empty() => break,
                _ if name[0] & 32 != 0 => (),
                _ => return Err("unknown or invalid critical PNG chunk"),
            }
        }
        let passes: &[(usize, usize, usize, usize)] = if interlaced {
            &[
                (0, 0, 8, 8),
                (4, 0, 8, 8),
                (0, 4, 4, 8),
                (2, 0, 4, 4),
                (0, 2, 2, 4),
                (1, 0, 2, 2),
                (0, 1, 1, 2),
            ]
        } else {
            &[(0, 0, 1, 1)]
        };
        let bits_per_pixel = channels * depth;
        let filter_step = bits_per_pixel.div_ceil(8);
        let mut layouts = Vec::new();
        let mut total = 0;
        for &(x, y, dx, dy) in passes {
            let cols = width.saturating_sub(x).div_ceil(dx);
            let rows = height.saturating_sub(y).div_ceil(dy);
            if cols == 0 || rows == 0 {
                continue;
            }
            let stride = (cols * bits_per_pixel).div_ceil(8);
            layouts.push((x, y, dx, dy, cols, rows, stride));
            total += (stride + 1) * rows;
        }
        let mut raster = super::inflate::zlib(&idat, total)?;
        drop(idat);
        let mut rgb = vec![0; width * height * 3];
        let mut alpha = Vec::new();
        let tr = transparency.unwrap_or_default();
        let key: Vec<_> = tr
            .chunks_exact(2)
            .map(|v| u16::from_be_bytes([v[0], v[1]]))
            .collect();
        let mut offset = 0;
        for (x, y, dx, dy, cols, rows, stride) in layouts {
            for row in 0..rows {
                let filter = raster[offset];
                let base = offset + 1;
                for col in 0..stride {
                    let i = base + col;
                    let left = if col >= filter_step {
                        raster[i - filter_step]
                    } else {
                        0
                    };
                    let up = if row > 0 { raster[i - stride - 1] } else { 0 };
                    let corner = if row > 0 && col >= filter_step {
                        raster[i - stride - 1 - filter_step]
                    } else {
                        0
                    };
                    let predicted = match filter {
                        0 => 0,
                        1 => left,
                        2 => up,
                        3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                        4 => paeth(left, up, corner),
                        _ => return Err("invalid PNG row filter"),
                    };
                    raster[i] = raster[i].wrapping_add(predicted);
                }
                let bytes = &raster[base..base + stride];
                for col in 0..cols {
                    let mut raw = [0u16; 4];
                    let mut normalized = [0u8; 4];
                    for channel in 0..channels {
                        let i = col * channels + channel;
                        raw[channel] = match depth {
                            16 => u16::from_be_bytes([bytes[i * 2], bytes[i * 2 + 1]]),
                            8 => u16::from(bytes[i]),
                            _ => u16::from(
                                (bytes[i * depth / 8] >> (8 - depth - i * depth % 8))
                                    & ((1 << depth) - 1),
                            ),
                        };
                        normalized[channel] = match depth {
                            16 => (raw[channel] >> 8) as u8,
                            8 => raw[channel] as u8,
                            _ => (raw[channel] * 255 / ((1 << depth) - 1)) as u8,
                        };
                    }
                    let [r, g, b, a] = normalized;
                    let (pixel, a) = match color {
                        0 => ([r; 3], if raw[..1] == key { 0 } else { 255 }),
                        2 => ([r, g, b], if raw[..3] == key { 0 } else { 255 }),
                        3 => {
                            let i = usize::from(raw[0]);
                            let p = palette
                                .get(3 * i..3 * i + 3)
                                .ok_or("PNG palette index out of bounds")?;
                            ([p[0], p[1], p[2]], tr.get(i).copied().unwrap_or(255))
                        }
                        4 => ([r; 3], g),
                        _ => ([r, g, b], a),
                    };
                    let i = (y + row * dy) * width + x + col * dx;
                    rgb[3 * i..3 * i + 3].copy_from_slice(&pixel);
                    if a != 255 {
                        if alpha.is_empty() {
                            alpha.resize(width * height, 255);
                        }
                        alpha[i] = a;
                    }
                }
                offset = base + stride;
            }
        }
        Ok(Image {
            width,
            height,
            rgb: Arc::from(rgb),
            alpha: Arc::from(alpha),
        })
    }
}

pub async fn rv_load_png(path: String) -> Image {
    worker(move || {
        let bytes = read_asset_file(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        png::decode(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"))
    })
    .await
}

pub async fn rv_encode_png(image: Image) -> Arc<[u8]> {
    worker(move || Arc::from(png::encode(&image))).await
}

pub async fn rv_decode_png(data: Arc<[u8]>) -> Result<Image, String> {
    worker(move || png::decode(&data).map_err(str::to_owned)).await
}
