// SPDX-License-Identifier: GPL-3.0-only
//! Retain native input paths and resolve installed check targets.
use super::{capabilities::Target, Result};
use std::ffi::OsString;

pub(super) struct Options {
    pub inputs: Vec<OsString>,
    pub library: bool,
    pub fast: bool,
    pub workspace: bool,
    pub target: Option<Target>,
}

#[cfg(rv_scanner)]
pub(super) fn take(mut args: Vec<OsString>, json: bool) -> Result<Options> {
    use super::{capabilities::USAGE, scanner};
    let flags = super::launch::option_words(&args);
    let mut target = None;
    let plan = scanner::rv_check_plan(flags, json, USAGE.into(), |i| {
        let name = args[i as usize].to_str().ok_or(USAGE)?;
        target = Some(Target::named(name)?);
        Ok(())
    })?;
    let inputs = plan.p_inputs.as_slice().iter()
        .map(|&i| std::mem::take(&mut args[i as usize]))
        .collect();
    Ok(Options {
        inputs, library: plan.p_library, fast: plan.p_fast, workspace: plan.p_workspace, target,
    })
}

#[cfg(not(rv_scanner))]
pub(super) fn take(mut args: Vec<OsString>, json: bool) -> Result<Options> {
    use super::{watch::take as remove, workspace::Group};
    let mut library = !json && remove(&mut args, "--lib");
    let target = Target::take(&mut args)?;
    let fast = remove(&mut args, "--fast") || target.is_some();
    if json {
        if !fast || !remove(&mut args, "--json") {
            return Err("use rustv check --fast --json for structured source diagnostics".into());
        }
        library = remove(&mut args, "--lib");
    }
    let workspace = Group::requested(&args);
    if !workspace && args.iter().any(|a| a != "--locked" && a.as_encoded_bytes().starts_with(b"-")) {
        return Err(if json {
            "usage: rustv check --fast --json [--lib] [--locked] [PROJECT | SOURCE...]"
        } else {
            "usage: rustv1 check [--fast] [--lib] [--locked] [--incremental-dir DIR] PROJECT"
        }.into());
    }
    Ok(Options { inputs: args, library, fast, workspace, target })
}
