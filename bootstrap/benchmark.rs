// SPDX-License-Identifier: GPL-3.0-only
//! Keep repeatable benchmark measurements separate from arbitrary case output.
use super::{json, launch, workspace, Result};
#[cfg(rv_scanner)]
use super::scanner::{self, RvList};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write;
use std::fs;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};

pub(super) const USAGE: &str = "usage: rustv bench [PROJECT | SOURCE...] [--filter TEXT] [--list | --history] [--iterations N] [--samples N] [--save NAME] [--compare NAME [--max-regression PERCENT]]";
pub(super) const RESULT: &str = "RUSTV_BENCH_RESULT";
#[cfg(not(rv_scanner))]
const FORMAT: &str = "rustv-bench-1";
const MAX_SIZE: u64 = 16 * 1024 * 1024;
const MAX_SAMPLES: usize = 101;

fn host() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

#[cfg(rv_scanner)]
fn valid(name: &str) -> bool {
    scanner::rv_timing_label(name.into(), true, false)
}

#[cfg(not(rv_scanner))]
fn valid(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn name(args: &mut Vec<OsString>, option: &str) -> Result<Option<String>> {
    launch::option(args, option)?
        .map(|arg| {
            arg.into_string()
                .ok()
                .filter(|s| valid(s) && !s.starts_with('-'))
                .ok_or_else(|| {
                    format!(
                        "{option} needs a name of 1 to 64 letters, digits, underscores or hyphens"
                    )
                })
        })
        .transpose()
}

fn filename(directory: &Path, name: &str) -> PathBuf {
    directory.join(format!("bench-{name}.json"))
}

pub(super) struct Options {
    save: Option<String>,
    compare: Option<String>,
    samples: Option<usize>,
    regression: Option<u64>,
}

impl Options {
    pub(super) fn parse(args: &mut Vec<OsString>) -> Result<Self> {
        let save = name(args, "--save")?;
        let compare = name(args, "--compare")?;
        let samples = launch::option(args, "--samples")?
            .map(|n| {
                n.to_str()
                    .and_then(|s| s.parse().ok())
                    .filter(|n| (1..=MAX_SAMPLES).contains(n))
                    .ok_or("choose 1 to 101 samples")
            })
            .transpose()?;
        let regression = launch::option(args, "--max-regression")?
            .map(|n| {
                n.to_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|n| *n <= 1_000_000)
                    .ok_or("choose a whole regression percentage from 0 to 1000000")
            })
            .transpose()?;
        if regression.is_some() && compare.is_none() {
            return Err("--max-regression needs --compare".into());
        }
        Ok(Self {
            save,
            compare,
            samples,
            regression,
        })
    }

    pub(super) fn configured(&self) -> bool {
        self.save.is_some() || self.compare.is_some() || self.samples.is_some()
    }

    pub(super) fn plan<'a>(
        self,
        root: &Path,
        iterations: Option<u64>,
        names: impl Iterator<Item = &'a String>,
    ) -> Result<Plan> {
        let directory = if self.save.is_some() || self.compare.is_some() {
            workspace::artifact_dir(root, "benchmarks", false)?
        } else {
            PathBuf::new()
        };
        let save = self.save.map(|s| filename(&directory, &s));
        if let Some(path) = &save {
            if path.symlink_metadata().is_ok() {
                return Err(format!(
                    "{} already exists. Choose a new benchmark name",
                    path.display()
                ));
            }
        }
        let baseline = self.compare.map(|name| {
            let previous = read(&filename(&directory, &name))?;
            #[cfg(not(rv_scanner))]
            {
                if previous.host != host() {
                    return Err(format!("benchmark {name} used {}, current host is {}", previous.host, host()));
                }
                if iterations.is_some_and(|n| n != previous.iterations)
                    || self.samples.is_some_and(|n| n != previous.samples) {
                    return Err(format!("benchmark {name} used {} iterations and {} samples. Omit those options to reuse its settings", previous.iterations, previous.samples));
                }
                for case in names {
                    if !previous.cases.contains_key(case) {
                        return Err(format!("benchmark {name} has no measurement for {case}"));
                    }
                }
                println!("Comparing with {name} (RustV {}, {})", previous.version, previous.host);
            }
            #[cfg(rv_scanner)]
            {
                let message = scanner::rv_timing_compare(
                    name, previous.host.clone(), host(), previous.iterations, previous.samples as u64,
                    iterations, self.samples.map(|n| n as u64), RvList::new(names.cloned().collect()),
                    |key| previous.cases.contains_key(&key),
                )?;
                println!("{message} (RustV {}, {})", previous.version, previous.host);
            }
            Ok::<_, String>(previous)
        }).transpose()?;
        let current = Report {
            version: include_str!("../VERSION").trim().into(),
            host: host(),
            samples: self
                .samples
                .or_else(|| baseline.as_ref().map(|b| b.samples))
                .unwrap_or(5),
            iterations: iterations
                .or_else(|| baseline.as_ref().map(|b| b.iterations))
                .unwrap_or(100),
            cases: BTreeMap::new(),
        };
        Ok(Plan {
            current,
            baseline,
            save,
            limit: self.regression,
            regressions: Vec::new(),
        })
    }
}

