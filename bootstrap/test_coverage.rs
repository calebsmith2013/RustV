// SPDX-License-Identifier: GPL-3.0-only
//! Collect RustV statement hits across isolated test processes. A line counts
//! once per test case, even if several statements or tasks execute it.
use super::{check_output, launch, workspace, Result};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Write;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub(super) const HITS: &str = "RUSTV_TEST_COVERAGE";
const HEADER: &str = "TN:RustV\n";

#[derive(Default)]
struct Line {
    probes: Vec<usize>,
    tests: usize,
}

pub(super) struct Coverage {
    files: BTreeMap<PathBuf, BTreeMap<usize, Line>>,
    count: usize,
    lcov: Option<PathBuf>,
    minimum: Option<u64>,
}

impl Coverage {
    pub(super) fn new(
        sources: &[PathBuf],
        production: usize,
        lcov: Option<OsString>,
        threshold: Option<OsString>,
    ) -> Result<Self> {
        let minimum = threshold
            .map(|value| {
                value
                    .to_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .filter(|&n| n <= 100)
                    .ok_or("choose a minimum coverage percentage from 0 to 100")
            })
            .transpose()?;
        let lcov = lcov.map(PathBuf::from);
        if let Some(output) = &lcov {
            for file in sources {
                check_output(file, output)?;
            }
            check_report(output)?;
        }
        let files = sources[..production]
            .iter()
            .filter(|file| !workspace::test_file(file))
            .map(|file| (file.clone(), BTreeMap::new()))
            .collect();
        Ok(Self {
            files,
            count: 0,
            lcov,
            minimum,
        })
    }

    pub(super) fn begin(&self, file: &Path) -> Option<(usize, Vec<usize>)> {
        self.files
            .contains_key(file)
            .then(|| (self.count, Vec::new()))
    }

    pub(super) fn register(
        &mut self,
        file: &Path,
        source: &str,
        starts: &[usize],
        positions: Vec<usize>,
    ) {
        let lines = self.files.get_mut(file).unwrap();
        let breaks: Vec<_> = source.match_indices('\n').map(|(i, _)| i).collect();
        for pos in positions {
            let offset = starts.get(pos).copied().unwrap_or(source.len());
            let line = 1 + breaks.partition_point(|&i| i < offset);
            lines.entry(line).or_default().probes.push(self.count);
            self.count += 1;
        }
    }

    pub(super) fn runtime(&self, code: &mut String) {
        writeln!(code, "const __RUSTV_PROBES: usize = {};", self.count).unwrap();
        code.push_str(include_str!("test_hits.rs"));
    }

    pub(super) fn collect(&mut self, path: &Path) -> Result<()> {
        let mut hits = Vec::new();
        fs::File::open(path)
            .and_then(|file| file.take(self.count as u64 + 1).read_to_end(&mut hits))
            .map_err(|e| format!("missing test coverage data: {e}"))?;
        if hits.len() != self.count || hits.iter().any(|&n| n > 1) {
            return Err("invalid test coverage data".into());
        }
        for lines in self.files.values_mut() {
            for line in lines.values_mut() {
                if line.probes.iter().any(|&id| hits[id] == 1) {
                    line.tests += 1;
                }
            }
        }
        Ok(())
    }

    pub(super) fn report(&self, root: &Path) -> Result<()> {
        let mut report = String::new();
        let (mut covered, mut total) = (0usize, 0usize);
        println!("RustV line coverage");
        for (file, lines) in &self.files {
            if lines.is_empty() {
                continue;
            }
            let name = file.strip_prefix(root).unwrap_or(file).display();
            let missed: Vec<_> = lines
                .iter()
                .filter(|(_, line)| line.tests == 0)
                .map(|(&n, _)| n)
                .collect();
            let hits = lines.len() - missed.len();
            total += lines.len();
            covered += hits;
            let label = ranges(&missed);
            println!("  {name}  {hits}/{}{label}", lines.len());
            if self.lcov.is_some() {
                let path = std::path::absolute(file).map_err(|e| e.to_string())?;
                let path = path
                    .to_str()
                    .filter(|s| !s.contains(['\r', '\n']))
                    .ok_or("LCOV requires single-line UTF-8 source paths")?;
                writeln!(report, "{HEADER}SF:{path}").unwrap();
                for (number, line) in lines {
                    writeln!(report, "DA:{number},{}", line.tests).unwrap();
                }
                writeln!(report, "LF:{}\nLH:{hits}\nend_of_record", lines.len()).unwrap();
            }
        }
        if total == 0 {
            return Err("no executable RustV lines outside the test cases".into());
        }
        println!(
            "Total  {covered}/{total} lines ({:.2}%)",
            covered as f64 * 100.0 / total as f64
        );
        if let Some(output) = &self.lcov {
            check_report(output)?;
            let work = launch::Work::new(output.parent().unwrap_or(Path::new(".")))?;
            let staged = work.0.join("coverage.info");
            fs::write(&staged, report)
                .and_then(|_| fs::rename(&staged, output))
                .map_err(|e| format!("cannot save {}: {e}", output.display()))?;
        }
        if let Some(required) = self.minimum {
            if (covered as u128) * 100 < (total as u128) * required as u128 {
                return Err(format!("coverage below the required {required}%"));
            }
        }
        Ok(())
    }
}

fn ranges(missed: &[usize]) -> String {
    let mut parts = Vec::new();
    let mut rest = missed;
    while let [first, tail @ ..] = rest {
        let mut end = *first;
        rest = tail;
        while rest.first() == Some(&(end + 1)) {
            end += 1;
            rest = &rest[1..];
        }
        parts.push(if end == *first {
            end.to_string()
        } else {
            format!("{first}-{end}")
        });
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("  missed {}", parts.join(", "))
    }
}

// Reports are often regenerated. Never replace an unrelated file or follow
// an output symlink, even if a test created one during the run.
fn check_report(path: &Path) -> Result<()> {
    let metadata = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
        Ok(metadata) => metadata,
    };
    if metadata.is_file() {
        let mut bytes = [0; HEADER.len()];
        if fs::File::open(path)
            .and_then(|mut f| f.read_exact(&mut bytes))
            .is_ok()
            && bytes == HEADER.as_bytes()
        {
            return Ok(());
        }
    }
    Err(format!("{} is not a RustV coverage report", path.display()))
}
