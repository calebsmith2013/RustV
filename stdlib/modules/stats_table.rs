// SPDX-License-Identifier: GPL-3.0-only
//! Mergeable column summaries for binary records. Only opt-in median and
//! frequency tracking retain measurements, or one entry per distinct field.
use super::series::median;
use ::stats::{Commute, MinMax, OnlineStats};
use crate::csv_format::Rows;
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use threadpool::ThreadPool;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    #[default]
    Empty,
    Integer,
    Float,
    Text,
    Bytes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Options {
    summarize: bool,
    zeros: bool,
    median: bool,
    counts: bool,
    trim: bool,
    skip_empty: bool,
}

#[derive(Clone, Default)]
struct State {
    kind: Kind,
    missing: u64,
    size: MinMax<u64>,
    strings: MinMax<Arc<[u8]>>,
    integers: MinMax<i64>,
    reals: MinMax<f64>,
    total: i128,
    sum: Option<f64>,
    samples: OnlineStats,
    values: Vec<f64>,
    counts: HashMap<Arc<[u8]>, u64>,
}

#[derive(Clone)]
pub struct Column {
    pub p_kind: String,
    pub p_count: u64,
    pub p_missing: u64,
    pub p_min_length: Option<u64>,
    pub p_max_length: Option<u64>,
    pub p_minimum: Option<Arc<[u8]>>,
    pub p_maximum: Option<Arc<[u8]>>,
    pub p_sum: Option<String>,
    pub p_mean: Option<f64>,
    pub p_variance: Option<f64>,
    pub p_stddev: Option<f64>,
    pub p_median: Option<f64>,
    pub p_mode: Option<Arc<[u8]>>,
    pub p_distinct: Option<u64>,
}

#[derive(Clone)]
pub struct Frequency {
    pub p_value: Arc<[u8]>,
    pub p_count: u64,
}

impl State {
    fn add(&mut self, mut field: Arc<[u8]>, spec: Options) {
        if spec.trim {
            if let Ok(s) = std::str::from_utf8(&field) {
                if s.trim().len() != s.len() {
                    field = Arc::from(s.trim().as_bytes());
                }
            }
        }
        if spec.counts && (!spec.skip_empty || !field.is_empty()) {
            *self.counts.entry(field.clone()).or_default() += 1;
        }
        if !spec.summarize {
            return;
        }
        self.size.add(field.len() as u64);
        if field.is_empty() {
            self.missing += 1;
            if spec.zeros {
                self.samples.add_null();
            }
            return;
        }
        self.strings.add(field.clone());
        let Ok(s) = std::str::from_utf8(&field) else {
            self.kind = Kind::Bytes;
            return;
        };
        if self.kind >= Kind::Text {
            return;
        }
        let x = if let Ok(i) = s.parse::<i64>() {
            self.kind = self.kind.max(Kind::Integer);
            self.integers.add(i);
            if let Some(sum) = self.sum.as_mut() {
                *sum += i as f64;
            } else {
                // Any u64 count of i64 observations fits an i128 sum.
                self.total += i as i128;
            }
            i as f64
        } else if let Some(x) = s.parse::<f64>().ok().filter(|x| x.is_finite()) {
            self.kind = Kind::Float;
            *self.sum.get_or_insert(self.total as f64) += x;
            x
        } else {
            self.kind = Kind::Text;
            return;
        };
        self.samples.add(x);
        self.reals.add(x);
        if spec.median {
            self.values.push(x);
        }
    }

    fn combine(&mut self, mut other: State) {
        self.kind = self.kind.max(other.kind);
        self.missing += other.missing;
        self.size.merge(other.size);
        self.strings.merge(other.strings);
        self.integers.merge(other.integers);
        self.reals.merge(other.reals);
        if self.sum.is_some() || other.sum.is_some() {
            self.sum = Some(
                self.sum.unwrap_or(self.total as f64) + other.sum.unwrap_or(other.total as f64),
            );
        } else {
            self.total += other.total;
        }
        if self.samples.len() == 0 {
            self.samples = other.samples;
        } else if other.samples.len() != 0 {
            self.samples.merge(other.samples);
        }
        self.values.append(&mut other.values);
        for (field, count) in other.counts {
            *self.counts.entry(field).or_default() += count;
        }
    }