struct Report {
    version: String,
    host: String,
    iterations: u64,
    samples: usize,
    cases: BTreeMap<String, Vec<u64>>,
}

impl Report {
    #[cfg(rv_scanner)]
    fn encode(&self) -> String {
        let rows = self.cases.iter().map(|(name, times)| {
            (name.clone(), RvList::new(times.clone()))
        }).collect();
        scanner::rv_timing_encode(scanner::rv_BenchReport(
            self.version.clone(), self.host.clone(), self.iterations,
            self.samples as u64, RvList::new(rows),
        ))
    }

    #[cfg(rv_scanner)]
    fn decode(data: &[u8]) -> Result<Self> {
        let report = scanner::rv_timing_decode(json::parse(data)?, usize::MAX as u64)?;
        Ok(Self {
            version: report.p_version,
            host: report.p_host,
            iterations: report.p_iterations,
            samples: report.p_samples as usize,
            cases: report.p_cases.into_vec().into_iter().map(|(key, times)| {
                (key, times.into_vec())
            }).collect(),
        })
    }
}

#[cfg(not(rv_scanner))]
impl Report {
    fn encode(&self) -> String {
        let mut data = format!(
            "{{\"format\":\"{FORMAT}\",\"version\":{},\"host\":{},\"iterations\":{},\"samples\":{},\"cases\":[",
            json::quote(&self.version), json::quote(&self.host), self.iterations, self.samples);
        for (index, (name, elapsed)) in self.cases.iter().enumerate() {
            if index != 0 {
                data.push(',');
            }
            write!(
                data,
                "\n{{\"name\":{},\"elapsed_ns\":{:?}}}",
                json::quote(name),
                elapsed
            )
            .unwrap();
        }
        data.push_str("\n]}\n");
        data
    }

    fn decode(data: &[u8]) -> Result<Self> {
        let report = json::parse(data)?;
        if report.field("format")?.text()? != FORMAT {
            return Err("unknown benchmark format".into());
        }
        let host = report.field("host")?.text()?.to_owned();
        let version = report.field("version")?.text()?.to_owned();
        let iterations = report.field("iterations")?.uint()? as u64;
        let samples = report.field("samples")?.uint()?;
        if ![&host, &version].iter().all(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+' | b'_'))
        }) || !(1..=MAX_SAMPLES).contains(&samples)
            || !(1..=10_000_000).contains(&iterations)
        {
            return Err("invalid benchmark settings".into());
        }
        let mut cases = BTreeMap::new();
        for case in report.field("cases")?.list()? {
            let name = case.field("name")?.text()?;
            let elapsed = case
                .field("elapsed_ns")?
                .list()?
                .iter()
                .map(|n| Ok(n.uint()? as u64))
                .collect::<Result<Vec<_>>>()?;
            if elapsed.len() != samples
                || middle(&elapsed) == (0, 0)
                || name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_'))
                || cases.insert(name.to_owned(), elapsed).is_some()
            {
                return Err("invalid or duplicate benchmark measurements".into());
            }
        }
        if cases.is_empty() {
            return Err("empty benchmark".into());
        }
        Ok(Self {
            version,
            host,
            iterations,
            samples,
            cases,
        })
    }
}

