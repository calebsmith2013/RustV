// SPDX-License-Identifier: GPL-3.0-only
//! Collect RustV statement hits across isolated test processes. A line counts
//! once per test case, even if several statements or tasks execute it.
use super::{check_output, launch, parser::Probe, workspace, Result};
use std::collections::BTreeMap;
use std::ffi::OsString;
#[cfg(not(rv_scanner))]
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
    in_trial: bool,
}

struct Decision {
    line: usize,
    column: usize,
    kind: &'static str,
    arms: Vec<Line>,
}

#[cfg(not(rv_scanner))]
impl Decision {
    fn label(&self, index: usize) -> String {
        match (self.kind, index) {
            ("if", 0) => "if true".into(),
            ("if", _) => "if false".into(),
            ("?", 0) => "? continue".into(),
            ("?", _) => "? propagate".into(),
            _ => format!("match arm {}", index + 1),
        }
    }
}

#[derive(Default)]
struct Source {
    lines: BTreeMap<usize, Line>,
    decisions: BTreeMap<usize, Decision>,
}

pub(super) struct Coverage {
    files: BTreeMap<PathBuf, Source>,
    count: usize,
    trials: bool,
    lcov: Option<PathBuf>,
    minimum: Option<u64>,
    branch_minimum: Option<u64>,
    pub complete: bool,
}

// SDK modules are emitted separately and can share a source. Give a
// probe the same label in every copy. Only the private contract build
// selects core and SDL inputs, never the surrounding host or the test harness.
pub(super) fn begin(coverage: Option<&Coverage>, file: &Path) -> Option<(usize, Vec<Probe>)> {
    if let Some(c) = coverage {
        return c.files.contains_key(file).then(|| (c.count, Vec::new()));
    }
    let path = file.to_str()?;
    #[cfg(rv_scanner)]
    if !super::scanner::rv_source_probe_input(path.into()) {
        return None;
    }
    #[cfg(not(rv_scanner))]
    {
        let file = path.strip_suffix(".rv")?;
        let stem = file.strip_prefix("core/").or_else(|| {
            file.strip_prefix("stdlib/sdl/src/").filter(|name| !name.contains('/'))
        })?;
        if !stem.split('/').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        }) {
            return None;
        }
    }
    let inputs = std::env::var("RUSTV_CONTRACT_SDK").ok()?;
    inputs.split_ascii_whitespace().any(|name| name == path).then(|| (0, Vec::new()))
}

// Resolve all locations with the same Unicode column rules as assertions.
// Probes at the end of a source have no following token.
#[cfg(rv_scanner)]
fn probe_sites(source: &str, starts: &[usize], probes: &[Probe]) -> super::scanner::RvList<(u64, u64)> {
    super::scanner::rv_source_positions(
        probes.len() as u64,
        |i| starts.get(probes[i as usize].pos).copied().unwrap_or(source.len()) as u64,
        |i| u64::from(source.as_bytes()[i as usize]),
    )
}

#[cfg(not(rv_scanner))]
fn location(source: &str, starts: &[usize], breaks: &[usize], probe: &Probe) -> (usize, usize) {
    let offset = starts.get(probe.pos).copied().unwrap_or(source.len());
    let line = 1 + breaks.partition_point(|&i| i < offset);
    if probe.branch.is_none() {
        return (line, 0);
    }
    let start = if line == 1 { 0 } else { breaks[line - 2] + 1 };
    (line, source[start..offset].chars().count() + 1)
}

#[cfg(rv_scanner)]
pub(super) fn sdk_module(
    file: &Path,
    source: &str,
    starts: &[usize],
    positions: Vec<Probe>,
    items: String,
) -> String {
    super::scanner::rv_source_probe_module(
        items, file.display().to_string(), probe_sites(source, starts, &positions),
        |i| positions[i as usize].branch.map(|(kind, arm)| (kind.into(), arm as u64)),
        |value| format!("{value:?}"),
    )
}

