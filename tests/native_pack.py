# SPDX-License-Identifier: GPL-3.0-only
"""Build an edited native project with a moved pack and a fresh Cargo home."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from portable_sdk import check_target

ROOT = Path(__file__).resolve().parents[1]
KIT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "build"
TARGET = sys.argv[2] if len(sys.argv) > 2 else None
SUFFIX = ".exe" if os.name == "nt" else ""

# On Windows, a modified child PATH cannot select the executable for Popen.
# Inspect actual invocations on every host, including the compiler probes.
CHECK_BUNDLED = """
from pathlib import Path
import runpy, sys
sys.argv.pop(0)
tools = Path(sys.argv[sys.argv.index("--kit") + 1]) / "toolchain/rust/bin"
def check(event, args):
    if event == "subprocess.Popen":
        exe = Path(args[0])
        if exe.stem in ("cargo", "rustc"):
            assert exe == tools / exe.name, f"not the SDK executable: {exe}"
sys.addaudithook(check)
runpy.run_path(sys.argv[0], run_name="__main__")
"""


def write(path, text):
    path.parent.mkdir(exist_ok=True, parents=True)
    path.write_text(text, encoding="utf-8")


def replace_bytes(path, old, new):
    before = path.stat()
    data = path.read_bytes()
    assert old in data and len(old) == len(new)
    path.write_bytes(data.replace(old, new, 1))
    os.utime(path, ns=(before.st_atime_ns, before.st_mtime_ns))


def package(folder, name, extra, code):
    write(folder / "Cargo.toml", f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n{extra}')
    write(folder / "src/lib.rs", code)


with tempfile.TemporaryDirectory(prefix="RustV native packs ") as folder:
    box = Path(folder).resolve()
    root = box / "examples"
    user = root / "modules/tool"
    history = box / "history"
    env = dict(os.environ, CARGO_HOME=str(box / "cargo"), CARGO_NET_OFFLINE="true",
               DEP_COUNT_DATA_PRIVATE="ambient-value",
               RUSTV_BUILD_HISTORY=str(history), PYTHONDONTWRITEBYTECODE="1")
    for key in list(env):
        if "PKG_CONFIG_SYSROOT_DIR" in key:
            del env[key]
    write(root / "RustV.toml", "[workspace]\n")
    write(root / "Cargo.toml", """[workspace]
