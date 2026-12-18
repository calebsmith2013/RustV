// SPDX-License-Identifier: GPL-3.0-only
//! Build x86-64 raw-dylib import archives with the SDK's host LLD.
//! Accept the argument subset used by rustc's Windows GNU backend.
#![forbid(unsafe_code)]

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

struct Definition(PathBuf);

impl Drop for Definition {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn invalid(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why)
}

fn definition(input: &Path, dll: &OsStr, output: &Path) -> io::Result<Definition> {
    let name = dll
        .to_str()
        .filter(|s| {
            !s.is_empty() && !s.contains(['"', '/', '\\', ':']) && !s.chars().any(char::is_control)
        })
        .ok_or_else(|| invalid("expected a DLL filename"))?;
    let exports = fs::read(input)?;
    if !exports.starts_with(b"EXPORTS\n") {
        return Err(invalid("expected a rustc EXPORTS definition"));
    }
    // Rustc supplies the DLL name separately. Give LLD a private definition
    // beside the output so the original input and current directory stay intact.
    let path = output.with_extension(format!("rustv-{}.def", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    let result = Definition(path);
    writeln!(file, "LIBRARY \"{name}\"")?;
    file.write_all(&exports)?;
    Ok(result)
}

fn option(prefix: &str, path: &OsStr) -> OsString {
    let mut arg = OsString::from(prefix);
    arg.push(path);
    arg
}

fn inputs(args: &[OsString]) -> io::Result<(&Path, &OsStr, &Path)> {
    let mut source = None;
    let mut dll = None;
    let mut output = None;
    let mut x64 = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| invalid("missing option value"))
        };
        match arg.to_str() {
            Some("-d") if source.is_none() => source = Some(Path::new(value()?)),
            Some("-D") if dll.is_none() => dll = Some(value()?.as_os_str()),
            Some("-l") if output.is_none() => output = Some(Path::new(value()?)),
            Some("-m") if !x64 && value()? == "i386:x86-64" => x64 = true,
            Some("-f") if value()? == "--64" => {}
            Some("--temp-prefix") => {
                value()?;
            }
            Some("--no-leading-underscore") => {}
            _ => return Err(invalid("unsupported x86-64 dlltool option")),
        }
    }
    match (source, dll, output) {
        (Some(input), Some(name), Some(out)) if x64 => Ok((input, name, out)),
        _ => Err(invalid("expected -d INPUT -D DLL -l OUTPUT -m i386:x86-64")),
    }
}

fn main() -> io::Result<ExitCode> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (input, dll, output) = inputs(&args)?;
    let def = definition(input, dll, output)?;
    let linker = env::var_os("RUSTV_PACK_DLL_LLD").ok_or_else(|| invalid("missing SDK LLD"))?;
    let status = Command::new(linker)
        .args(["-flavor", "link", "/lib", "/machine:x64"])
        .arg(option("/def:", def.0.as_os_str()))
        .arg(option("/out:", output.as_os_str()))
        .status()?;
    Ok(ExitCode::from(status.code().unwrap_or(1) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_compiler_arguments_without_splitting_paths() {
        let mut args = [
            "-d",
            "in folder/lib.def",
            "-D",
            "example.dll",
            "-l",
            "out folder/lib.lib",
            "-m",
            "i386:x86-64",
            "-f",
            "--64",
            "--no-leading-underscore",
            "--temp-prefix",
            "temp folder/lib",
        ]
        .map(OsString::from);
        let (source, name, output) = inputs(&args).unwrap();
        assert_eq!(source, Path::new("in folder/lib.def"));
        assert_eq!(name, "example.dll");
        assert_eq!(output, Path::new("out folder/lib.lib"));
        assert!(inputs(&args[..12]).is_err());
        args[7] = "i386".into();
        assert!(inputs(&args).is_err());
    }

    #[test]
    fn preserve_ordinals_and_remove_only_the_private_copy() {
        let dir = env::temp_dir().join(format!("dlltool test {}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let original = dir.join("input.def");
        let out = dir.join("output.lib");
        let exports = "EXPORTS\none\ntwo @9 NONAME\n";
        fs::write(&original, exports).unwrap();
        assert!(definition(&original, OsStr::new("bad\nname"), &out).is_err());
        let def = definition(&original, OsStr::new("two words.dll"), &out).unwrap();
        let copy = def.0.clone();
        assert_eq!(
            fs::read_to_string(&copy).unwrap(),
            format!("LIBRARY \"two words.dll\"\n{exports}")
        );
        assert!(definition(&original, OsStr::new("collision.dll"), &out).is_err());
        drop(def);
        assert!(!copy.exists());
        assert_eq!(fs::read_to_string(&original).unwrap(), exports);
        fs::remove_file(original).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
