// SPDX-License-Identifier: GPL-3.0-only
// Cargo needs this script before it can read the RustV source tree.
// Keep its bootstrapped copy in bootstrap/gitbox.rs. The SDK export
// accepts the same stage zero and native adapter builder that Make uses.
use std::{env, fs, io};
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(command: &mut Command) -> io::Result<()> {
    let status = command.status()?;
    if !status.success() {
        return Err(io::Error::other(format!("{} exited with {status}", command.get_program().to_string_lossy())));
    }
    Ok(())
}

fn backend() -> Command {
    Command::new(env::var_os("RUSTC").expect("Cargo supplies the host compiler"))
}

fn executable(out: &Path, name: &str) -> PathBuf {
    out.join(format!("{name}{}", env::consts::EXE_SUFFIX))
}

// Build only the two host executables needed for source generation.
// A supplied worker may target another system. Never run it here.
fn bootstrap(root: &Path, out: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let seed = executable(out, "rustv0");
    let native = executable(out, "rustv-native");
    let module = out.join("native_builder.rs");
    run(backend().arg("--edition=2021").arg(root.join("bootstrap/compiler.rs")).arg("-o").arg(&seed))?;
    run(Command::new(&seed).current_dir(root).args(["emit-sync", "--inline",
        "tools/native/calls.rv", "tools/native/headers.rv",
        "tools/native/lower.rv", "tools/native/tokens.rv"]).arg("-o").arg(&module))?;
    run(backend().env("RUSTV_NATIVE_BUILDER", &module).arg("--edition=2021")
        .arg(root.join("bootstrap/native_builder.rs")).arg("-o").arg(&native))?;
    Ok((seed, native))
}

fn lower(native: &Path, source: &Path, target: &Path) -> io::Result<()> {
    // Inherit diagnostics, but do not replace the last module when a translation fails.
    let output = Command::new(native).arg(source).stderr(std::process::Stdio::inherit()).output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!("cannot lower {}", source.display())));
    }
    fs::write(target, output.stdout)
}

// Export the same guarded file and directory implementation as the SDK.
// A prebuilt worker must be installable before any RustV code can run.
fn temporary_sources(root: &Path, seed: &Path, native: &Path, src: &Path) -> io::Result<()> {
    let entries = [
        ("stdlib/temporary/lib.rv", "rustv_temp"),
        ("stdlib/temporary/anonymous.rv", "rustv_temp_anonymous"),
        ("stdlib/temporary/identity.rv", "rustv_temp_identity"),
        ("stdlib/temporary/named.rv", "rustv_temp_named"),
        ("stdlib/temporary/unix.rv", "rustv_temp_unix"),
        ("stdlib/modules/random/entropy.rv", "rustv_temp_entropy"),
        ("stdlib/modules/random/getentropy.rv", "rustv_temp_getentropy"),
        ("native/system/publish.rv", "rustv_temp_publish"),
        ("tests/programs/temporary/handles.rv", "rustv_temp_tests"),
    ];
    for (input, output) in entries {
        lower(native, &root.join(input), &src.join(format!("{output}.rs")))?;
    }
    run(Command::new(seed).current_dir(root).args(["emit-sync", "core/fs/file_identity.rv",
        "core/fs/temporary_unix.rv", "core/fs/unix_open.rv"]).arg("-o").arg(src.join("file_identity.rs")))
}