members = ["modules/*"]
exclude = ["vendor", "vendor/count", "vendor/add", "vendor/declare"]
resolver = "2"
[workspace.dependencies]
measure = { path = "vendor/count", package = "count" }
""")
    package(root / "vendor/add", "add", 'links = "provider"\n', "pub fn plus(a: u64) -> u64 { a + 1 }\n")
    # Some targets ship import archives under the dependency's own source.
    for name in ("imports/libplatform.a", "imports/platform.lib", "ignored/unused.a"):
        path = root / "vendor/add" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"!<arch>\n")
    write(root / "vendor/add/imports/notes.txt", "unrelated source")
    write(root / "vendor/add/build.rs", """fn main() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::create_dir_all(out.join("include/api")).unwrap();
    std::fs::write(out.join("include/api/example.h"), b"/* sample */").unwrap();
    std::fs::write(out.join("libexample.a"), b"!<arch>\\n").unwrap();
    std::fs::write(out.join("unselected.o"), b"scratch").unwrap();
    if std::env::var_os("RUSTV_TEST_UNEXPECTED_HEADER").is_some() {
        std::fs::write(out.join("include/ignored.txt"), b"scratch").unwrap();
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    let package = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rustc-link-search=native={}", package.join("imports").display());
    if let Some(path) = std::env::var_os("RUSTV_TEST_FOREIGN_DIR") {
        println!("cargo:rustc-link-search=native={}", std::path::Path::new(&path).display());
    }
    println!("cargo:libdir={}", out.display());
}
""")
    package(root / "vendor/count", "count", 'links = "count-data"\n[dependencies]\nadd = { path = "../add" }\n',
            "pub fn number() -> u64 { add::plus(5) }\n")
    write(root / "vendor/count/build.rs", """fn main() {
    use std::io::Write;
    let native = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let lib = std::path::PathBuf::from(std::env::var_os("DEP_PROVIDER_LIBDIR").unwrap());
    println!("cargo:include={}", lib.join("include").display());
    println!("cargo:libdir={}", lib.display());
    println!("cargo:archive={}", lib.join("libexample.a").display());
    std::fs::write(native.join("libmarker.a"), b"!<arch>\\n").unwrap();
    std::fs::write(native.join("ignored-private-data.txt"), b"fixture").unwrap();
    std::fs::write(native.join("settings.txt"), b"native data").unwrap();
    let index = format!("[{:?}]", native.join("settings.txt"));
    std::fs::write(native.join("index.json"), index).unwrap();
    println!("cargo:format=example");
    println!("cargo:settings={}", native.join("settings.txt").display());
    println!("cargo:index={}", native.join("index.json").display());
    if let Some(path) = std::env::var_os("RUSTV_TEST_OUTSIDE") {
        println!("cargo:outside={}", std::path::Path::new(&path).display());
    }
    println!("cargo:rustc-link-search=native={}", native.display());
    let target = std::env::var("TARGET").unwrap().replace('-', "_");
    let scoped = format!("PKG_CONFIG_SYSROOT_DIR_{target}");
    if let Some(root) = std::env::var_os(scoped).or_else(|| std::env::var_os("PKG_CONFIG_SYSROOT_DIR")) {
        let libdir = std::path::Path::new(&root).join("usr").join("lib");
        println!("cargo:rustc-link-search=native={}", libdir.display());
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true)
        .open(std::env::var("RUSTV_BUILD_HISTORY").unwrap()).unwrap();
    f.write_all(b"dependency\\n").unwrap();
}
""")
    package(root / "vendor/declare", "declare", "[lib]\nproc-macro = true\n", """
extern crate proc_macro;
#[proc_macro]
pub fn number(_: proc_macro::TokenStream) -> proc_macro::TokenStream {
    "3u64".parse().unwrap()
}
""")
    package(root / "modules/local", "local", "", "")
    write(root / "modules/local/build.rs", """fn main() {
    assert!(std::env::var_os("DEP_COUNT_DATA_FORMAT").is_none());
    assert!(std::env::var_os("DEP_COUNT_DATA_SETTINGS").is_none());
}
""")
    package(root / "modules/scalar", "scalar", '[dependencies]\nmeasure.workspace = true\n',
            "pub fn scale() -> u64 { measure::number() }\n")
    package(user, "sample-tool", """[dependencies]
measure.workspace = true
scalar = { path = "../scalar" }
local = { path = "../local" }
declare = { path = "../../vendor/declare", optional = true }
[build-dependencies]
measure.workspace = true
[features]
extra = ["dep:declare"]
""", """
#[link(name="rustv_test_platform", kind="static")]
extern "C" {}
#[cfg(feature="extra")]
pub fn value() -> u64 { scalar::scale() + declare::number!() }
#[cfg(not(feature="extra"))]
pub fn value() -> u64 { 0 }
""")
    write(user / "build.rs", """fn main() {
    assert_eq!(measure::number(), 6);
    let libraries = std::path::PathBuf::from(std::env::var_os("RUSTV_PACK_LIBS").unwrap());
    assert!(libraries.is_absolute());
    assert!(std::fs::read_dir(libraries.join("native")).unwrap()
        .any(|entry| entry.unwrap().path().join("platform.lib").is_file()));
    let dir = std::path::PathBuf::from(std::env::var_os("DEP_COUNT_DATA_LIBDIR").unwrap());
    assert_eq!(std::env::var_os("DEP_COUNT_DATA_INCLUDE").unwrap(), dir.join("include"));
    assert_eq!(std::env::var_os("DEP_COUNT_DATA_ARCHIVE").unwrap(), dir.join("libexample.a"));
    assert!(dir.join("libexample.a").is_file());
    assert_eq!(std::fs::read(dir.join("include/api/example.h")).unwrap(), b"/* sample */");
    assert!(!dir.join("unselected.o").exists());
    assert_eq!(std::env::var("DEP_COUNT_DATA_FORMAT").unwrap(), "example");
    let settings = std::env::var_os("DEP_COUNT_DATA_SETTINGS").unwrap();
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), "native data");
    let index = std::env::var_os("DEP_COUNT_DATA_INDEX").unwrap();
    assert_eq!(std::fs::read_to_string(index).unwrap(), format!("[{:?}]", settings));
    assert!(std::env::var_os("DEP_COUNT_DATA_PRIVATE").is_none());
    println!("cargo:rustc-env=LABEL={}", include_str!("../scalar/title.txt"));
}
""")
    write(root / "modules/scalar/title.txt", "answer")
    main = user / "src/main.rv"
    write(main, """use rust native;
