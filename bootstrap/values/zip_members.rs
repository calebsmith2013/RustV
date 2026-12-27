// SPDX-License-Identifier: GPL-3.0-only
// Adapt owned ZIP members to the borrowed RustV compression kernels.
use std::sync::Arc;

include!(concat!(env!("RUSTV_CORE_DIR"), "/compression.rs"));

// Encode a ZIP member name as UTF-8 bytes.
pub(super) fn rv_zip_name(value: String) -> Arc<[u8]> {
    value.into_bytes().into()
}

// Compute the ZIP checksum over the original file bytes.
pub(super) fn rv_check_file(data: Arc<[u8]>) -> u64 {
    rustv::rv_crc32(&data)
}

// Compress a file using a bounded DEFLATE workspace.
pub(super) fn rv_compress_file(data: Arc<[u8]>) -> Result<Arc<[u8]>, String> {
    let size = data.len() as u64;
    let mut work = vec![0; rustv::rv_deflate_workspace(size, 6) as usize];
    let bound = usize::try_from(rustv::rv_deflate_bound(size)).map_err(|_| "ZIP file too large")?;
    let mut output = Vec::new();
    output.try_reserve_exact(bound).map_err(|e| e.to_string())?;
    output.resize(bound, 0);
    let written = rustv::rv_deflate(&data, 6, &mut output, &mut work);
    if written == 0 {
        return Err("ZIP compression failed".into());
    }
    output.truncate(written as usize);
    Ok(output.into())
}

// The kernel counts the complete output even when the scratch buffer
// fills up. Allocate a larger buffer only after confirming both extents.
// Check the expected size while inflating the file contents.
pub(super) fn rv_expand_file(data: Arc<[u8]>, size: u64) -> Result<Arc<[u8]>, String> {
    let mut work = vec![0; rustv::rv_inflate_workspace() as usize];
    let mut output = vec![0; size.min(65536) as usize];
    loop {
        let result = rustv::rv_inflate(&data, 0, 0, size, &mut output, &mut work);
        if result.p_status != 0 || result.p_end != data.len() as u64 || result.p_written != size {
            return Err("invalid ZIP DEFLATE payload".into());
        }
        if output.len() as u64 == size {
            return Ok(output.into());
        }
        let len = usize::try_from(size).map_err(|_| "ZIP file too large")?;
        output
            .try_reserve_exact(len - output.len())
            .map_err(|e| e.to_string())?;
        output.resize(len, 0);
    }
}
