# SPDX-License-Identifier: GPL-3.0-only
"""Check dev package profiles on both sides of a movable dependency pack."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
KIT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "build"
EXE = ".exe" if os.name == "nt" else ""
CLI = KIT / ("rustv1" + EXE)
OPT = """fn main() {
    println!("cargo:rustc-env=LEVEL={}", std::env::var("OPT_LEVEL").unwrap());
}
"""


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(data, encoding="utf-8")


with tempfile.TemporaryDirectory(prefix="RustV compact pack ") as temp:
    box = Path(temp).resolve()
    root = box / "project"
    home = box / "empty home"
    common = ["--package", "app"]
    env = {k: v for k, v in os.environ.items() if not k.startswith("CARGO_PROFILE_")}
    env.update(CARGO_NET_OFFLINE="true", CARGO_HOME=str(box / "prepare home"),
               PYTHONDONTWRITEBYTECODE="1", RUSTV_PACK_COMPACT="ambient")
    if env.get("RUSTV_TEST_BUNDLED"):
        common.append("--bundled")
    write(root / "RustV.toml", "[workspace]\n")
    write(root / "Cargo.toml", """[workspace]
members = ["app", "shared"]
exclude = ["vendor", "vendor/external"]
resolver = "2"

[profile.dev]
debug = 0
""")
    for name in ("app", "shared", "external"):
        folder = root / ("vendor/external" if name == "external" else name)
        manifest = f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n'
        if name == "app":
            manifest += """[[bin]]
name = "app"
path = "src/main.rs"

[dependencies]
shared = { path = "../shared" }
external = { path = "../vendor/external" }
"""
        else:
            write(folder / "src/lib.rs", """pub fn level() -> &'static str { env!("LEVEL") }\n""")
        write(folder / "Cargo.toml", manifest)
        write(folder / "build.rs", OPT)
    entry = root / "app/src/main.rv"
    code = """use rust native;
#[inline(never)]
fn compact_project_marker() {
    println!("one {} {} {}", env!("LEVEL"), shared::level(), external::level());
}
fn main() { compact_project_marker(); }
"""
    write(entry, code)
    subprocess.run(["cargo", "generate-lockfile", "--offline"], env=env, cwd=root, check=True)

    def run(action, pack, *flags, out=None, fail=None):
        command = [CLI, "project", action, root, "--pack", pack, *common, *flags]
        if out:
            command += ["--target-dir", out]
        proc = subprocess.run(command, cwd=box, env=env, text=True, capture_output=True)
        log = proc.stdout + proc.stderr
        if fail:
            assert proc.returncode and fail in log, log
        else:
            assert proc.returncode == 0 and "rust-objcopy` failed" not in log, log
        return log

    def check(out, expected):
        exe = out / "debug" / ("app" + EXE)
        value = subprocess.check_output([exe], cwd=box, text=True).strip()
        assert value == expected, (value, expected)
        assert not (home / "registry").exists()
        return exe

    plain = box / "plain"
    pending = box / "pending"
    compact = box / "moved pack"
    cache = box / "prepare cache"
    run("prepare", pending, "--compact", "--release", fail="development")
    run("prepare", pending, "--strip-symbols", fail="requires build")
    run("prepare", plain, out=cache)
    run("prepare", pending, "--compact", out=cache)
    pending.rename(compact)
    assert "compact" not in json.loads((plain / "pack.json").read_bytes())["toolchain"]
    assert json.loads((compact / "pack.json").read_bytes())["toolchain"]["compact"] is True
    env["CARGO_HOME"] = str(home)
    output = box / "local"
    for pack, flags in ((plain, ["--compact"]), (compact, [])):
        run("build", pack, *flags, out=output, fail="native pack mismatch")
        assert not (output / ".native-pack").exists()
    run("build", plain, "--strip-symbols", "--release", out=output, fail="development")
    run("build", plain, out=output)
    raw = check(output, "one 0 0 0").read_bytes()
    run("build", plain, "--strip-symbols", out=output)
    small = check(output, "one 0 0 0").read_bytes()
    if sys.platform in ("linux", "darwin") and b"compact_project_marker" in raw:
        assert b"compact_project_marker" not in small
    run("build", plain, out=output)
    assert check(output, "one 0 0 0").stat().st_size == len(raw)

    output = box / "local compact"
    run("build", compact, "--compact", out=output)
    exe = check(output, "one 0 0 s")
    stamp = exe.stat().st_mtime_ns
    run("build", compact, "--compact", out=output)
    assert exe.stat().st_mtime_ns == stamp
    write(entry, code.replace("one {}", "two {}"))
    run("build", compact, "--compact", out=output)
    check(output, "two 0 0 s")

    if (KIT / "native_libraries.py").is_file():
        key = ["--library-key", "a" * 64]
        combined = box / "export"
        run("build", compact, "--compact", *key, "--export-pack", combined,
            "--precompile", "shared", out=output)
        check(output, "two 0 s s")
        consumer = box / "consumer"
        run("build", combined, "--compact", *key, out=consumer)
        check(consumer, "two 0 s s")

print("Compact dependency profiles and development stripping passed")
