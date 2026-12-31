// SPDX-License-Identifier: GPL-3.0-only
//! Keep repeatable benchmark measurements separate from arbitrary case output.
use super::{json, launch, workspace, Result};
#[cfg(rv_scanner)]
use super::scanner::{self, rv_BenchReport as Report, RvList};
#[cfg(rv_scanner)]
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};

pub(super) const USAGE: &str = "usage: rustv bench [PROJECT | SOURCE...] [--filter TEXT] [--list | --history] [--iterations N] [--samples N] [--save NAME] [--compare NAME [--max-regression PERCENT]]";
pub(super) const RESULT: &str = "RUSTV_BENCH_RESULT";
const MAX_SIZE: u64 = 16 * 1024 * 1024;

#[cfg(not(rv_scanner))]
#[path = "benchmark_seed.rs"]
mod seed;
#[cfg(not(rv_scanner))]
pub(super) use self::seed::{history, Options};
#[cfg(not(rv_scanner))]
use self::seed::Report;

fn host() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

fn filename(directory: &Path, name: &str) -> PathBuf {
    directory.join(format!("bench-{name}.json"))
}

// Validate the destination before consulting the baseline. Recheck
// with create_new on publication, including for a dangling symlink.
fn paths(root: &Path, name: Option<String>, compare: bool) -> Result<(PathBuf, Option<PathBuf>)> {
    let directory = if name.is_some() || compare {
        workspace::artifact_dir(root, "benchmarks", false)?
    } else {
        PathBuf::new()
    };
    let save = name.map(|s| filename(&directory, &s));
    if let Some(path) = &save {
        if path.symlink_metadata().is_ok() {
            return Err(format!(
                "{} already exists. Choose a new benchmark name",
                path.display()
            ));
        }
    }
    Ok((directory, save))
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
    #[cfg(rv_scanner)]
    let report = json::parse(&bytes)
        .and_then(|data| scanner::rv_timing_decode(data, usize::MAX as u64));
    #[cfg(not(rv_scanner))]
    let report = Report::decode(&bytes);
    report.map_err(|e| format!("invalid benchmark {}: {e}", path.display()))
}

fn timings(name: &str, file: &Path) -> Result<String> {
    let mut data = String::new();
    fs::File::open(file)
        .and_then(|f| f.take(4096).read_to_string(&mut data))
        .map_err(|e| format!("{name}: missing benchmark timings: {e}"))?;
    Ok(data)
}

fn persist(root: &Path, path: &Path, data: &str) -> Result<()> {
    workspace::artifact_dir(root, "benchmarks", true)?;
    let mut file = fs::File::create_new(path)
        .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    if let Err(e) = file
        .write_all(data.as_bytes())
        .and_then(|_| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(format!("cannot save {}: {e}", path.display()));
    }
    println!("Saved {}", path.display());
    Ok(())
}

#[cfg(rv_scanner)]
pub(super) struct Options(scanner::rv_BenchOptions);

#[cfg(rv_scanner)]
impl Options {
    pub(super) fn parse(args: &mut Vec<OsString>) -> Result<Self> {
        scanner::rv_timing_options(|option| {
            launch::option(args, &option).map(|item| item.map(|s| s.into_string().unwrap_or_default()))
        }).map(Self)
    }

    pub(super) fn configured(&self) -> bool {
        self.0.p_save.is_some() || self.0.p_compare.is_some() || self.0.p_samples.is_some()
    }

    pub(super) fn plan<'a>(
        self,
        root: &Path,
        iterations: Option<u64>,
        names: impl Iterator<Item = &'a String>,
    ) -> Result<Plan> {
        let options = self.0;
        let (directory, save) = paths(root, options.p_save.clone(), options.p_compare.is_some())?;
        let mut names = names.cloned();
        let run = scanner::rv_timing_plan(
            include_str!("../VERSION").trim().into(), host(), options, iterations,
            || RvList::new(names.by_ref().collect()),
            |name| read(&filename(&directory, &name)),
            |line| println!("{line}"),
        )?;
        Ok(Plan { run: Some(run), save })
    }
}

#[cfg(rv_scanner)]
pub(super) fn history(root: &Path) -> Result<()> {
    let directory = workspace::artifact_dir(root, "benchmarks", false)?;
    let mut files = directory.exists().then(|| fs::read_dir(&directory))
        .transpose().map_err(|e| e.to_string())?;
    scanner::rv_timing_history(
        || files.as_mut().and_then(|entries| entries.next()).transpose()
            .map(|value| value.map(|item| item.file_name().into_string().unwrap_or_default()))
            .map_err(|e| e.to_string()),
        |name| read(&filename(&directory, &name)),
        |line| println!("{line}"),
    )
}

#[cfg(rv_scanner)]
pub(super) struct Plan {
    // Transfer ownership during a record update so the case map
    // stays unique. The RustV collector returns it even on bad input.
    run: Option<scanner::rv_BenchRun>,
    save: Option<PathBuf>,
}

#[cfg(rv_scanner)]
impl Plan {
    pub(super) fn samples(&self) -> usize {
        self.run.as_ref().unwrap().p_samples as usize
    }

    pub(super) fn iterations(&self) -> u64 {
        self.run.as_ref().unwrap().p_iterations
    }

    pub(super) fn record(&mut self, name: &str, file: &Path) -> Result<()> {
        let data = timings(name, file)?;
        let (run, line) = scanner::rv_timing_record(self.run.take().unwrap(), name.into(), data);
        self.run = Some(run);
        println!("{}", line?);
        Ok(())
    }

    pub(super) fn finish(self, root: &Path) -> Result<()> {
        let data = scanner::rv_timing_finish(self.run.unwrap(), self.save.is_some(), MAX_SIZE)?;
        if let (Some(path), Some(data)) = (self.save, data) {
            persist(root, &path, &data)?;
        }
        Ok(())
    }
}
