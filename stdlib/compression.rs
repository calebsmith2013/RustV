// SPDX-License-Identifier: GPL-3.0-only
// Allocate buffers for the RustV compression kernels. Only the requested
// output length crosses the boundary. An untrusted trailer cannot allocate.
include!(concat!(env!("RUSTV_CORE_DIR"), "/compression.rs"));

fn buffer(bytes: u64) -> Result<Vec<u8>, String> {
    let size = usize::try_from(bytes).map_err(|_| "compression buffer too large")?;
    let mut output = Vec::new();
    output.try_reserve_exact(size).map_err(|e| e.to_string())?;
    output.resize(size, 0);
    Ok(output)
}

pub(crate) fn encode(input: &[u8], level: u64) -> Result<Vec<u8>, String> {
    if level > 9 {
        return Err("gzip compression level must be in 0..=9".into());
    }
    let size = input.len() as u64;
    let mut table = buffer(rustv::rv_deflate_workspace(size, level))?;
    let mut output = buffer(rustv::rv_gzip_bound(size))?;
    let written = rustv::rv_gzip_compress(input, level, &mut output, &mut table);
    if written == 0 {
        return Err("gzip compression failed".into());
    }
    output.truncate(written as usize);
    Ok(output)
}

pub(crate) fn decode(input: &[u8], limit: u64) -> Result<Vec<u8>, String> {
    expand(
        input,
        limit,
        "gzip output exceeds the byte limit",
        |out, work| rustv::rv_gzip_decompress(input, limit, out, work),
    )
}

pub(crate) fn expand(
    input: &[u8],
    limit: u64,
    too_large: &str,
    read: impl Fn(&mut [u8], &mut [u8]) -> rustv::rv_InflateResult,
) -> Result<Vec<u8>, String> {
    let mut table = buffer(rustv::rv_inflate_workspace())?;
    // For short messages the initial buffer often suffices. On overflow
    // the reader keeps checking lengths and counts the exact space needed.
    let mut output = buffer(limit.min((input.len() as u64).saturating_mul(3)).min(65536))?;
    loop {
        let result = read(&mut output, &mut table);
        match result.p_status {
            0 if result.p_written > output.len() as u64 => {
                output = buffer(result.p_written)?;
            }
            0 => {
                output.truncate(result.p_written as usize);
                return Ok(output);
            }
            2 => return Err(too_large.into()),
            3 => return Err("invalid gzip header".into()),
            4 => return Err("corrupt gzip stream does not have a matching checksum".into()),
            5 => return Err("unexpected end of file".into()),
            6 => return Err("gzip header field too long".into()),
            _ => return Err("corrupt deflate stream".into()),
        }
    }
}
