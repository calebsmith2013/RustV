# SPDX-License-Identifier: GPL-3.0-only
"""Reuse the same precompiled dependencies for just one application."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from portable_sdk import SUFFIX


def project(root):
    def write(relative, contents):
        path = root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(contents, encoding="utf-8")

    def package(name, options):
        write(name + "/Cargo.toml", f"""[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
{options}
""")

    write("Cargo.toml", """[workspace]
members = ["reader", "chart", "other", "shared", "graphics"]
exclude = ["vendor/units", "vendor/screen"]
resolver = "2"
[workspace.dependencies]
surface = { package = "graphics", path = "graphics" }
""")
    write("vendor/units/Cargo.toml", '[package]\nname = "units"\nversion = "0.1.0"\n')
    write("vendor/units/src/lib.rs", "pub fn size() -> u32 { 42 }\n")
    write("vendor/screen/Cargo.toml", '[package]\nname="screen"\nversion="0.1.0"\n')
    write("vendor/screen/src/lib.rs", "")
    write("vendor/screen/build.rs", """fn main() {
    let path = std::path::PathBuf::from(std::env::var_os("PKG_CONFIG_SYSROOT_DIR").unwrap());
    println!("cargo:rustc-link-search=native={}", path.join("graphics").display());
}
""")
    package("graphics", '[dependencies]\nscreen = { path = "../vendor/screen" }')
    write("graphics/src/lib.rv", "use rust native;\npub fn value() -> u32 { 0 }\n")
    package("shared", '[features]\nwide = []\n[dependencies]\nunits = { path = "../vendor/units" }')
    write("shared/src/lib.rv", "use rust native;\npub fn size() -> u32 { units::size() }\n")
    for name in ["reader", "chart"]:
        extra = ', features = ["wide"]' if name == "reader" else ""
        display = "\nsurface.workspace = true" if name == "chart" else ""
        package(name, f'[features]\nview = []\n[dependencies]\nshared = {{ path = "../shared"{extra} }}{display}')
        write(name + "/src/main.rv", """use rust native;
#[cfg(not(feature = "view"))]
compile_error!("missing feature");
fn main() { println!("{}", shared::size()); }
#[test] fn reader_uses_units() { assert_eq!(shared::size(), 42); }
""")
    package("other", "")
    write("other/src/main.rv", "use rust native;\nfn main() {}\n")
    lockfile = "version = 4\n"
    deps = {"chart": ["graphics", "shared"], "graphics": ["screen"],
            "reader": ["shared"], "shared": ["units"]}
    for name in ("chart", "graphics", "other", "reader", "screen", "shared", "units"):
        lockfile += f'\n[[package]]\nname = "{name}"\nversion = "0.1.0"\n'
        if name in deps:
            lockfile += f'dependencies = {deps[name]!r}\n'
    write("Cargo.lock", lockfile)


def exercise(kit, root):
    cli = kit / ("rustv1" + SUFFIX)
    env = dict(os.environ, CARGO_HOME=str(root / "clean home"), CARGO_NET_OFFLINE="true")
    for key in list(env):
        if "PKG_CONFIG_SYSROOT_DIR" in key:
            del env[key]
    sdk = root / "platform"
    (sdk / "graphics").mkdir(parents=True)
    env["PKG_CONFIG_SYSROOT_DIR"] = str(sdk)
    bundled = os.getenv("RUSTV_TEST_BUNDLED")
    project(root / "project")
    out = root / "build"

    def run(action, packages, features="", subset=True, error=None):
        args = [cli, "project", action, "project", "--pack", "libraries"]
        if action == "test":
            args.extend(["--target-dir", root / "tests", "--test-bin", "reader",
                         "--test-from-build", "--filter", "reader_uses_units"])
        if action == "build":
            args.extend(["--target-dir", out])
        if bundled:
            args.append("--bundled")
        if subset:
            args.append("--subset")
        for package in packages:
            args.extend(["--package", package])
        if features:
            args.extend(["--features", features])
        result = subprocess.run(args, cwd=root, env=env, capture_output=True, text=True, timeout=180)
        if error:
            assert result.returncode and error in result.stderr, result.stderr
        else:
            assert not result.returncode, result.stderr
            if action != "prepare":
                assert "Compiling units " not in result.stderr, result.stderr
            if action == "test":
                assert "reader_uses_units ... ok" in result.stdout, result.stdout
        return result.stderr

    both = ["reader", "chart"]
    features = "reader/view,chart/view"
    run("prepare", both, features, error="--subset requires a pack consumer")
    run("prepare", both, features, subset=False)
    run("build", ["reader"], "reader/view", subset=False, error="mismatch: packages")
    run("build", [], error="explicit --package")
    run("build", ["other"], error="explicitly prepared")
    run("build", ["reader"], error="mismatch: features")
    run("build", ["reader"], features, error="mismatch: features")
    assert not (out / ".native-pack").exists()

    # A reader needs no graphical libraries. The chart inherits its
    # dependency through a renamed workspace dependency.
    del env["PKG_CONFIG_SYSROOT_DIR"]
    run("build", ["chart"], "chart/view", error="requires PKG_CONFIG_SYSROOT_DIR")
    out = root / "headless"
    run("build", ["reader"], "reader/view")
    if "--test-from-build" in (kit / "native_pack.py").read_text(encoding="utf-8"):
        run("test", ["reader"], error="mismatch: features")
        run("test", ["reader"], "reader/view")
        assert "Compiling " not in run("test", ["reader"], "reader/view")
        assert not (root / "tests/.native-pack/home/registry").exists()
    env["PKG_CONFIG_SYSROOT_DIR"] = str(sdk)
    out = root / "build"
    log = run("build", ["reader"], "reader/view")
    assert "Compiling reader " in log and "Compiling chart " not in log
    binary = out / "debug" / ("reader" + SUFFIX)
    chart = out / "debug" / ("chart" + SUFFIX)
    assert not chart.exists() and subprocess.check_output([binary], text=True).strip() == "42"
    stamp = binary.stat().st_mtime_ns
    assert "Compiling " not in run("build", ["reader"], "reader/view")
    # Only the reader enabled shared/wide. The chart alone would drop it.
    run("build", ["chart"], "chart/view", error="different feature selection for shared")
    run("build", both, features, subset=False)
    assert chart.is_file() and binary.stat().st_mtime_ns == stamp
    assert not (out / ".native-pack/home/registry").exists()
    print("Selected package reuse, local features, full build and warm repeat passed")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: native_pack_subset.py KIT")
    with tempfile.TemporaryDirectory(prefix="native subset ") as folder:
        exercise(Path(sys.argv[1]).resolve(), Path(folder).resolve())