    fn summary(mut self, spec: Options) -> Result<Column, String> {
        let numeric = matches!(self.kind, Kind::Float | Kind::Integer);
        if numeric
            && (!self.samples.mean().is_finite()
                || !self.samples.variance().is_finite()
                || self.sum.is_some_and(|x| !x.is_finite()))
        {
            return Err("statistical overflow".into());
        }
        fn format<T: ToString>(x: &T) -> Arc<[u8]> {
            x.to_string().into_bytes().into()
        }
        let (kind, min, max, sum) = match self.kind {
            Kind::Empty => ("empty", None, None, None),
            Kind::Integer => (
                "integer",
                self.integers.min().map(format),
                self.integers.max().map(format),
                Some(self.total.to_string()),
            ),
            Kind::Float => (
                "float",
                self.reals.min().map(format),
                self.reals.max().map(format),
                self.sum.map(|v| v.to_string()),
            ),
            Kind::Text | Kind::Bytes => (
                if self.kind == Kind::Bytes {
                    "bytes"
                } else {
                    "text"
                },
                self.strings.min().cloned(),
                self.strings.max().cloned(),
                None,
            ),
        };
        let mut mode = None;
        let mut top = 1;
        for (value, &count) in &self.counts {
            if count > top {
                mode = Some(value.clone());
                top = count;
            } else if count == top {
                mode = None;
            }
        }
        Ok(Column {
            p_kind: kind.into(),
            p_count: self.size.len() as u64,
            p_missing: self.missing,
            p_min_length: self.size.min().copied(),
            p_max_length: self.size.max().copied(),
            p_minimum: min,
            p_maximum: max,
            p_sum: sum,
            p_mean: numeric.then(|| self.samples.mean()),
            p_variance: numeric.then(|| self.samples.variance()),
            p_stddev: numeric.then(|| self.samples.stddev()),
            p_median: if numeric && spec.median {
                median(&mut self.values)
            } else {
                None
            },
            p_mode: mode,
            p_distinct: spec.counts.then_some(self.counts.len() as u64),
        })
    }
}

#[derive(Clone)]
struct Data {
    rows: u64,
    cells: Vec<State>,
}

#[derive(Clone)]
pub struct Table {
    columns: RvList<u64>,
    options: Options,
    data: Arc<Mutex<Data>>,
}

impl Table {
    fn new(columns: RvList<u64>, options: Options) -> Result<Self, String> {
        if columns.len() > 65536 {
            return Err("at most 65536 columns may be tracked".into());
        }
        let data = Data {
            rows: 0,
            cells: vec![State::default(); columns.len()],
        };
        Ok(Self {
            columns,
            options,
            data: Arc::new(Mutex::new(data)),
        })
    }

    fn snapshot(&self) -> Result<Data, String> {
        Ok(self.data.lock().map_err(|e| e.to_string())?.clone())
    }
}

pub async fn rv_table(
    columns: RvList<u64>,
    zeros: bool,
    median: bool,
    counts: bool,
) -> Result<Table, String> {
    Table::new(
        columns,
        Options {
            summarize: true,
            zeros,
            median,
            counts,
            trim: false,
            skip_empty: false,
        },
    )
}

pub async fn rv_histograms(
    columns: RvList<u64>,
    trim: bool,
    skip_empty: bool,
) -> Result<Table, String> {
    Table::new(
        columns,
        Options {
            summarize: false,
            zeros: false,
            median: false,
            counts: true,
            trim,
            skip_empty,
        },
    )
}

pub fn rv_accumulate(table: Table, rows: Rows) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        // Reject short rows before adding any samples from this batch.
        if let Some(max) = table.columns.elements().max() {
            if rows.elements().any(|row| max >= row.len() as u64) {
                return Err(format!("missing column {max} in statistics batch"));
            }
        }
        let mut data = table.data.lock().map_err(|e| e.to_string())?;
        data.rows = data
            .rows
            .checked_add(rows.len() as u64)
            .ok_or("too many rows")?;
        for row in rows.elements() {
            for (column, cell) in table.columns.elements().zip(&mut data.cells) {
                cell.add(row.element(column), table.options);
            }
        }
        Ok(())
    }))
}