// Package a conventional Rust dependency for callers outside the checkout.
// This is also the exact source compiled by the in-tree compatibility tests.
fn generate(root: &Path, seed: &Path, native: &Path, dest: &Path) -> io::Result<()> {
    let client = root.join("ports/gitbox/compat");
    let shared = root.join("ports/gitbox/storage/host");
    let src = dest.join("src");
    let tests = dest.join("tests");
    fs::create_dir_all(&src)?;
    fs::create_dir_all(&tests)?;
    temporary_sources(root, seed, native, &src)?;
    let manifest = fs::read_to_string(client.join("Cargo.toml"))?;
    let (package, _) = manifest.split_once("# Source checkout only")
        .ok_or_else(|| io::Error::other("missing source targets in the Gitbox manifest"))?;
    let bootstrap = "build = \"../../../bootstrap/gitbox.rs\"";
    if package.lines().filter(|line| line.trim() == bootstrap).count() != 1 {
        return Err(io::Error::other("unexpected bootstrap in the Gitbox manifest"));
    }
    let package = package.lines().filter(|line| line.trim() != bootstrap).collect::<Vec<_>>().join("\n");
    fs::write(dest.join("Cargo.toml"), format!("{}\n", package.trim_end()))?;
    fs::copy(client.join("Cargo.lock"), dest.join("Cargo.lock"))?;
    fs::copy(root.join("ports/gitbox/LICENSE"), dest.join("LICENSE"))?;
    lower(native, &client.join("build.rv"), &dest.join("build.rs"))?;
    lower(native, &client.join("client.rv"), &src.join("lib.rs"))?;
    for name in ["archive","main","parquet_export","receipt_json","research","shards","worker"] {
        lower(native, &client.join(format!("src/{name}.rv")), &src.join(format!("{name}.rs")))?;
    }
    for name in ["filter_receipt","research_policy","shard_api"] {
        lower(native, &shared.join(format!("{name}.rv")), &src.join(format!("{name}.rs")))?;
    }
    for name in ["cli","exports","public_api"] {
        lower(native, &client.join(format!("tests/{name}.rv")), &tests.join(format!("{name}.rs")))?;
    }
    run(Command::new(seed).current_dir(root).args(["emit-sync","core/hash/digest_blocks.rv",
        "core/hash/sha1.rv","core/hash/sha256.rv"]).arg("-o").arg(src.join("digests.rs")))
}

fn main() -> io::Result<()> {
    let args = env::args_os().skip(1).map(PathBuf::from).collect::<Vec<_>>();
    if !args.is_empty() {
        if args.len() != 4 || args[0] != Path::new("--export") {
            return Err(io::Error::other("usage: gitbox-client --export SEED NATIVE NEW_DIRECTORY"));
        }
        fs::create_dir(&args[3])?;
        return generate(&env::current_dir()?, &args[1], &args[2], &args[3]);
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo supplies a private output directory"));
    let root = Path::new("../../..").canonicalize()?;
    for path in ["bootstrap", "compiler", "core", "tools/native", "VERSION",
        "stdlib/temporary", "stdlib/modules/random/entropy.rv", "stdlib/modules/random/getentropy.rv",
        "native/system/publish.rv", "tests/programs/temporary/handles.rv",
        "stdlib/modules/bindings.list", "ports/gitbox/storage/host", "ports/gitbox/compat/src",
        "ports/gitbox/compat/tests", "ports/gitbox/compat/client.rv", "ports/gitbox/compat/build.rv",
        "ports/gitbox/compat/Cargo.lock", "ports/gitbox/compat/Cargo.toml", "ports/gitbox/LICENSE"] {
        println!("cargo:rerun-if-changed={}", root.join(path).display());
    }
    let (seed, native) = bootstrap(&root, &out)?;
    let client = out.join("client");
    generate(&root, &seed, &native, &client)?;

    // Cargo resolves target paths before it runs this script. Reuse the
    // SDK entry points while retaining all three external test names.
    let src = client.join("src");
    fs::copy(src.join("lib.rs"), src.join("gitbox.rs"))?;
    fs::copy(src.join("main.rs"), src.join("pkg_gitbox.rs"))?;
    for name in ["cli","exports","public_api"] {
        fs::copy(client.join(format!("tests/{name}.rs")), src.join(format!("gitbox_test_{name}.rs")))?;
    }
    let build = executable(&out, "build-client");
    run(backend().env("CARGO_MANIFEST_DIR", &client).args(["--edition=2024","-Copt-level=1"])
        .arg(client.join("build.rs")).arg("-o").arg(&build))?;
    run(&mut Command::new(build))
}
