// LLD is dynamically linked. Start it with the installed SDK's loader and LLVM.
use std::{env, io, os::unix::process::CommandExt, process::Command};

fn launch() -> io::Result<()> {
    let executable = env::current_exe()?;
    let backend = executable.parent().ok_or(io::ErrorKind::NotFound)?;
    let libs = env::join_paths([backend.join("lib"), backend.join("native")])
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let error = Command::new(backend.join("native/ld-linux-x86-64.so.2"))
        .arg("--library-path")
        .arg(libs)
        .arg(backend.join("lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"))
        .args(env::args_os().skip(1))
        .exec();
    Err(error)
}
fn main() {
    if let Err(error) = launch() {
        eprintln!("RustV linker: {error}");
        std::process::exit(1);
    }
}
