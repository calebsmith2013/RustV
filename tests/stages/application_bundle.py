# SPDX-License-Identifier: GPL-3.0-only
"""Package a RustV CLI and a program with a real native shared library."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

from module_examples import STAGES, SUFFIX

WINDOWS = os.name == "nt"
MAC = sys.platform == "darwin"
NAME = "station" + SUFFIX


def execute(exe, *args):
    env = dict(os.environ, PATH="")
    for key in list(env):
        if key.startswith(("RUST", "CARGO", "LD_", "DYLD_")):
            del env[key]
    return subprocess.check_output([exe, *args], cwd=exe.parent.parent,
                                   text=True, encoding="utf-8", env=env, timeout=60)


def extract(archive, folder):
    # Python's ZIP reader ignores Unix execute bits. Restore published modes.
    with zipfile.ZipFile(archive) as files:
        assert files.testzip() is None
        for info in files.infolist():
            path = Path(files.extract(info, folder))
            if not WINDOWS:
                path.chmod(info.external_attr >> 16 & 0o777)


def verify(folder):
    names = set()
    for row in (folder / "SHA256SUMS").read_text(encoding="utf-8").splitlines():
        checksum, name = row.split("  ", 1)
        assert name not in names
        assert hashlib.sha256((folder / name).read_bytes()).hexdigest() == checksum
        names.add(name)
    assert names == {path.relative_to(folder).as_posix() for path in folder.rglob("*")
                     if path.is_file()} - {"SHA256SUMS"}
    assert {"notices/application/LICENSE", "notices/application/ATTRIBUTION.txt",
            "notices/dep-0001/LICENSE", "notices/sdk/LICENSE", "notices/sdk/LICENSE.color.txt",
            "notices/sdk/LICENSE.math.txt", "notices/sdk/LICENSE.syntax.txt", "notices/sdk/LICENSE.unicode.txt",
            "notices/sdk/LICENSE.roots.txt",
            "notices/sdk/LICENSE.zones.txt",
            "data/station.txt",
            "dependencies/dep-0001/cal.bin", NAME} <= names, names
    for notice in ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md"):
        expected = Path(__file__).resolve().parents[2] / notice
        assert (folder / "notices/sdk" / notice).read_bytes() == expected.read_bytes()
    assert all(not name.endswith((".rv", ".env", ".rlib")) for name in names)
    report = (folder / "dependencies.json").read_text(encoding="utf-8")
    assert str(folder.parent) not in report
    data = json.loads(report)
    assert data["format"] == "rustv-application-v1" and data["entry"] == NAME, data
    assert data["packages"] == ["application station@1.0.0", "dep-0001 calibration"], data
    assert sorted(data["assets"]) == ["data/station.txt", "dependencies/dep-0001/cal.bin"]
    assert data["images"][NAME]["architecture"] == data["architecture"]
    return data


def link_shared(folder):
    # Use the toolchain solely to build the fixture. Neither the packaging
    # reader nor the installed application needs a compiler or import tool.
    name = "calculation.dll" if WINDOWS else "libcalculation.dylib" if MAC else "libcalculation.so"
    library, program = folder / name, folder / ("reader" + SUFFIX)
    lib, app = folder / "lib.rs", folder / "reader.rs"
    lib.write_text('#[no_mangle] pub extern "C" fn reading() -> u32 { 42 }')
    app.write_text('''extern "C" { fn reading() -> u32; }
fn main() {
    let path = std::env::current_exe().unwrap();
    let asset = path.parent().unwrap().join("data/station.txt");
    println!("{} {}", std::fs::read_to_string(asset).unwrap(), unsafe { reading() });
}''')
    flags = ["rustc", "--edition=2021", "-Cpanic=abort"]
    link = [] if WINDOWS else [("-Clink-arg=-Wl,-install_name,@executable_path/lib/" if MAC else
                               "-Clink-arg=-Wl,-soname,") + name]
    subprocess.run([*flags, "--crate-type=cdylib", "--crate-name=calculation",
                    lib, "-o", library, *link], cwd=folder, check=True, timeout=120)
    dependency = next(folder.glob("*.lib")) if WINDOWS else library
    subprocess.run([*flags, app, "-Clink-arg=" + str(dependency), "-o", program],
                   cwd=folder, check=True, timeout=120)
    return program, library


def exercise(driver, work):
    def call(*args, error=""):
        run = subprocess.run([driver, *args], cwd=work, capture_output=True,
                             text=True, encoding="utf-8", timeout=300)
        assert (run.returncode != 0) == bool(error) and error in run.stderr, run
        leftovers = [p.name for p in work.glob(".rustv-*")]
        assert not leftovers, (args, leftovers, run.stderr)
        return run.stdout

    bundled = (driver.parent / "backend/lib/librustv_sdk.so").is_file()
    source = work / "build space"
    project = source / "report"
    dep = source / "calibration"
    (project / "data").mkdir(parents=True)
    dep.mkdir()
    (project / "RustV.toml").write_text('''[package]
name = "station"
version = "1.0.0"
assets = ["data/station.txt"]
licenses = ["ATTRIBUTION.txt"]
[dependencies]
calibration = "../calibration"
''')
    (project / "data/station.txt").write_text("north")
    (project / ".env").write_text("exclude this file")
    (project / "LICENSE").write_text("station license")
    (project / "ATTRIBUTION.txt").write_text("station notice")
    (dep / "RustV.toml").write_text('[package]\nname="calibration"\nassets=["cal.bin"]\n')
    (dep / "lib.rv").write_text("module scale; pub fn degrees() -> int { 42 }\n")
    (dep / "cal.bin").write_bytes(b"\x00\xff")
    (dep / "LICENSE").write_text("calibration license")
    (project / "main.rv").write_text(('use std parquet;\n' if bundled else '') + '''
use std fs;
use local calibration.scale;
fn main() -> result<int> {
    let label = fs.read_text_bounded(fs.join(fs.application_dir()?, "data/station.txt"), 64)?;
    ''' + ('let _ = parquet.boolean("sample", true);' if bundled else '') + '''
    print(label + " " + int_text(scale.degrees()));
    for arg in args() { print(path_text(arg)?); }
    ok(0)
}''')
    call("lock", project)
    archive = work / "application.zip"
    assert "usage: rustv bundle" in call("bundle", "-o", archive, "--library", "--help")
    for args, message in [
        (("--host-library", ""), "expected a value after --host-library"),
        (("--library", "-O"), "expected a value after --library"),
        (("--notice",), "expected a value after --notice"),
        (("--executable", project, "-O"), "usage: rustv bundle"),
        (("-o", archive), "duplicate -o"),
    ]:
        call("bundle", "-o", archive, *args, error=message)
        assert not archive.exists()
    for device in ("cOm¹.log", "COM²", "com³.bin", "lPt¹", "lpt² .cfg", "LPT³.txt"):
        call("bundle", project, "--host-library", device, "-o", archive, error="invalid application file name")
        assert not archive.exists()
    dependent = work / "requires_sdk.rv"
    dependent.write_text('fn main() { let _ = sdk_path(); }')
    call("bundle", dependent, "-o", archive, error="fs.application_dir()")
    assert not archive.exists()
    folder = work / "station files"
    if bundled:
        app = source / "uses-sdk"
        call("build", project, "-o", app)
        call("bundle", "--executable", app, "-o", archive, error="unsupported ELF interpreter")
        assert not archive.exists()
    assert "Packaged" in call("bundle", project, "--locked", "-o", archive)
    call("bundle", project, "-o", archive, error="already exists")
    call("bundle", project, "--locked", "-o", folder)
    call("bundle", project, "-o", folder, error="already exists")
    # A changed lock and a colliding declared file must not publish anything.
    old = (dep / "lib.rv").read_bytes()
    (dep / "lib.rv").write_bytes(old + b"// changed\n")
    failed = work / "not ready.zip"
    call("bundle", project, "--locked", "-o", failed, error="lock")
    assert not failed.exists()
    (dep / "lib.rv").write_bytes(old)
    program, library = link_shared(source)
    with_lib = work / "with library.zip"
    call("bundle", project, "--executable", program, "-o", with_lib, error="calculation")
    assert not with_lib.exists()
    call("bundle", project, "--executable", program, "--library", library,
         "--notice", project / "LICENSE", "-o", with_lib)
    config = project / "RustV.toml"
    (project / "SHA256SUMS").write_text("conflict")
    config.write_text(config.read_text().replace("data/station.txt", "SHA256SUMS"))
    call("bundle", project, "-o", failed, error="duplicate application file")
    assert not failed.exists()
    shutil.rmtree(source)
    elsewhere = work / "moved here"
    elsewhere.mkdir()
    folder = folder.rename(elsewhere / "directory")
    extract(archive, elsewhere / "from ZIP")
    for location in [folder, elsewhere / "from ZIP"]:
        report = verify(location)
        if bundled:
            assert {"ld-linux-x86-64.so.2", "librustv_sdk.so", "libc.so.6"} <= set(report["bundled"]), report
            assert report["images"][NAME]["search"] == ["$ORIGIN/lib"]
            assert (location / "lib/ca-certificates.crt").is_file()
            assert str(driver.parent).encode() not in (location / (NAME + ".bin")).read_bytes()
        assert execute(location / NAME, "two words", "$HOME") == "north 42\ntwo words\n$HOME\n"
    shared = elsewhere / "linked"
    extract(with_lib, shared)
    assert library.name in verify(shared)["bundled"]
    assert (shared / "notices/extra/LICENSE").read_text() == "station license"
    assert execute(shared / NAME) == "north 42\n"
    print(driver.name, "relocated native directory, ZIP, assets, notices, checksums and shared library passed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="RustV cleanup ") as tmp:
        tests = Path(tmp) / ("work" + SUFFIX)
        source = Path(__file__).resolve().parents[2] / "bootstrap/work.rs"
        subprocess.run(["rustc", "--edition=2021", "--test", source, "-o", tests],
                       cwd=tmp, check=True, timeout=120)
        subprocess.run([tests], cwd=tmp, check=True, timeout=30)
        inputs = source.with_name("bundle_input.rs")
        subprocess.run(["rustc", "--edition=2021", "--test", inputs, "-o", tests],
                       cwd=tmp, check=True, timeout=120)
        subprocess.run([tests], cwd=tmp, check=True, timeout=30)
        # Run the same real directory tests with the RustV selection policy.
        work = Path(tmp)
        emitted = work / "scanner.rs"
        policy = source.parents[1] / "compiler/driver_work.rv"
        subprocess.run([STAGES[-1], "emit-sync", "--inline", policy, "-o", emitted], cwd=tmp, check=True, timeout=120)
        (work / "launch").mkdir()
        shutil.copyfile(source, work / "launch/work.rs")
        harness = work / "staged.rs"
        harness.write_text('#[allow(unused,nonstandard_style)] mod scanner;\nmod launch { mod work; }\n',
                           encoding="utf-8")
        subprocess.run(["rustc", "--edition=2021", "--cfg", "rv_scanner", "--test", harness, "-o", tests],
                       cwd=tmp, check=True, timeout=120)
        subprocess.run([tests], cwd=tmp, check=True, timeout=30)
    for compiler in STAGES:
        with tempfile.TemporaryDirectory(prefix="RustV bundle ") as tmp:
            exercise(compiler, Path(tmp))
