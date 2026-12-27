// SPDX-License-Identifier: GPL-3.0-only
//! Native RustV entry points for standalone tools, SDL and Lantern applications.
use super::{check_output, driver_path, launch::Work, link, Libraries, LinkPlan, Result};
use std::{env, fs, path::{Path, PathBuf}, process::Command};

pub(super) struct Host {
    // All emitted modules must live through the final backend invocation.
    _work: Work,
    pub entry: PathBuf,
    #[cfg(portable_sdk)]
    inputs: Vec<PathBuf>,
}

fn collect(dir: &Path, inputs: &mut Vec<PathBuf>) -> Result<()> {
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = e.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            collect(&entry.path(), inputs)?;
        } else if kind.is_file() {
            inputs.push(entry.path());
        }
    }
    Ok(())
}

pub(super) fn lower(source: &Path, root: &str, output: &Path) -> Result<Host> {
    let mut inputs = Vec::new();
    let entry = if source.is_dir() {
        collect(source, &mut inputs)?;
        source.join(root)
    } else {
        inputs.push(source.to_path_buf());
        source.to_path_buf()
    };
    if entry.extension().is_none_or(|ext| ext != "rv") || !entry.is_file() {
        return Err(format!("expected a native RustV file or a directory containing {root}"));
    }
    let text = fs::read_to_string(&entry).map_err(|e| format!("{}: {e}", entry.display()))?;
    if text.lines().next() != Some("use rust native;") {
        return Err(format!("{}: a native RustV host must start with use rust native;", entry.display()));
    }
    for file in &inputs {
        check_output(file, output)?;
    }
    let work = Work::new(&env::temp_dir())?;
    let driver = driver_path()?;
    let importer = driver.with_file_name(format!("rustv-import{}", env::consts::EXE_SUFFIX));
    let mut project = Command::new(&importer);
    project.arg("--project").env("RUSTV_PROJECT_COMPILER", &driver);
    let emitted = if source.is_dir() {
        let modules = work.0.join("modules");
        let status = project.arg("emit").arg(source).arg("-o").arg(&modules)
            .arg("--modules-only").status().map_err(|e| format!("cannot run {}: {e}", importer.display()))?;
        if !status.success() {
            return Err(format!("could not lower native modules in {}", source.display()));
        }
        modules.join(root).with_extension("rs")
    } else {
        let result = project.arg("lower").arg(source).output()
            .map_err(|e| format!("cannot run {}: {e}", importer.display()))?;
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr).into_owned());
        }
        let path = work.0.join(root).with_extension("rs");
        fs::write(&path, result.stdout).map_err(|e| e.to_string())?;
        path
    };
    Ok(Host {
        _work: work, entry: emitted,
        #[cfg(portable_sdk)]
        inputs,
    })
}

pub(super) fn standalone(
    source: &Path, output: &Path, optimize: bool, tests: bool, engine: bool,
    #[cfg(portable_sdk)] options: &super::targets::Options,
) -> Result<()> {
    let driver = driver_path()?;
    let sdk = driver.parent().ok_or("missing compiler directory")?;
    let host = lower(source, "main.rv", output)?;
    let libraries = Libraries { sdk_only: true, synchronous: true, lantern: engine, ..Default::default() };
    // Use the ordinary SDK backend, platform linker, output staging and
    // target checks. A native main needs no generated portable entry point.
    let plan = LinkPlan {
        #[cfg(portable_sdk)]
        portable: options,
        input: source, code: "", libraries: &libraries,
        partition: false, incremental: None, checking: false, optimize,
        native: false, host: true, host_tests: tests, game_entry: Some(&host.entry),
        shared: false, with_engine: false, interface: None,
    };
    #[cfg(portable_sdk)]
    {
        let sources: Vec<_> = host.inputs.iter().map(|p| (p.as_path(), String::new())).collect();
        options.build(sdk, output, &sources, &plan, |library, target, staged| {
            link(&plan, library, staged, target)
        })
    }
    #[cfg(not(portable_sdk))]
    link(&plan, sdk, output, false, #[cfg(bundled_driver)] None)
}
