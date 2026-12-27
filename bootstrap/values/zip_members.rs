// SPDX-License-Identifier: GPL-3.0-only
// Adapt owned ZIP members to the borrowed RustV compression kernels.
use std::sync::Arc;

include!(concat!(env!("RUSTV_CORE_DIR"), "/compression.rs"));

// Compute the ZIP checksum over the original file bytes.
pub(super) fn rv_check_file(data: Arc<[u8]>) -> u64 {
    rustv::rv_crc32(&data)
}

// Compress a file using a bounded DEFLATE workspace.
pub(super) fn rv_compress_file(data: Arc<[u8]>, level: u64) -> Result<Arc<[u8]>, String> {
    let size = data.len() as u64;
    let mut work = vec![0; rustv::rv_deflate_workspace(size, level) as usize];
    let bound = usize::try_from(rustv::rv_deflate_bound(size)).map_err(|_| "ZIP file too large")?;
    let mut output = Vec::new();
    output.try_reserve_exact(bound).map_err(|e| e.to_string())?;
    output.resize(bound, 0);
    let written = rustv::rv_deflate(&data, level, &mut output, &mut work);
    if written == 0 {
        return Err("ZIP compression failed".into());
    }
    output.truncate(written as usize);
    Ok(output.into())
}

// Reuse both buffers when the reader requests a full second pass.
pub(super) fn rv_expand_file(data: Arc<[u8]>, size: u64) -> Result<Arc<[u8]>, String> {
    let mut work = vec![0; rustv::rv_inflate_workspace() as usize];
    let mut output = Vec::new();
    super::rustv::rv__zip_expand(data.len() as u64, size, |capacity| {
        let needed = usize::try_from(capacity).map_err(|_| "ZIP file too large")?;
        output
            .try_reserve_exact(needed - output.len())
            .map_err(|e| e.to_string())?;
        output.resize(needed, 0);
        let result = rustv::rv_inflate(&data, 0, 0, size, &mut output, &mut work);
        Ok((result.p_status, result.p_end, result.p_written))
    })?;
    Ok(output.into())
}
