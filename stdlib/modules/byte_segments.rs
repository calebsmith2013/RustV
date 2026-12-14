// SPDX-License-Identifier: GPL-3.0-only
use rustv_std::{RvList, RvSequence};
use std::sync::Arc;

fn block_width(width: u64) -> usize {
    assert!(width != 0, "byte segment width must be non-zero");
    usize::try_from(width).unwrap_or(usize::MAX)
}

#[derive(Clone)]
pub struct Chunks {
    data: Arc<[u8]>,
    width: usize,
    end: usize,
}

impl RvSequence for Chunks {
    type Item = Arc<[u8]>;

    fn elements(&self) -> impl Iterator<Item = Self::Item> + '_ {
        self.data[..self.end].chunks(self.width).map(Arc::from)
    }
}

pub async fn rv_chunks(data: Arc<[u8]>, width: u64) -> Chunks {
    Chunks {
        end: data.len(),
        data,
        width: block_width(width),
    }
}

pub async fn rv_chunks_exact(data: Arc<[u8]>, width: u64) -> Chunks {
    let width = block_width(width);
    let end = data.len() - data.len() % width;
    Chunks { data, width, end }
}

#[derive(Clone)]
pub struct Windows {
    data: Arc<[u8]>,
    width: usize,
}

impl RvSequence for Windows {
    type Item = Arc<[u8]>;

    fn elements(&self) -> impl Iterator<Item = Self::Item> + '_ {
        self.data.windows(self.width).map(Arc::from)
    }
}

pub async fn rv_windows(data: Arc<[u8]>, width: u64) -> Windows {
    Windows {
        data,
        width: block_width(width),
    }
}

#[derive(Clone)]
pub struct Lines {
    data: Arc<[u8]>,
    skip: usize,
    count: usize,
    keep_terminator: bool,
}

impl RvSequence for Lines {
    type Item = Arc<[u8]>;

    fn elements(&self) -> impl Iterator<Item = Self::Item> + '_ {
        self.data
            .split_inclusive(|&b| b == b'\n')
            .skip(self.skip)
            .take(self.count)
            .map(move |raw| {
                let line = if self.keep_terminator {
                    raw
                } else if let Some(body) = raw.strip_suffix(b"\n") {
                    body.strip_suffix(b"\r").unwrap_or(body)
                } else {
                    raw
                };
                Arc::from(line)
            })
    }
}

pub async fn rv_iter_first_lines(data: Arc<[u8]>, count: u64) -> Lines {
    Lines {
        data,
        skip: 0,
        count: usize::try_from(count).unwrap_or(usize::MAX),
        keep_terminator: true,
    }
}

pub async fn rv_iter_line_range(data: Arc<[u8]>, first: u64, last: u64) -> Lines {
    let (skip, count) = if first > 0 && first <= last {
        (first - 1, last - (first - 1))
    } else {
        (0, 0)
    };
    Lines {
        data,
        skip: usize::try_from(skip).unwrap_or(usize::MAX),
        count: usize::try_from(count).unwrap_or(usize::MAX),
        keep_terminator: false,
    }
}

pub async fn rv_first_lines(data: Arc<[u8]>, count: u64) -> RvList<Arc<[u8]>> {
    RvList::new(rv_iter_first_lines(data, count).await.elements().collect())
}

pub async fn rv_line_range(data: Arc<[u8]>, first: u64, last: u64) -> RvList<Arc<[u8]>> {
    RvList::new(
        rv_iter_line_range(data, first, last)
            .await
            .elements()
            .collect(),
    )
}
