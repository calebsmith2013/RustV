// SPDX-License-Identifier: GPL-3.0-only
//! Map the resource compiler calls used by Cargo build scripts to the
//! standalone copy of Zig's resinator. Only the x86-64 GNU target uses it.
#![forbid(unsafe_code)]

use std::env;
use std::process::{Command, ExitCode};

const VERSION: &str = "GNU windres-compatible RustV adapter (Zig resinator, x86-64 COFF)";

fn options(args: &[String]) -> Result<Vec<String>, String> {
    let mut input = None;
    let mut output = None;
    let mut flags: Vec<String> = [
        "/:auto-includes",
        "none",
        "/:target",
        "x86_64",
        "/:output-format",
        "coff",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("missing value for {arg}"))
        };
        match arg.as_str() {
            "--input" | "-i" => {
                if input.replace(value()?).is_some() {
                    return Err("multiple resource inputs".into());
                }
            }
            "--output" | "-o" | "/fo" => {
                if output.replace(value()?).is_some() {
                    return Err("multiple resource outputs".into());
                }
            }
            "--include-dir" | "-I" | "/I" => flags.extend(["/I".into(), value()?.clone()]),
            "--define" | "-D" | "/D" => flags.extend(["/D".into(), value()?.clone()]),
            "--codepage" | "-c" | "/c" => flags.extend(["/c".into(), value()?.clone()]),
            "--output-format=coff" | "--target=pe-x86-64" => (),
            "-O" | "--output-format" if value()? == "coff" => (),
            "--target" | "-F"
                if matches!(value()?.as_str(), "pe-x86-64" | "x86_64-w64-mingw32") =>
            {
                ()
            }
            // On an MSVC build host, embed-resource supplies /fo and a final filename.
            _ if !arg.starts_with('-')
                && arg.to_ascii_lowercase().ends_with(".rc")
                && input.is_none() =>
            {
                input = Some(arg);
            }
            _ => {
                return Err(format!(
                    "unsupported resource option {arg}, set RC for a full resource compiler"
                ))
            }
        }
    }
    let input = input.ok_or("expected a resource input")?;
    let output = output.ok_or("expected a resource output")?;
    flags.extend(["/fo".into(), output.clone(), "--".into(), input.clone()]);
    Ok(flags)
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<_> = env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("-V" | "--version")) {
        println!("{VERSION}");
        return Ok(ExitCode::SUCCESS);
    }
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let runtime = exe.parent().ok_or("missing resource compiler directory")?;
    let compiler = runtime.join(format!("resinator{}", env::consts::EXE_SUFFIX));
    // Resinator expects a library directory even with automatic system
    // includes disabled. The project supplies all its own include paths.
    let status = Command::new(&compiler)
        .arg(runtime)
        .args(options(&args)?)
        .status()
        .map_err(|e| format!("{}: {e}", compiler.display()))?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|message| {
        eprintln!("RustV Windows resources: {message}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Vec<String>, String> {
        options(&args.iter().map(ToString::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn translate_host_conventions() {
        let unix = parse(&[
            "--input",
            "a b.rc",
            "--output-format=coff",
            "--output",
            "a.lib",
            "--include-dir",
            "a b",
            "-D",
            "APP=1",
        ])
        .unwrap();
        let gnu = parse(&[
            "--target",
            "pe-x86-64",
            "-O",
            "coff",
            "-i",
            "a b.rc",
            "-o",
            "a.lib",
            "-I",
            "a b",
            "-D",
            "APP=1",
        ])
        .unwrap();
        let msvc = parse(&["/fo", "a.lib", "/I", "a b", "/D", "APP=1", "a b.rc"]).unwrap();
        assert_eq!(unix, gnu);
        assert_eq!(unix, msvc);
        assert_eq!(
            &unix[6..],
            ["/I", "a b", "/D", "APP=1", "/fo", "a.lib", "--", "a b.rc"]
        );
    }

    #[test]
    fn reject_unsupported_modes() {
        for args in [
            &["-i", "a.rc", "-o", "a.lib", "--target", "pe-i386"][..],
            &["-i", "a.rc", "-o", "a.lib", "--output-format=res"],
            &["-i", "a.rc", "-o", "a.lib", "--preprocessor", "other"],
            &["-i", "a.rc", "-o"],
            &["-i", "a.rc", "-o", "a.lib", "b.rc"],
        ] {
            assert!(parse(args).is_err(), "accepted {args:?}");
        }
    }
}
