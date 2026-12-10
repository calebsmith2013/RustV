// RFC 1950 and RFC 1951 decoder for a single size-bounded zlib stream.
mod inflate {
    struct Bits<'a> {
        data: &'a [u8],
        offset: usize,
    }
    impl Bits<'_> {
        fn read(&mut self, n: usize) -> Result<usize, &'static str> {
            let mut value = 0;
            for shift in 0..n {
                let byte = *self
                    .data
                    .get(self.offset / 8)
                    .ok_or("truncated deflate stream")?;
                value |= usize::from(byte >> (self.offset % 8) & 1) << shift;
                self.offset += 1;
            }
            Ok(value)
        }
    }

    struct Tree {
        counts: [usize; 16],
        symbols: Vec<usize>,
    }

    impl Tree {
        fn new(lengths: &[usize], allow_single: bool) -> Result<Self, &'static str> {
            let mut counts = [0; 16];
            for &n in lengths {
                if n > 0 {
                    counts[n] += 1;
                }
            }
            let mut free: i32 = 1;
            for &count in &counts[1..] {
                free = free * 2 - count as i32;
                if free < 0 {
                    return Err("oversubscribed deflate tree");
                }
            }
            let mut symbols = Vec::new();
            for n in 1..=15 {
                symbols.extend((0..lengths.len()).filter(|&i| lengths[i] == n));
            }
            if free != 0
                && !(allow_single && (symbols.is_empty() || (symbols.len() == 1 && counts[1] == 1)))
            {
                return Err("incomplete deflate tree");
            }
            Ok(Self { counts, symbols })
        }
        fn decode(&self, bits: &mut Bits) -> Result<usize, &'static str> {
            let (mut code, mut first, mut index) = (0, 0, 0);
            for &count in &self.counts[1..] {
                code = (code << 1) | bits.read(1)?;
                if code < first + count {
                    return Ok(self.symbols[index + code - first]);
                }
                index += count;
                first = (first + count) << 1;
            }
            Err("invalid deflate code")
        }
    }

    fn trees(bits: &mut Bits, fixed: bool) -> Result<(Tree, Tree), &'static str> {
        if fixed {
            let mut lens = [8; 288];
            lens[144..256].fill(9);
            lens[256..280].fill(7);
            return Ok((Tree::new(&lens, false)?, Tree::new(&[5; 32], false)?));
        }
        let literals = bits.read(5)? + 257;
        let distances = bits.read(5)? + 1;
        let count = bits.read(4)? + 4;
        if literals > 286 {
            return Err("invalid literal count");
        }
        let order = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];
        let mut lens = [0; 19];
        for &i in &order[..count] {
            lens[i] = bits.read(3)?;
        }
        let alphabet = Tree::new(&lens, false)?;
        let total = literals + distances;
        let mut lens = Vec::with_capacity(total);
        while lens.len() < total {
            let (value, repeat) = match alphabet.decode(bits)? {
                16 => (
                    *lens.last().ok_or("missing previous length")?,
                    3 + bits.read(2)?,
                ),
                17 => (0, 3 + bits.read(3)?),
                18 => (0, 11 + bits.read(7)?),
                n => (n, 1),
            };
            if repeat > total - lens.len() {
                return Err("invalid code length run");
            }
            lens.resize(lens.len() + repeat, value);
        }
        if lens[256] == 0 {
            return Err("missing end of block");
        }
        Ok((
            Tree::new(&lens[..literals], true)?,
            Tree::new(&lens[literals..], true)?,
        ))
    }

    pub fn zlib(data: &[u8], expected: usize) -> Result<Vec<u8>, &'static str> {
        if data.len() < 6
            || data[0] & 15 != 8
            || data[0] >> 4 > 7
            || u16::from_be_bytes([data[0], data[1]]) % 31 != 0
            || data[1] & 32 != 0
        {
            return Err("invalid zlib header");
        }
        let window = 1 << (8 + (data[0] >> 4));
        let end = data.len() - 4;
        let mut bits = Bits {
            data: &data[2..end],
            offset: 0,
        };
        let mut out = Vec::new();
        loop {
            let last = bits.read(1)? != 0;
            let kind = bits.read(2)?;
            match kind {
                0 => {
                    bits.offset = bits.offset.div_ceil(8) * 8;
                    let n = bits.read(16)?;
                    if n ^ bits.read(16)? != 65535 || n > expected - out.len() {
                        return Err("invalid stored block");
                    }
                    for _ in 0..n {
                        out.push(bits.read(8)? as u8);
                    }
                }
                1 | 2 => {
                    let (literal, distance) = trees(&mut bits, kind == 1)?;
                    loop {
                        let symbol = literal.decode(&mut bits)?;
                        match symbol {
                            0..=255 if out.len() < expected => out.push(symbol as u8),
                            256 => break,
                            257..=285 => {
                                const LENGTH: [usize; 29] = [
                                    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35,
                                    43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258,
                                ];
                                let i = symbol - 257;
                                let extra = if i == 28 {
                                    0
                                } else {
                                    (i / 4).saturating_sub(1)
                                };
                                let n = LENGTH[i] + bits.read(extra)?;
                                let d = distance.decode(&mut bits)?;
                                if d >= 30 {
                                    return Err("invalid deflate distance");
                                }
                                let extra = (d / 2).saturating_sub(1);
                                let base = if d < 2 {
                                    d + 1
                                } else {
                                    ((2 + d % 2) << extra) + 1
                                };
                                let back = base + bits.read(extra)?;
                                if back > out.len() || back > window || n > expected - out.len() {
                                    return Err("invalid deflate copy");
                                }
                                for _ in 0..n {
                                    out.push(out[out.len() - back]);
                                }
                            }
                            _ => return Err("invalid or oversized deflate output"),
                        }
                    }
                }
                _ => return Err("reserved deflate block"),
            }
            if last {
                break;
            }
        }
        if bits.offset.div_ceil(8) != bits.data.len() || out.len() != expected {
            return Err("incorrect deflate length");
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &out {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        if data[end..] != ((b << 16) | a).to_be_bytes() {
            return Err("invalid zlib checksum");
        }
        Ok(out)
    }
}