fn read(path: &Path) -> Result<Report> {
    let error = |e| format!("{}: {e}", path.display());
    let meta = path.symlink_metadata().map_err(error)?;
    if !meta.is_file() || meta.len() > MAX_SIZE {
        return Err(format!(
            "expected a regular benchmark report up to 16 MiB at {}",
            path.display()
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(MAX_SIZE + 1).read_to_end(&mut bytes))
        .map_err(error)?;
    if bytes.len() as u64 > MAX_SIZE {
        return Err("benchmark report exceeds 16 MiB".into());
    }
    Report::decode(&bytes).map_err(|e| format!("invalid benchmark {}: {e}", path.display()))
}

pub(super) fn history(root: &Path) -> Result<()> {
    let directory = workspace::artifact_dir(root, "benchmarks", false)?;
    let mut names = Vec::new();
    if directory.exists() {
        for entry in fs::read_dir(&directory).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let file = entry.file_name();
            if let Some(name) = file
                .to_str()
                .and_then(|s| s.strip_prefix("bench-"))
                .and_then(|s| s.strip_suffix(".json"))
                .filter(|s| valid(s))
            {
                names.push(name.to_owned());
            }
        }
    }
    if names.is_empty() {
        println!("No saved benchmarks. Use rustv bench --save NAME.");
    }
    names.sort();
    for name in names {
        let report = read(&filename(&directory, &name))?;
        println!(
            "{name}  RustV {}  {}  {} samples × {} iterations",
            report.version, report.host, report.samples, report.iterations
        );
        for (case, elapsed) in &report.cases {
            let (a, b) = middle(elapsed);
            let nanos = (a as u128 + b as u128) as f64 / (2.0 * report.iterations as f64);
            println!("  {case}  {nanos:.2} ns/iteration");
        }
    }
    Ok(())
}

// Sum the pair in u128 only for display and for the seed's comparison.
// The staged comparison uses the same samples without a floating conversion.
#[cfg(rv_scanner)]
fn middle(values: &[u64]) -> (u64, u64) {
    scanner::rv_timing_middle(RvList::new(values.to_owned()))
}

#[cfg(not(rv_scanner))]
fn middle(values: &[u64]) -> (u64, u64) {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    (sorted[(sorted.len() - 1) / 2], sorted[sorted.len() / 2])
}

pub(super) struct Plan {
    current: Report,
    baseline: Option<Report>,
    save: Option<PathBuf>,
    limit: Option<u64>,
    regressions: Vec<String>,
}

impl Plan {
    pub(super) fn samples(&self) -> usize {
        self.current.samples
    }
    pub(super) fn iterations(&self) -> u64 {
        self.current.iterations
    }

    pub(super) fn record(&mut self, name: &str, file: &Path) -> Result<()> {
        let mut data = String::new();
        fs::File::open(file)
            .and_then(|f| f.take(4096).read_to_string(&mut data))
            .map_err(|e| format!("{name}: missing benchmark timings: {e}"))?;
        #[cfg(rv_scanner)]
        let (elapsed, pair) = {
            let (values, pair) = scanner::rv_timing_timings(
                name.into(), data, self.samples() as u64,
            )?;
            (values.into_vec(), pair)
        };
        #[cfg(not(rv_scanner))]
        let (elapsed, pair) = {
            let elapsed = data
                .split_whitespace()
                .map(str::parse::<u64>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| format!("{name}: invalid benchmark timings"))?;
            if elapsed.len() != self.samples() {
                return Err(format!("{name}: incomplete benchmark timings"));
            }
            let pair = middle(&elapsed);
            if pair == (0, 0) {
                return Err(format!(
                    "{name}: increase --iterations to exceed clock resolution"
                ));
            }
            (elapsed, pair)
        };
        let now = pair.0 as u128 + pair.1 as u128;
        let per_iteration = now as f64 / (2.0 * self.iterations() as f64);
        let mut description = format!(
            "{name}: {per_iteration:.2} ns/iteration (median of {} samples × {} iterations)",
            self.samples(),
            self.iterations()
        );
        if let Some(baseline) = &self.baseline {
            let prior = middle(&baseline.cases[name]);
            let old = prior.0 as u128 + prior.1 as u128;
            let percent = 100.0 * (now as f64 / old as f64 - 1.0);
            write!(description, "  {percent:+.2}%").unwrap();
            #[cfg(rv_scanner)]
            let over = self.limit.is_some_and(|limit| scanner::rv_timing_over(pair, prior, limit));
            #[cfg(not(rv_scanner))]
            let over = self.limit.is_some_and(|limit| now * 100 > old * (100 + limit as u128));
            if over {
                self.regressions.push(name.to_owned());
            }
        }
        println!("{description}");
        self.current.cases.insert(name.to_owned(), elapsed);
        Ok(())
    }

    pub(super) fn finish(self, root: &Path) -> Result<()> {
        if !self.regressions.is_empty() {
            return Err(format!(
                "benchmark regression over {}% in {}",
                self.limit.unwrap(),
                self.regressions.join(", ")
            ));
        }
        if let Some(path) = self.save {
            let data = self.current.encode();
            if data.len() as u64 > MAX_SIZE {
                return Err("benchmark report exceeds 16 MiB".into());
            }
            workspace::artifact_dir(root, "benchmarks", true)?;
            let mut file = fs::File::create_new(&path)
                .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
            if let Err(e) = file
                .write_all(data.as_bytes())
                .and_then(|_| file.sync_all())
            {
                drop(file);
                let _ = fs::remove_file(&path);
                return Err(format!("cannot save {}: {e}", path.display()));
            }
            println!("Saved {}", path.display());
        }
        Ok(())
    }
}
