// SPDX-License-Identifier: GPL-3.0-only
//! MinGW GNU linker adapter. Keep all rustc object and search paths, but
//! replace GCC's runtime selection with the installed UCRT and LLVM archives.
#![forbid(unsafe_code)]
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn replaced(arg: &str) -> bool {
    matches!(
        arg,
        "-lgcc" | "-lgcc_eh" | "-lmingw32" | "-lmingwex" | "-lmsvcrt" | "-l:libpthread.a"
    )
}

fn filtered(contents: &str) -> String {
    // rustc supplies one escaped argument per line. Keep the original
    // escaping, including quoted paths on Windows hosts.
    contents
        .split_inclusive('\n')
        .filter(|line| {
            let arg = line.trim_end_matches(['\r', '\n']);
            let value = arg
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(arg);
            !replaced(value)
        })
        .collect()
}

struct Responses(Vec<PathBuf>);

impl Responses {
    fn copy(&mut self, path: &Path) -> io::Result<PathBuf> {
        let input = fs::read_to_string(path)?;
        let file =
            path.with_extension(format!("rustv-{}-{}.rsp", std::process::id(), self.0.len()));
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)?;
        self.0.push(file.clone());
        output.write_all(filtered(&input).as_bytes())?;
        Ok(file)
    }
}

impl Drop for Responses {
    fn drop(&mut self) {
        for file in &self.0 {
            let _ = fs::remove_file(file);
        }
    }
}

fn run() -> io::Result<ExitCode> {
    let exe = env::current_exe()?;
    let root = exe.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut linker = Command::new(env::var_os("RUSTV_NATIVE_LLD").ok_or(io::ErrorKind::NotFound)?);
    let mut responses = Responses(Vec::new());
    for arg in env::args_os().skip(1) {
        if let Some(value) = arg.to_str() {
            if replaced(value) {
                continue;
            }
            if let Some(file) = value.strip_prefix('@') {
                let response = responses.copy(Path::new(file))?;
                let mut name = std::ffi::OsString::from("@");
                name.push(response);
                linker.arg(name);
                continue;
            }
        }
        linker.arg(arg);
    }
    let mut libraries = Vec::new();
    for file in fs::read_dir(root)? {
        let file = file?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("api-ms-win-crt-") && name.ends_with(".lib") {
            libraries.push(file.path());
        }
    }
    if libraries.is_empty() {
        return Err(io::ErrorKind::NotFound.into());
    }
    libraries.sort_unstable();
    for name in [
        "crt2.obj",
        "windows-time.obj",
        "libmingw32.lib",
        "unwind.lib",
        "compiler_rt.lib",
        "shell32.lib",
        "advapi32.lib",
    ] {
        linker.arg(root.join(name));
    }
    let status = linker.args(libraries).status()?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|e| {
        eprintln!("RustV Windows linker: {e}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keep_objects_and_platform_libraries() {
        let args = "-flavor\ngnu\n-lmsvcrt\n-lgcc_s\n-l:libpthread.a\nobject\\ with\\ spaces.o\n-lkernel32\n";
        assert_eq!(
            filtered(args),
            "-flavor\ngnu\n-lgcc_s\nobject\\ with\\ spaces.o\n-lkernel32\n"
        );
    }
    #[test]
    fn keep_windows_quoting() {
        let args = "\"-lgcc_eh\"\r\n\"C:\\Folder with spaces\\a.o\"\r\n\"-lws2_32\"";
        assert_eq!(
            filtered(args),
            "\"C:\\Folder with spaces\\a.o\"\r\n\"-lws2_32\""
        );
    }
}