pub fn rv_merge(tables: RvList<Table>) -> TaskFuture<Result<Table, String>> {
    Box::pin(worker(move || {
        let mut entries = tables.elements();
        let first = entries.next().ok_or("no tables to merge")?;
        // Never hold two locks. A repeated handle represents a second copy.
        let mut data = first.snapshot()?;
        for table in entries {
            if table.columns != first.columns || table.options != first.options {
                return Err("cannot combine different statistics selections or options".into());
            }
            let other = table.snapshot()?;
            data.rows = data.rows.checked_add(other.rows).ok_or("too many rows")?;
            for (a, b) in data.cells.iter_mut().zip(other.cells) {
                a.combine(b);
            }
        }
        Ok(Table {
            columns: first.columns,
            options: first.options,
            data: Arc::new(Mutex::new(data)),
        })
    }))
}

pub fn rv_ranked(
    table: Table,
    slot: u64,
    ascending: bool,
    limit: u64,
) -> TaskFuture<Result<RvList<Frequency>, String>> {
    Box::pin(worker(move || {
        if !table.options.counts {
            return Err("frequency tracking was disabled".into());
        }
        let mut items = {
            let data = table.data.lock().map_err(|e| e.to_string())?;
            let cell = data
                .cells
                .get(usize::try_from(slot).map_err(|_| "invalid column slot")?)
                .ok_or("invalid column slot")?;
            cell.counts
                .iter()
                .map(|(key, &count)| Frequency {
                    p_value: key.clone(),
                    p_count: count,
                })
                .collect::<Vec<_>>()
        };
        let order = |a: &Frequency, b: &Frequency| {
            let cmp = if ascending {
                a.p_count.cmp(&b.p_count)
            } else {
                b.p_count.cmp(&a.p_count)
            };
            cmp.then_with(|| a.p_value.cmp(&b.p_value))
        };
        if limit > 0 && limit < items.len() as u64 {
            items.select_nth_unstable_by(limit as usize, order);
            items.truncate(limit as usize);
        }
        items.sort_unstable_by(order);
        Ok(RvList::new(items))
    }))
}

// CPU-heavy medians can run concurrently, with bounded work in flight and
// deterministic output order. Use one shared pool across simultaneous calls.
pub fn rv_describe(table: Table, jobs: u64) -> TaskFuture<Result<RvList<Column>, String>> {
    Box::pin(worker(move || {
        if !table.options.summarize {
            return Err("histograms do not track numeric summaries".into());
        }
        let data = table.snapshot()?;
        let spec = table.options;
        let capacity = num_cpus::get().clamp(1, 16);
        let jobs = if jobs == 0 {
            capacity
        } else {
            jobs.min(capacity as u64) as usize
        };
        if jobs == 1 || data.cells.len() < 2 || data.rows < 1024 {
            return data
                .cells
                .into_iter()
                .map(|s| s.summary(spec))
                .collect::<Result<Vec<_>, _>>()
                .map(RvList::new);
        }
        static POOL: OnceLock<ThreadPool> = OnceLock::new();
        let pool = POOL.get_or_init(|| ThreadPool::with_name("rustv-stats".into(), capacity));
        let mut cells = data.cells.into_iter();
        let mut result = Vec::with_capacity(cells.len());
        while cells.len() > 0 {
            let (tx, rx) = crossbeam_channel::bounded(jobs);
            for (i, cell) in cells.by_ref().take(jobs).enumerate() {
                let tx = tx.clone();
                pool.execute(move || {
                    let _ = tx.send((i, cell.summary(spec)));
                });
            }
            drop(tx);
            let mut completed: Vec<_> = rx.iter().collect();
            completed.sort_unstable_by_key(|pair| pair.0);
            for (_, column) in completed {
                result.push(column?);
            }
        }
        if result.len() != table.columns.len() {
            return Err("statistics worker did not finish".into());
        }
        Ok(RvList::new(result))
    }))
}
