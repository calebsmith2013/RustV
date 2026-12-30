// SPDX-License-Identifier: GPL-3.0-only
//! A trace contains only relative scheduler times and explicit checkpoints.
//! Keep one copy per case and give each replay its own process and clock.
use super::{launch, Result};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

const HEADER: &str = "rustv-time-v1";
const LIMIT: u64 = 16 * 1024 * 1024;

pub(super) struct Plan {
    pub enabled: bool,
    record: Option<PathBuf>,
    replay: Option<PathBuf>,
    repeat: u32,
}

impl Plan {
    pub fn parse(args: &mut Vec<OsString>) -> Result<Self> {
        let record = launch::option(args, "--record-time")?.map(PathBuf::from);
        let replay = launch::option(args, "--replay-time")?.map(PathBuf::from);
        let repeat = launch::option(args, "--repeat")?;
        #[cfg(rv_scanner)]
        let (repeat, enabled) = {
            let (count, active, flag) = super::scanner::rv_clock_options(
                record.is_some(), replay.is_some(), repeat.map(|s| s.into_string().unwrap_or_default()),
                args.len() as u64, |i| args[i as usize] == "--virtual-time",
            )?;
            if let Some(i) = flag { args.remove(i as usize); }
            (count as u32, active)
        };
        #[cfg(not(rv_scanner))]
        let (repeat, enabled) = {
            if record.is_some() && replay.is_some() {
                return Err("choose either --record-time or --replay-time".into());
            }
            if repeat.is_some() && replay.is_none() {
                return Err("--repeat needs --replay-time".into());
            }
            let repeat = match repeat {
                Some(value) => value
                    .to_str()
                    .and_then(|s| s.parse().ok())
                    .filter(|n| (1..=10000).contains(n))
                    .ok_or("choose 1 to 10000 replays")?,
                None => 1,
            };
            let mut enabled = record.is_some() || replay.is_some();
            if let Some(index) = args.iter().position(|arg| arg == "--virtual-time") {
                args.remove(index);
                enabled = true;
            }
            (repeat, enabled)
        };
        Ok(Self {
            enabled,
            record,
            replay,
            repeat,
        })
    }

    pub fn traced(&self) -> bool {
        self.record.is_some() || self.replay.is_some()
    }

    pub fn start(&self) -> Result<Session> {
        let replay = self.replay.as_deref().map(load).transpose()?;
        let record = if let Some(path) = &self.record {
            let mut file = File::create_new(path)
                .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
            writeln!(file, "{HEADER}").map_err(|e| e.to_string())?;
            Some(file)
        } else {
            None
        };
        Ok(Session {
            record,
            replay,
            repeat: self.repeat,
        })
    }
}

fn load(path: &Path) -> Result<BTreeMap<String, String>> {
    let mut text = String::new();
    File::open(path)
        .and_then(|f| f.take(LIMIT + 1).read_to_string(&mut text))
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    #[cfg(rv_scanner)]
    { super::scanner::rv_clock_cases(text, HEADER.into(), LIMIT, 1024 * 1024).map(|m| m.into_map()) }
    #[cfg(not(rv_scanner))]
    decode(&text)
}

#[cfg(not(rv_scanner))]
fn decode(text: &str) -> Result<BTreeMap<String, String>> {
    let mut lines = text.lines();
    if text.len() as u64 > LIMIT || lines.next() != Some(HEADER) {
        return Err("expected a rustv-time-v1 trace up to 16 MiB".into());
    }
    let mut cases = BTreeMap::new();
    let mut current = None;
    for line in lines {
        if let Some(name) = line.strip_prefix("case ") {
            if name.is_empty() || cases.insert(name.to_owned(), String::new()).is_some() {
                return Err("empty or duplicate case in time trace".into());
            }
            current = Some(name);
        } else {
            let body = cases
                .get_mut(current.ok_or("missing time trace case")?)
                .unwrap();
            body.push_str(line);
            body.push('\n');
            if body.len() > 1024 * 1024 {
                return Err("time trace exceeds 1 MiB for this case".into());
            }
        }
    }
    Ok(cases)
}

pub(super) struct Session {
    record: Option<File>,
    replay: Option<BTreeMap<String, String>>,
    repeat: u32,
}

impl Session {
    pub fn run(
        &mut self,
        command: &mut Command,
        name: &str,
        scratch: &Path,
        index: usize,
    ) -> Result<ExitStatus> {
        command
            .env_remove("RUSTV_TIME_INPUT")
            .env_remove("RUSTV_TIME_OUTPUT");
        let path = scratch.join(format!("time-{index}"));
        if let Some(plan) = &self.replay {
            let events = plan
                .get(name)
                .ok_or_else(|| format!("time trace has no case {name}"))?;
            fs::write(&path, events).map_err(|e| e.to_string())?;
            command.env("RUSTV_TIME_INPUT", &path);
        }
        if self.record.is_some() {
            command.env("RUSTV_TIME_OUTPUT", &path);
        }
        let repeat = self.repeat;
        let mut invoke = || -> Result<ExitStatus> {
            let status = command
                .status()
                .map_err(|e| format!("cannot run {name}: {e}"))?;
            if let Some(output) = &mut self.record {
                let trace =
                    fs::read(&path).map_err(|e| format!("missing time trace for {name}: {e}"))?;
                let size = output.metadata().map_err(|e| e.to_string())?.len();
                #[cfg(rv_scanner)]
                let line = super::scanner::rv_clock_record(name.into(), size, trace.len() as u64, LIMIT)?;
                #[cfg(not(rv_scanner))]
                let line = {
                    let row = format!("case {name}\n");
                    if size > LIMIT || (row.len() + trace.len()) as u64 > LIMIT - size {
                        return Err("time trace exceeds 16 MiB".into());
                    }
                    row
                };
                output
                    .write_all(line.as_bytes())
                    .and_then(|_| output.write_all(&trace))
                    .map_err(|e| format!("cannot save time trace: {e}"))?;
            }
            Ok(status)
        };
        #[cfg(rv_scanner)]
        {
            let mut last = None;
            let message = super::scanner::rv_clock_rounds(name.into(), u64::from(repeat), || {
                let status = invoke()?;
                last = Some(status);
                Ok(status.success())
            })?;
            let status = last.ok_or("no time replay was run")?;
            if let Some(row) = message {
                if status.success() { println!("{row}"); } else { eprintln!("{row}"); }
            }
            Ok(status)
        }
        #[cfg(not(rv_scanner))]
        {
            for round in 1..=repeat {
                let status = invoke()?;
                if !status.success() {
                    if repeat > 1 {
                        eprintln!("{name} failed on replay {round}");
                    }
                    return Ok(status);
                }
                if round == repeat {
                    if repeat > 1 {
                        println!("replayed {name} {round} times");
                    }
                    return Ok(status);
                }
            }
            unreachable!()
        }
    }
}
