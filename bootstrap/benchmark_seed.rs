// SPDX-License-Identifier: GPL-3.0-only
// Reference implementation for the Rust seed. The self-hosted stages
// use compiler/benchmark_reports.rv and the same native file operations.
use super::{filename, host, json, launch, paths, persist, read, timings, workspace, Result, MAX_SIZE};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

const FORMAT: &str = "rustv-bench-1";
const MAX_SAMPLES: usize = 101;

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

pub(crate) struct Options {
    save: Option<String>,
    compare: Option<String>,
    samples: Option<usize>,
    regression: Option<u64>,
}

impl Options {
    pub(crate) fn parse(args: &mut Vec<OsString>) -> Result<Self> {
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

    pub(crate) fn configured(&self) -> bool {
        self.save.is_some() || self.compare.is_some() || self.samples.is_some()
    }

    pub(crate) fn plan<'a>(
        self,
        root: &Path,
        iterations: Option<u64>,
        names: impl Iterator<Item = &'a String>,
    ) -> Result<Plan> {
        let (directory, save) = paths(root, self.save, self.compare.is_some())?;
        let baseline = self.compare.map(|name| {
            let previous = read(&filename(&directory, &name))?;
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

pub(super) struct Report {
    version: String,
    host: String,
    iterations: u64,
    samples: usize,
    cases: BTreeMap<String, Vec<u64>>,
}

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

    pub(super) fn decode(data: &[u8]) -> Result<Self> {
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

pub(crate) fn history(root: &Path) -> Result<()> {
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

fn middle(values: &[u64]) -> (u64, u64) {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    (sorted[(sorted.len() - 1) / 2], sorted[sorted.len() / 2])
}

pub(crate) struct Plan {
    current: Report,
    baseline: Option<Report>,
    save: Option<PathBuf>,
    limit: Option<u64>,
    regressions: Vec<String>,
}

impl Plan {
    pub(crate) fn samples(&self) -> usize {
        self.current.samples
    }
    pub(crate) fn iterations(&self) -> u64 {
        self.current.iterations
    }

    pub(crate) fn record(&mut self, name: &str, file: &Path) -> Result<()> {
        let data = timings(name, file)?;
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
            let over = self.limit.is_some_and(|limit| now * 100 > old * (100 + limit as u128));
            if over {
                self.regressions.push(name.to_owned());
            }
        }
        println!("{description}");
        self.current.cases.insert(name.to_owned(), elapsed);
        Ok(())
    }

    pub(crate) fn finish(self, root: &Path) -> Result<()> {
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
            persist(root, &path, &data)?;
        }
        Ok(())
    }
}
