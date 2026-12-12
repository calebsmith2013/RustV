// SPDX-License-Identifier: GPL-3.0-only
//! Bounded discovery of printable ASCII text in raw and UTF-16 byte streams.
use rustv_std::RvList;
use std::sync::Arc;

#[derive(Clone)]
pub struct AsciiRun {
    pub p_offset: u64,
    pub p_length: u64,
    pub p_text: String,
}

#[derive(Clone)]
pub struct AsciiRuns {
    pub p_total: u64,
    pub p_entries: RvList<AsciiRun>,
}

/// Count every qualifying run, retaining only the first `limit` previews.
/// A wide stream can start at either alignment, so visit both in order.
pub async fn rv_ascii_runs(
    data: Arc<[u8]>,
    encoding: String,
    minimum: u64,
    min_alnum: u64,
    preview: u64,
    limit: u64,
    require_nonblank_preview: bool,
) -> Result<AsciiRuns, String> {
    let (width, low) = match encoding.as_str() {
        "ascii" => (1, 0),
        "utf-16le" => (2, 0),
        "utf-16be" => (2, 1),
        _ => return Err("expected ascii, utf-16le or utf-16be".into()),
    };
    let mut total = 0;
    let mut entries = Vec::new();
    let preview = usize::try_from(preview).unwrap_or(usize::MAX);
    for alignment in 0..width {
        let mut start = alignment;
        let mut alnum = 0;
        let mut end = alignment;
        let mut nonblank = false;
        loop {
            let unit = data.get(end..end + width);
            if let Some(unit) = unit {
                let byte = unit[low];
                if (width == 1 || unit[1 - low] == 0) && matches!(byte, b'\t' | b' '..=b'~') {
                    alnum += u64::from(byte.is_ascii_alphanumeric());
                    if require_nonblank_preview && !nonblank && (end - start) / width < preview {
                        nonblank = !byte.is_ascii_whitespace();
                    }
                    end += width;
                    continue;
                }
            }
            let chars = (end - start) / width;
            if chars > 0
                && chars as u64 >= minimum
                && alnum >= min_alnum
                && (!require_nonblank_preview || nonblank)
            {
                total += 1;
                if (entries.len() as u64) < limit {
                    let text = data[start..end]
                        .chunks_exact(width)
                        .take(preview)
                        .map(|pair| char::from(pair[low]))
                        .collect();
                    entries.push(AsciiRun {
                        p_offset: start as u64,
                        p_length: (end - start) as u64,
                        p_text: text,
                    });
                }
            }
            if unit.is_none() {
                break;
            }
            end += width;
            start = end;
            alnum = 0;
            nonblank = false;
        }
    }
    Ok(AsciiRuns {
        p_total: total,
        p_entries: RvList::new(entries),
    })
}