#[cfg(not(rv_scanner))]
pub(super) fn sdk_module(
    file: &Path,
    source: &str,
    starts: &[usize],
    positions: Vec<Probe>,
    mut items: String,
) -> String {
    let breaks: Vec<_> = source.match_indices('\n').map(|(i, _)| i).collect();
    let labels: Vec<_> = positions.iter().map(|probe| {
        let (line, column) = location(source, starts, &breaks, probe);
        let path = file.display();
        match probe.branch {
            Some((kind, arm)) => format!("{path}:{line}:{column}:{kind}:{arm}"),
            None => format!("{path}:{line}"),
        }
    }).collect();
    // The runner reads the generated table before compiling the isolated
    // SDK. A branch that never runs must still appear in the denominator.
    writeln!(items, r#"
#[inline(never)]
fn __rustv_hit(id: usize) {{
    use ::std::sync::atomic::AtomicU8;
    static SEEN: [AtomicU8; {n}] = [const {{ AtomicU8::new(0) }}; {n}];
    static SDK_SITES: [&str; {n}] = {labels:?};
    ::rustv_std::prelude::contract_probes::site(&SEEN[id], SDK_SITES[id]);
}}"#, n = labels.len()).unwrap();
    items
}

impl Coverage {
    pub(super) fn new(
        sources: &[PathBuf],
        production: usize,
        lcov: Option<OsString>,
        threshold: Option<OsString>,
        branch_threshold: Option<OsString>,
    ) -> Result<Self> {
        #[cfg(rv_scanner)]
        let parse = |threshold: Option<OsString>| super::scanner::rv_report_minimum(
            threshold.map(|v| v.into_string().unwrap_or_default()),
        );
        #[cfg(not(rv_scanner))]
        let parse = |threshold: Option<OsString>| {
            threshold
                .map(|value| {
                    value
                        .to_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .filter(|&n| n <= 100)
                        .ok_or("choose a minimum coverage percentage from 0 to 100")
                })
                .transpose()
        };
        let minimum = parse(threshold)?;
        let branch_minimum = parse(branch_threshold)?;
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
            .map(|file| (file.clone(), Source::default()))
            .collect();
        Ok(Self {
            files,
            count: 0,
            trials: std::env::var("RUSTV_CONTRACT_PROBES").as_deref() == Ok("1"),
            lcov,
            minimum,
            branch_minimum,
            complete: true,
        })
    }

    pub fn merge(&mut self, member: Self) -> Result<()> {
        // Each process uses its own probe indices. Merge only the resolved
        // source counters, never append hit vectors from separate binaries.
        for (path, source) in member.files {
            if self.files.insert(path.clone(), source).is_some() {
                return Err(format!(
                    "duplicate workspace coverage source {}",
                    path.display()
                ));
            }
        }
        Ok(())
    }

    pub(super) fn register(
        &mut self,
        file: &Path,
        source: &str,
        starts: &[usize],
        positions: Vec<Probe>,
    ) {
        let entry = self.files.get_mut(file).unwrap();
        #[cfg(rv_scanner)]
        let locations = probe_sites(source, starts, &positions).into_vec().into_iter()
            .map(|(line, column)| (line as usize, column as usize));
        #[cfg(not(rv_scanner))]
        let breaks: Vec<_> = source.match_indices('\n').map(|(i, _)| i).collect();
        #[cfg(not(rv_scanner))]
        let locations = positions.iter().map(|probe| location(source, starts, &breaks, probe));
        for (probe, (line, column)) in positions.iter().zip(locations) {
            let Probe { pos, branch } = *probe;
            if let Some((kind, arm)) = branch {
                let decision = entry.decisions.entry(pos).or_insert_with(|| Decision {
                    line, column, kind, arms: Vec::new(),
                });
                if decision.arms.len() <= arm {
                    decision.arms.resize_with(arm + 1, Line::default);
                }
                decision.arms[arm].probes.push(self.count);
            } else {
                entry.lines.entry(line).or_default().probes.push(self.count);
            }
            self.count += 1;
        }
    }

    pub(super) fn runtime(&self, code: &mut String) {
        #[cfg(not(rv_scanner))]
        {
            writeln!(code, "const __RUSTV_PROBES: usize = {};", self.count).unwrap();
            // Only the measured contract SDK exposes the phase marker.
            let trial = if self.trials {
                "Some(::rustv_std::prelude::contract_probes::active)"
            } else {
                "None"
            };
            writeln!(code, "const __RUSTV_TRIAL: Option<fn() -> bool> = {trial};").unwrap();
        }
        // A per-case bitmap records that a line ran during trials, but
        // loses which input was active. Only the contract runner asks
        // for live locations. Branch probes have no source line entry.
        let mut locations = Vec::new();
        if self.trials {
            locations.resize(self.count, ("", 0));
            for (file, source) in &self.files {
                let Some(name) = file.to_str() else { continue };
                #[cfg(not(rv_scanner))]
                if name.contains(['\r', '\n']) {
                    continue;
                }
                for (&number, line) in &source.lines {
                    for &id in &line.probes {
                        locations[id] = (name, number);
                    }
                }
            }
        }
        #[cfg(rv_scanner)]
        code.push_str(&super::scanner::rv_source_probe_harness(
            self.count as u64, self.trials,
            |i| {
                let (name, line) = locations[i as usize];
                (name.to_owned(), line as u64)
            },
            |value| format!("{value:?}"),
        ));
        #[cfg(not(rv_scanner))]
        writeln!(
            code,
            "const __RUSTV_INPUT_LINES: &[(&str, usize)] = &{locations:?};"
        )
        .unwrap();
        code.push_str(include_str!("test_hits.rs"));
    }

    pub(super) fn collect(&mut self, path: &Path, trace: Option<(&str, &Path)>) -> Result<()> {
        let mut hits = Vec::new();
        fs::File::open(path)
            .and_then(|file| file.take(self.count as u64 + 1).read_to_end(&mut hits))
            .map_err(|e| format!("missing test coverage data: {e}"))?;
        #[cfg(rv_scanner)]
        {
            use super::scanner;
            scanner::rv_report_bitmap(self.count as u64, hits.len() as u64, self.trials,
                                      |i| u64::from(hits[i as usize]))?;
            let update = |line: &mut Line| {
                let (tests, sampled, mark) = scanner::rv_report_probe(
                    line.probes.len() as u64, self.trials, line.tests as u64, line.in_trial,
                    |i| u64::from(hits[line.probes[i as usize]]),
                );
                line.tests = tests as usize;
                line.in_trial = sampled;
                mark
            };
            for (file, source) in &mut self.files {
                if let Some((name, root)) = trace {
                    let mut lines = source.lines.iter_mut();
                    scanner::rv_report_case_hits(
                        name.into(), || file.strip_prefix(root).unwrap_or(file).display().to_string(),
                        || lines.next().map(|(&line, probes)| (line as u64, update(probes))),
                        |row| println!("{row}"),
                    );
                } else {
                    for line in source.lines.values_mut() {
                        update(line);
                    }
                }
                for arm in source.decisions.values_mut().flat_map(|d| &mut d.arms) {
                    update(arm);
                }
            }
        }
        #[cfg(not(rv_scanner))]
        {
            let maximum = if self.trials { 2 } else { 1 };
            if hits.len() != self.count || hits.iter().any(|&n| n > maximum) {
                return Err("invalid test coverage data".into());
            }
            // Report each case while its probes are available. Retain only
            // aggregate counts across tests, even for a large workspace.
            let reached = |line: &Line| line.probes.iter().any(|&id| hits[id] != 0);
            for (file, source) in &mut self.files {
                let mut covered = Vec::new();
                let mut sampled = Vec::new();
                for (&number, line) in &mut source.lines {
                    if reached(line) {
                        line.tests += 1;
                        if trace.is_some() {
                            covered.push(number);
                            if self.trials && line.probes.iter().any(|&id| hits[id] == 2) {
                                sampled.push(number);
                            }
                        }
                    }
                }
                for arm in source.decisions.values_mut().flat_map(|d| &mut d.arms) {
                    if reached(arm) {
                        arm.tests += 1;
                        if self.trials && !arm.in_trial {
                            arm.in_trial = arm.probes.iter().any(|&id| hits[id] == 2);
                        }
                    }
                }
                if let Some((test, root)) = trace {
                    if !covered.is_empty() {
                        let name = file.strip_prefix(root).unwrap_or(file).display();
                        println!("covered  {test}  {name}  {}", ranges(&covered));
                        if !sampled.is_empty() {
                            println!("sampled  {test}  {name}  {}", ranges(&sampled));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn save_report(&self, report: &str) -> Result<()> {
        if let Some(output) = &self.lcov {
            check_report(output)?;
            let work = launch::Work::new(output.parent().unwrap_or(Path::new(".")))?;
            let staged = work.0.join("coverage.info");
            fs::write(&staged, report)
                .and_then(|_| fs::rename(&staged, output))
                .map_err(|e| format!("cannot save {}: {e}", output.display()))?;
        }
        Ok(())
    }

    #[cfg(rv_scanner)]
    pub(super) fn report(&self, root: &Path) -> Result<()> {
        use super::scanner::{self, RvList, rv_TestDecision, rv_TestTotals};
        let mut report = String::new();
        let mut totals = rv_TestTotals(0, 0, 0, 0);
        println!("RustV line coverage");
        for (file, source) in &self.files {
            let name = file.strip_prefix(root).unwrap_or(file).display().to_string();
            let lines = source.lines.iter()
                .map(|(&line, row)| (line as u64, row.tests as u64)).collect();
            let decisions = source.decisions.values().map(|decision| {
                let arms = decision.arms.iter().map(|arm| (arm.tests as u64, arm.in_trial)).collect();
                rv_TestDecision(decision.line as u64, decision.column as u64, decision.kind.into(), RvList::new(arms))
            }).collect();
            totals = scanner::rv_report_coverage_file(
                totals, name, RvList::new(lines), RvList::new(decisions), self.trials, self.lcov.is_some(),
                |line| println!("{line}"),
                || std::path::absolute(file).map_err(|e| e.to_string())?
                    .into_os_string().into_string().map_err(|_| "LCOV requires single-line UTF-8 source paths".into()),
                |rows| {
                    report.push_str(HEADER);
                    report.push_str(&rows);
                },
            )?;
        }
        scanner::rv_report_coverage_totals(
            totals, self.minimum, self.branch_minimum,
            |n, total| format!("{:.2}", n as f64 * 100.0 / total as f64),
            |line| println!("{line}"),
            || self.save_report(&report),
        )
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn report(&self, root: &Path) -> Result<()> {
        let mut report = String::new();
        let (mut covered, mut total) = (0usize, 0usize);
        println!("RustV line coverage");
        let (mut branches, mut taken) = (0usize, 0usize);
        for (file, entry) in &self.files {
            let lines = &entry.lines;
            if lines.is_empty() && entry.decisions.is_empty() {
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
            let label = if missed.is_empty() {
                String::new()
            } else {
                format!("  missed {}", ranges(&missed))
            };
            println!("  {name}  {hits}/{}{label}", lines.len());
            let mut records = String::new();
            let (mut found, mut hit, mut sampled) = (0usize, 0usize, 0usize);
            for (block, decision) in entry.decisions.values().enumerate() {
                let reached = decision.arms.iter().any(|arm| arm.tests > 0);
                for (arm, outcome) in decision.arms.iter().enumerate() {
                    found += 1;
                    if outcome.tests != 0 {
                        hit += 1;
                        if outcome.in_trial {
                            sampled += 1;
                        } else if self.trials {
                            println!(
                                "    {}:{}  example only {}  {block},{arm}",
                                decision.line,
                                decision.column,
                                decision.label(arm)
                            );
                        }
                    } else {
                        println!(
                            "    {}:{}  missed {}",
                            decision.line,
                            decision.column,
                            decision.label(arm)
                        );
                    }
                    if self.lcov.is_some() {
                        let tests = if reached {
                            outcome.tests.to_string()
                        } else {
                            "-".into()
                        };
                        writeln!(records, "BRDA:{},{block},{arm},{tests}", decision.line).unwrap();
                    }
                }
            }
            if self.trials {
                // Distinguish a fully sampled file from an older driver
                // without trial outcome reporting. Keep LCOV unchanged.
                println!("    trial outcomes {sampled}/{found}");
            }
            branches += found;
            taken += hit;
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
                report.push_str(&records);
                writeln!(
                    report,
                    "BRF:{found}\nBRH:{hit}\nLF:{}\nLH:{hits}\nend_of_record",
                    lines.len()
                )
                .unwrap();
            }
        }
        if total == 0 {
            return Err("no executable RustV lines outside the test cases".into());
        }
        println!(
            "Total  {covered}/{total} lines ({:.2}%)",
            covered as f64 * 100.0 / total as f64
        );
        if branches > 0 {
            println!(
                "Total  {taken}/{branches} branches ({:.2}%)",
                taken as f64 * 100.0 / branches as f64
            );
        }
        self.save_report(&report)?;
        if let Some(required) = self.branch_minimum {
            if (taken as u128) * 100 < (branches as u128) * required as u128 {
                return Err(format!("branch coverage below the required {required}%"));
            }
        }
        if let Some(required) = self.minimum {
            if (covered as u128) * 100 < (total as u128) * required as u128 {
                return Err(format!("coverage below the required {required}%"));
            }
        }
        Ok(())
    }
}

#[cfg(not(rv_scanner))]
fn ranges(numbers: &[usize]) -> String {
    let mut parts = Vec::new();
    let mut rest = numbers;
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
    parts.join(", ")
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