mod math;
fn main() {
    println!("{} {}", env!("LABEL"), math::rustv::rv_next(sample_tool::value()));
}
""")
    policy = user / "src/math.rv"
    write(policy, "fn next(int n) -> int { return n + 1; }\n")
    # Cargo uses the staged .rs entry point to discover the binary.
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, env=env, check=True)

    def stage():
        cli = KIT / ("rustv1" + SUFFIX)
        return Path(subprocess.check_output([cli, "project", "stage", root], env=env, text=True).strip())

    source = stage()
    home = box / "clean home"
    output = box / "separate target"
    archive = box / "temporary pack"
    flags = ["--package", "sample-tool", "--features", "extra"]
    if env.get("RUSTV_TEST_BUNDLED"):
        flags.append("--bundled")
        if sys.platform == "darwin":
            # rustc warns but exits successfully if its child cannot load LLVM.
            env.pop("DYLD_LIBRARY_PATH", None)
            env.pop("DYLD_FALLBACK_LIBRARY_PATH", None)
            env["CARGO_PROFILE_DEV_STRIP"] = "debuginfo"
    if TARGET:
        flags += ["--target", TARGET]
        if env.get("RUSTV_TEST_SDK_ROOT"):
            flags += ["--sdk-root", env["RUSTV_TEST_SDK_ROOT"]]

    def invoke(action, expected=None, cache=None, project=False):
        script = KIT / "native_pack.py"
        if not script.is_file():
            script = ROOT / "tools/native_pack.py"
        if project:
            # Relative options must resolve in the caller's working directory.
            command = [KIT / ("rustv1" + SUFFIX), "project", action, root.name,
                       "--pack", archive.name, *flags]
        else:
            command = [sys.executable, script, action, source, "--kit", KIT, "--pack", archive, *flags]
        if not project and "--bundled" in flags:
            command[1:1] = ["-c", CHECK_BUNDLED]
        if action == "build":
            command += ["--target-dir", output]
        elif cache:
            command += ["--target-dir", cache]
        result = subprocess.run(command, cwd=box, env=env, capture_output=True, text=True, timeout=180)
        if env.get("RUSTV_TEST_BUNDLED") and sys.platform == "darwin":
            assert "rust-objcopy` failed" not in result.stderr, result.stderr
        if expected is None:
            assert result.returncode == 0, (result.stdout, result.stderr)
        else:
            assert result.returncode and expected in result.stderr, result.stderr

    external = box / "outside.txt"
    write(external, "unrelated file")
    env["RUSTV_TEST_FOREIGN_DIR"] = str(box)
    invoke("prepare", "PKG_CONFIG_SYSROOT_DIR")
    del env["RUSTV_TEST_FOREIGN_DIR"]
    assert not archive.exists()
    env["RUSTV_TEST_OUTSIDE"] = str(external)
    invoke("prepare", "unsupported build metadata file")
    del env["RUSTV_TEST_OUTSIDE"]
    assert not archive.exists()
    env["RUSTV_TEST_UNEXPECTED_HEADER"] = "1"
    invoke("prepare", "unsupported include tree entry")
    del env["RUSTV_TEST_UNEXPECTED_HEADER"]
    assert not archive.exists()
    sdk = box / "target libraries"
    write(sdk / "usr/lib/ignored-system.a", "must remain in the platform SDK")
    root_key = "PKG_CONFIG_SYSROOT_DIR" + ("_" + TARGET.replace("-", "_") if TARGET else "")
    env[root_key] = str(sdk)
    busy = box / "busy"
    write(busy / "keep", "untouched")
    invoke("prepare", "empty directory for the preparation cache", busy)
    assert (busy / "keep").read_text() == "untouched"
    cache = box / "preparation cache"
    invoke("prepare", cache=cache)
    count = history.read_bytes()
    first = archive.rename(box / "initial pack")
    # Never adopt or clear an existing directory, even if a previous
    # preparation left a valid cache marker behind.
    stale = cache / ".native-inputs/keep"
    write(stale, "untouched")
    invoke("prepare", ".native-inputs", cache)
    assert stale.read_text() == "untouched"
    stale.unlink()
    stale.parent.rmdir()
    # The released 0.0.7 compiler also supports the separate Python helper.
    # Exercise the integrated commands when testing a new SDK build.
    project = (KIT / "native_pack.py").is_file() and not env.get("RUSTV_TEST_HELPER_ONLY")
    invoke("prepare", cache=cache, project=project)
    assert history.read_bytes() == count
    assert not (cache / ".native-inputs").exists()
    assert (first / "pack.json").read_bytes() == (archive / "pack.json").read_bytes()
    # A different package choice still reuses common dependencies. It cannot
    # bring in stale macros or scripts just because the cache contains them.
    full, selected = archive, flags
    archive = box / "scalar only"
    flags = ["--package", "scalar", *selected[4:]]
    invoke("prepare", cache=cache)
    subset = json.loads((archive / "pack.json").read_bytes())
    assert not subset["scripts"] and not any("declare" in f for f in subset["files"])
    assert history.read_bytes() == count
    archive, flags = full, selected
    assert count and count.splitlines() == [b"dependency"] * len(count.splitlines())
    assert str(box) not in (archive / "pack.json").read_text(encoding="utf-8")
    assert not list(archive.rglob("*.rs"))
    assert not list(archive.rglob("*sample_tool*"))
    assert list(archive.rglob("libmarker.a"))
    assert list(archive.rglob("libplatform.a"))
    assert list(archive.rglob("platform.lib"))
    assert not list(archive.rglob("unused.a"))
    assert not list(archive.rglob("notes.txt"))
    assert not list(archive.rglob("ignored-private-data.txt"))
    assert not list(archive.rglob("ignored-system.a"))
    assert not list(archive.rglob("unselected.o"))
    assert list(archive.rglob("example.h"))
    plan = json.loads((archive / "pack.json").read_bytes())
    assert list(plan["scripts"]) == ["modules/tool/env"]
    assert "ambient-value" not in str(plan)
    assert [f.read_bytes() for f in archive.rglob("settings.txt")] == [b"native data"]
    assert str(box) not in next(archive.rglob("index.json")).read_text(encoding="utf-8")
    assert not any("scalar" in p for p in plan["files"])
    archive = archive.rename(box / "moved library pack")
    env["CARGO_HOME"] = str(home)
    sdk = sdk.rename(box / "relocated target libraries β")
    del env[root_key]
    invoke("build", "requires PKG_CONFIG_SYSROOT_DIR")
    env[root_key] = str(box)
    invoke("build", "missing system library directory")
    env[root_key] = str(sdk)
    # rustc must be able to locate an archive the pack never included.
    invoke("build", "rustv_test_platform")
    (sdk / "usr/lib/librustv_test_platform.a").write_bytes(b"!<arch>\n")
    (sdk / "usr/lib/rustv_test_platform.lib").write_bytes(b"!<arch>\n")
    invoke("build")
    suffix = (".exe" if "windows" in TARGET else "") if TARGET else SUFFIX
    binary = output / (TARGET or "") / "debug" / ("sample-tool" + suffix)
    assert binary.is_file()
    if TARGET is None:
        assert subprocess.check_output([binary], text=True).strip() == "answer 10"
    else:
        check_target(binary, TARGET)
    before = binary.stat().st_mtime_ns
    another = box / "other root"
    (another / "usr/lib").mkdir(parents=True)
    env[root_key] = str(another)
    invoke("build", "different pack or system root")
    env[root_key] = str(sdk)
    invoke("build")
    assert binary.stat().st_mtime_ns == before
    # A same-size edit to either side of the cached copy needs attention.
    asset = Path("modules/scalar/title.txt")
    replica = output / ".native-pack/workspace" / asset
    replace_bytes(replica, b"answer", b"broken")
    invoke("build")
    assert replica.read_bytes() == b"answer"
    replace_bytes(source / asset, b"answer", b"result")
    invoke("build")
    assert replica.read_bytes() == b"result"
    replace_bytes(source / asset, b"result", b"answer")
    write(policy, "fn next(int n) -> int { return n + 2; }\n")
    if not project:
        assert stage() == source
    invoke("build", project=project)
    if TARGET is None:
        assert subprocess.check_output([binary], text=True).strip() == "answer 11"
    assert history.read_bytes() == count
    assert not (home / "registry").exists()
    assert not (output / ".native-pack/home/registry").exists()
    # A local version bump still fails an ordinary build. Preparing with
    # the exact previous versions creates a distinct, ordinary external pack.
    saved = archive, output, flags
    tool = user / "Cargo.toml"
    scalar = root / "modules/scalar/Cargo.toml"
    lock = root / "Cargo.lock"
    originals = {f: f.read_bytes() for f in (tool, scalar, lock, main)}
    for file, name, version in [(tool, "sample-tool", "0.2.0+offline.7"), (scalar, "scalar", "0.1.1")]:
        file.write_bytes(file.read_bytes().replace(b'version = "0.1.0"', f'version = "{version}"'.encode()))
        old = f'name = "{name}"\nversion = "0.1.0"'
        content = lock.read_bytes()
        line_end = b"\r\n" if b"\r\n" in content else b"\n"
        record = old.encode().replace(b"\n", line_end)
        assert content.count(record) == 1
        lock.write_bytes(content.replace(record, record.replace(b"0.1.0", version.encode())))
    write(main, 'use rust native;\nfn main() { println!("{}", env!("CARGO_PKG_VERSION")); }\n')
    assert stage() == source
    invoke("build", "lockfile or vendor")
    archive, output = box / "updated pack", box / "updated application"
    flags = ["--reuse-pack", saved[0].name, "--previous-version", "sample-tool=0.1.0"]
    invoke("prepare", "changes beyond")
    flags += ["--previous-version", "scalar=0.1.0"]
    invoke("prepare", "requires prepare", cache)
    flags.extend(["--previous-version", "scalar=0.1.0"])
    invoke("prepare", "one previous version")
    del flags[-2:]
    flags[-1] = "scalar=0.0.9"
    invoke("prepare", "changes beyond")
    flags[-1] = "scalar=0.1.0"
    broken = source / "Cargo.lock"
    data = broken.read_bytes()
    broken.write_bytes(data.replace(b'0.2.0+offline.7', b'0.1.0'))
    invoke("prepare", "matching local package")
    broken.write_bytes(data)
    broken = source / "modules/tool/Cargo.toml"
    data = broken.read_bytes()
    assert b'optional = true' in data
    broken.write_bytes(data.replace(b'optional = true', b'optional = false'))
    invoke("prepare", "changes beyond")
    broken.write_bytes(data)
    for extra in (source / "modules/scalar/Cargo.toml", source / "Cargo.lock", source / "vendor/count/src/lib.rs"):
        data = extra.read_bytes()
        extra.write_bytes(data + b"\n")
        invoke("prepare", "changes beyond")
        extra.write_bytes(data)
    damaged = next(saved[0].rglob("*.rlib"))
    data = damaged.read_bytes()
    replace_bytes(damaged, data[:8], b"badbytes")
    invoke("prepare", "inventory mismatch")
    damaged.write_bytes(data)
    assert not archive.exists()
    # Refreshing versions needs no mounted target. Even on a host-only
    # SDK, exercise a saved target manifest and reject a non-file.
    proof = saved[0] / "target-sdk.version"
    if TARGET and env.get("RUSTV_TEST_SDK_ROOT"):
        assert "target_sdk" in plan["toolchain"] and proof.is_file()
    if "target_sdk" not in plan["toolchain"]:
        current = saved[0] / "pack.json"
        original = current.read_bytes()
        mocked = json.loads(original)
        mocked["toolchain"]["target_sdk"] = "a" * 64
        current.write_text(json.dumps(mocked), encoding="utf-8")
        archive = box / "legacy exact target"
        invoke("prepare")
        assert not (archive / proof.name).exists()
        archive = box / "updated pack"
        proof.mkdir()
        invoke("prepare", "expected a regular target-sdk.version")
        assert not archive.exists()
        proof.rmdir()
        if os.name != "nt":
            proof.symlink_to(current)
            invoke("prepare", "expected a regular target-sdk.version")
            assert not archive.exists()
            proof.unlink()
        proof.write_bytes(b"prebuilt-runtime\r\n")
        archive = box / "saved target version"
        invoke("prepare")
        copy = archive / proof.name
        assert copy.read_bytes() == proof.read_bytes() and not copy.samefile(proof)
        current.write_bytes(original)
        proof.unlink()
        archive = box / "updated pack"
    invoke("prepare", project=project)
    invoke("prepare", "choose a new pack directory")
    assert not list(archive.rglob("*.rs"))
    assert not (archive / "lib" / damaged.relative_to(saved[0] / "lib")).samefile(damaged)
    if proof.exists():
        assert (archive / proof.name).read_bytes() == proof.read_bytes()
    else:
        assert not (archive / proof.name).exists()
    refreshed = json.loads((archive / "pack.json").read_bytes())
    assert refreshed.pop("source") != plan["source"]
    assert refreshed == {k: v for k, v in plan.items() if k != "source"}
    assert json.loads((saved[0] / "pack.json").read_bytes()) == plan
    flags = saved[2]
    invoke("build")
    updated = output / binary.relative_to(saved[1])
    if TARGET is None:
        assert subprocess.check_output([updated], text=True).strip() == "0.2.0+offline.7"
    else:
        check_target(updated, TARGET)
    assert not (output / ".native-pack/home/registry").exists()
    assert history.read_bytes() == count
    archive, output, flags = saved
    for f, data in originals.items():
        f.write_bytes(data)
    assert stage() == source
    invoke("build")
    print("Reused the original dependencies across local package version changes")
    flags[3] = "missing"
    invoke("build", "mismatch: features", project=project)
    flags[3] = "extra"
    level = env.get("CARGO_PROFILE_DEV_OPT_LEVEL")
    env["CARGO_PROFILE_DEV_OPT_LEVEL"] = "0" if level == "1" else "1"
    invoke("build", "mismatch: toolchain")
    if level is None:
        del env["CARGO_PROFILE_DEV_OPT_LEVEL"]
    else:
        env["CARGO_PROFILE_DEV_OPT_LEVEL"] = level
    lock = source / "Cargo.lock"
    original = lock.read_bytes()
    lock.write_bytes(original + b"\n")
    invoke("build", "lockfile or vendor")
    lock.write_bytes(original)
    vendor = source / "vendor/count/src/lib.rs"
    original = vendor.read_bytes()
    vendor.write_bytes(original + b"\n")
    invoke("build", "lockfile or vendor")
    vendor.write_bytes(original)
    lib = next(archive.rglob("*.rlib"))
    original = lib.read_bytes()
    replace_bytes(lib, original[:8], b"corrupt!")
    invoke("build", "inventory mismatch")
    lib.write_bytes(original)
    if os.name == "posix":
        moved = archive / "moved"
        lib.rename(moved)
        lib.symlink_to(moved)
        invoke("build", "expected regular file")
    assert history.read_bytes() == count

print("Native pack relocation, proc macros, transitive dependencies, build metadata, edits and stale inputs passed")
