// SPDX-License-Identifier: GPL-3.0-only
//! Mergeable column summaries for binary records. Only opt-in median and
//! frequency tracking retain measurements, or one entry per distinct field.
use super::series::median;
use crate::csv_format::Rows;
use crate::native_core::rustv::RvList as NativeList;
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::sync::{Arc, Mutex, OnceLock};
use crate::task_gate::Semaphore;

#[derive(Clone)]
pub(crate) struct Data {
    rows: u64,
    // Empty slots allow a worker to move each accumulator into RustV.
    // Taking a cell never forces a copy of its frequency or sample list.
    cells: Vec<Option<Cell>>,
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/stats_columns.rs"));
pub use self::rustv::{rv_Column as Column, rv_Frequency as Frequency, rv_Table as Table};
use self::rustv::{rv__Cell as Cell, rv__Counts as Counts};

pub async fn rv_table(
    columns: RvList<u64>,
    zeros: bool,
    median: bool,
    counts: bool,
) -> Result<Table, String> {
    rustv::rv_table(
        NativeList::from_shared(columns.into_shared()),
        zeros,
        median,
        counts,
    )
}

pub async fn rv_histograms(
    columns: RvList<u64>,
    trim: bool,
    skip_empty: bool,
) -> Result<Table, String> {
    rustv::rv_histograms(
        NativeList::from_shared(columns.into_shared()),
        trim,
        skip_empty,
    )
}

pub fn rv_accumulate(table: Table, rows: Rows) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || rustv::rv_accumulate(table, rows)))
}

pub fn rv_merge(tables: RvList<Table>) -> TaskFuture<Result<Table, String>> {
    Box::pin(worker(move || {
        rustv::rv_merge(NativeList::from_shared(tables.into_shared()))
    }))
}

pub fn rv_ranked(
    table: Table,
    slot: u64,
    ascending: bool,
    limit: u64,
) -> TaskFuture<Result<RvList<Frequency>, String>> {
    Box::pin(worker(move || {
        rustv::rv_ranked(table, slot, ascending, limit)
            .map(|items| RvList::from_shared(items.into_shared()))
    }))
}

// The synchronous table operations already run on a worker. The async
// scheduler below also uses this lock to acquire its private snapshot.
mod host {
    use super::*;
    pub(crate) use crate::csv_format::Rows;
    pub(crate) use crate::task::worker_limit as rv_worker_limit;
    pub(crate) type Handle = Arc<Mutex<Data>>;

    pub(super) fn rv_text_data(value: String) -> Arc<[u8]> {
        value.into_bytes().into()
    }

    pub(super) fn rv_sample_median(values: NativeList<f64>) -> Result<f64, String> {
        median(values.into_shared())
    }

    pub(super) fn rv_allocate(length: u64) -> Handle {
        Arc::new(Mutex::new(Data {
            rows: 0,
            cells: vec![None; length as usize],
        }))
    }

    fn snapshot(handle: &Handle) -> Result<Data, String> {
        Ok(handle.lock().map_err(|e| e.to_string())?.clone())
    }

    pub(super) fn rv_snapshot_data(handle: Handle) -> Result<Handle, String> {
        snapshot(&handle).map(|data| Arc::new(Mutex::new(data)))
    }

    pub(super) fn rv_narrowest(rows: Rows) -> Option<u64> {
        rows.as_slice().iter().map(|row| row.len() as u64).min()
    }

    pub(super) fn rv_update_cells(table: Table, rows: Rows) -> Result<(), String> {
        let mut data = table.p_data.lock().map_err(|e| e.to_string())?;
        data.rows = rustv::rv__row_total(data.rows, rows.len() as u64)?;
        for row in rows.as_slice() {
            for (&column, cell) in table.p_columns.as_slice().iter().zip(&mut data.cells) {
                let state = cell.take().unwrap_or_else(rustv::rv__empty_cell);
                *cell = Some(rustv::rv__observe(
                    state,
                    row.element(column),
                    table.p_options,
                ));
            }
        }
        Ok(())
    }

    pub(super) fn rv_append_cells(copy: Handle, source: Handle) -> Result<(), String> {
        // Release the first lock before opening the destination.
        let other = snapshot(&source)?;
        let mut data = copy.lock().map_err(|e| e.to_string())?;
        data.rows = rustv::rv__row_total(data.rows, other.rows)?;
        for (a, b) in data.cells.iter_mut().zip(other.cells) {
            if let Some(more) = b {
                *a = Some(match a.take() {
                    Some(cell) => rustv::rv__combine_cells(cell, more),
                    None => more,
                });
            }
        }
        Ok(())
    }

    pub(super) fn rv_frequencies(handle: Handle, slot: u64) -> Result<Counts, String> {
        let data = handle.lock().map_err(|e| e.to_string())?;
        let cell = data
            .cells
            .get(usize::try_from(slot).map_err(|_| "invalid column slot")?)
            .ok_or("invalid column slot")?;
        Ok(cell
            .as_ref()
            .map_or_else(Counts::new, |v| v.p_counts.clone()))
    }

    pub(super) async fn rv_snapshot(mut table: Table) -> Result<(Table, u64, u64), String> {
        if !table.p_options.p_summarize {
            return Err("histograms do not track numeric summaries".into());
        }
        worker(move || {
            let data = snapshot(&table.p_data)?;
            let rows = data.rows;
            let count = data.cells.len() as u64;
            table.p_data = Arc::new(Mutex::new(data));
            Ok((table, rows, count))
        })
        .await
    }

    fn summarize(table: Table, start: u64, count: u64) -> Result<RvList<Column>, String> {
        let cells = {
            let mut data = table.p_data.lock().map_err(|e| e.to_string())?;
            if start == 0 && count == data.cells.len() as u64 {
                std::mem::take(&mut data.cells)
            } else {
                let cell = data
                    .cells
                    .get_mut(start as usize)
                    .ok_or("invalid statistics column")?;
                vec![cell.take()]
            }
        };
        cells
            .into_iter()
            .map(|cell| {
                rustv::rv__column(cell.unwrap_or_else(rustv::rv__empty_cell), table.p_options)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(RvList::new)
    }

    pub(super) async fn rv_summarize(
        table: Table,
        start: u64,
        count: u64,
        workers: u64,
    ) -> Result<RvList<Column>, String> {
        // The RustV scheduler limits each batch. Share blocking capacity
        // across simultaneous descriptions and hold the permit through
        // the actual computation even when a waiting caller is cancelled.
        static SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
        let permit = if workers == 1 {
            None
        } else {
            let slots = SLOTS.get_or_init(|| Arc::new(Semaphore::new(workers as usize)));
            Some(slots.clone().acquire_owned().await.ok_or("worker pool closed")?)
        };
        worker(move || {
            let _slot = permit;
            summarize(table, start, count)
        })
        .await
    }
}

mod schedule {
    #![allow(unused_braces, unused_parens, non_snake_case)]
    use super::host;
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/stats_table.rs"));
}
pub use schedule::rv_describe;
