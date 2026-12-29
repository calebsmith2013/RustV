# SPDX-License-Identifier: GPL-3.0-only
"""Exercise a prepared portable SDK. Run binaries only on a matching host."""

import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[2]
SUFFIX = ".exe" if os.name == "nt" else ""


def cache_environment(*targets):
    """Isolate cache-hit assertions from host toolchain and linker overrides."""
    # Match Cache::open and Cache::entry in bootstrap/portable_reuse.rs.
    # Hosted Python can set LD_LIBRARY_PATH before the tests even start.
    prefixes = ("LD_", "DYLD_", "LLD_", "LLVM_", "RUSTC_", "LIBRARY_PATH",
                "COMPILER_PATH", "GCC_EXEC_PREFIX")
    excluded = {"RUSTV_FORCE_REBUILD", "RUSTV_INCREMENTAL_DIR", "RUSTV_TARGET_DIR"}
    for target in targets:
        excluded.add("CARGO_TARGET_" + target.upper().replace("-", "_") + "_LINKER")
    return {key: value for key, value in os.environ.items()
            if not key.upper().startswith(prefixes) and key not in excluded}


def check_cache_entry(entry, program):
    """Read v1 independently of the driver on both Unix and Windows hosts."""
    blob = entry.read_bytes()
    mode = program.stat().st_mode & 0o777 if os.name == "posix" else 0
    assert blob[64:68] == mode.to_bytes(4, "little")
    assert blob[68:] == program.read_bytes()
    assert blob[32:64] == hashlib.sha256(blob[64:]).digest()
    return blob


def check_target(program, target):
    """Catch accidental host links even if the full set of host rlibs is installed."""
    arch = target.split("-")[0]
    with program.open("rb") as binary:
        header = binary.read(64)
        assert len(header) == 64
        if target.endswith("-apple-darwin") and arch in ("x86_64", "aarch64"):
            cpu = {"x86_64": 0x01000007, "aarch64": 0x0100000C}[arch]
            assert struct.unpack_from("<II", header) == (0xFEEDFACF, cpu)
        elif target.endswith("-unknown-linux-gnu") and arch in ("x86_64", "aarch64"):
            assert header[:6] == b"\x7fELF\x02\x01"
            assert struct.unpack_from("<H", header, 18)[0] == {"x86_64": 62, "aarch64": 183}[arch]
        elif "-pc-windows-" in target and arch in ("x86_64", "aarch64"):
            assert header[:2] == b"MZ"
            binary.seek(struct.unpack_from("<I", header, 60)[0])
            assert binary.read(6) == b"PE\0\0" + struct.pack("<H", {"x86_64": 0x8664, "aarch64": 0xAA64}[arch])


def check_profile(driver, packs, work, env):
    """Check installed capabilities and reject unavailable modules before linking."""
    graphics = {"qr", "raster", "sdl"}
    modules = set(subprocess.check_output([driver, "--modules"], cwd=work, env=env,
                                          text=True, timeout=30).splitlines())
    assert {"binary", "json", "math", "fs", "text", "process"} <= modules
    profiles = json.loads(subprocess.check_output([driver, "--modules", "--json"], cwd=work, env=env,
                                                  text=True, timeout=30))
    assert profiles["native"] == sorted(modules)
    table = json.loads(subprocess.check_output([driver, "capabilities", "--json"], cwd=work,
                                               env=env, text=True, timeout=30))
    assert table["profile"] == "portable"
    assert modules == {row["name"] for row in table["entries"] if row["kind"] == "std" and row["installed"]}
    source = work / "unavailable.rv"
    if "http" in modules:
        source.write_text('use std http;\nfn main() { http.listen("127.0.0.1:0", 1024); }\n',
                          encoding="utf-8")
        unavailable = "http.listen"
    else:
        source.write_text("use std http;\nfn main() {}\n", encoding="utf-8")
        unavailable = "unavailable.rv:1:9: std http"
    for args in (["check", "--for", "installed", source], ["build", source, "-o", work / "unavailable"]):
        error = subprocess.run([driver, *args], cwd=work, env=env, capture_output=True, text=True, timeout=30)
        assert error.returncode and unavailable in error.stderr, error
        if "http" not in modules:
            assert "sdk add http" in error.stderr, error
        assert "full SDK" in error.stderr, error
    for mode, key in (("--sync", "synchronous"), ("--web", "compiledWeb")):
        actual = subprocess.check_output([driver, "--modules", mode], cwd=work, env=env, text=True, timeout=30)
        assert actual.splitlines() == profiles[key] and "binary" in profiles[key], (mode, actual)
    assert "sdl" in profiles["compiledWeb"] and "sdl" not in profiles["synchronous"]
    headless = []
    for pack in packs:
        lines = (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
        excluded = ["rusqlite", "fallible_iterator", "fallible_streaming_iterator", "hashlink",
                    "clap", "clap_builder", "clap_lex", "strsim", "terminal_size", "clap_complete",
                    "clap_mangen", "roff", "docopt", "csv", "csv_core",
                    "unicode_segmentation", "unicode_width", "unicode_normalization",
                    "qrcode", "rqrr", "g2p", "g2gen", "g2poly", "lru",
                    "image", "ravif", "rav1e", "resvg", "usvg", "tiny_skia", "png",
                    "blake3", "rayon_core", "memmap2", "crossbeam_deque", "crossbeam_epoch",
                    "arrow_cast", "arrow_json", "arrow_ord", "lexical_core", "httpdate",
                    "tokio_tungstenite", "tungstenite", "data_encoding", "rand_chacha", "ppv_lite86"]
        if ("data-libs" in lines or (pack / "packages/libsqlite.rlib").is_file()
                or (pack / "packages/libsqlite_store.rlib").is_file()):
            for name in ("rustv_sqlite", "libsqlite3_sys"):
                assert len(list((pack / "stdlib-deps").glob(f"lib{name}-*.rlib"))) == 1, pack
        if "data-libs" in lines:
            assert list((pack / "stdlib-deps").glob("libserde_json-*.rlib")), pack
            assert len(list((pack / "stdlib-deps").glob("libtokio-*.rlib"))) == 1, pack
            assert list((pack / "stdlib-deps").glob("*tokio_macros-*")), pack
            assert list((pack / "stdlib-deps").glob("libbytes-*.rlib")), pack
        else:
            excluded.extend(["bytes", "tokio", "serde", "serde_core", "serde_derive", "serde_json", "zmij"])
            assert not list((pack / "stdlib-deps").glob("*serde_derive-*")), pack
            assert not list((pack / "stdlib-deps").glob("*tokio_macros-*")), pack
        if "headless" in lines:
            headless.append(pack)
        for crate in excluded:
            assert not list((pack / "stdlib-deps").glob(f"lib{crate}-*.rlib")), crate
        for name in ("librustv_lantern.rlib", "librustv_visual_check.rmeta", "librustv_visual_check.rlib"):
            assert (pack / name).exists() == ("headless" not in lines), (pack, name)
    if not headless:
        assert graphics <= modules
        return
    assert graphics.isdisjoint(modules)
    assert "headless SDK" in subprocess.check_output([driver, "--lantern"], cwd=work, env=env,
                                                     text=True, timeout=30)
    for pack in headless:
        identity = (pack / "sdk.version").read_text(encoding="utf-8")
        target = next(line.split()[1] for line in identity.splitlines() if line.startswith("target: "))
        source = work / "graphics.rv"
        output = work / "previous"
        output.write_bytes(b"sentinel")
        for item in ("std qr", "std raster", "std sdl", "lantern"):
            source.write_text(f"use {item};\nfn main() {{}}\n", encoding="utf-8")
            result = subprocess.run([driver, "build", "--sdk-root", pack,
                                     "--target", target, source, "-o", output],
                                    cwd=work, env=env, capture_output=True, text=True, timeout=30)
            assert result.returncode and "headless SDK" in result.stderr, result.stderr
            assert item.split()[-1] in result.stderr
            assert output.read_bytes() == b"sentinel"


def check_file_metadata(program, work):
    """Check the fields visible to RustV on both fresh and extended kits."""
    with tempfile.TemporaryDirectory(dir=work) as directory:
        folder = Path(directory)

        def inspect(name):
            return subprocess.check_output([program, name], cwd=folder, text=True, timeout=15).splitlines()

        sample = folder / "sample file"
        sample.write_bytes(b"RustV\0")
        os.utime(sample, (946684800, 946684800))
        fields = inspect(sample.name)
        assert fields[:3] == ["file", "6", "2000-01-01T00:00:00+00:00"], fields
        assert len(fields) == 4 and fields[3].isdigit(), fields
        future = int(time.time()) + 86400
        os.utime(sample, (future, future))
        assert inspect(sample.name)[3] == "-"
        sample.unlink()
        assert inspect(sample.name) == ["missing"]
        if os.name == "posix":
            link = folder / "dangling"
            link.symlink_to(sample.name)
            assert inspect(link.name)[:2] == ["symlink", str(link.lstat().st_size)]


def check_directory_reader(program, work):
    """Drive the cursor through a complete tree using one entry per batch."""
    with tempfile.TemporaryDirectory(dir=work) as directory:
        folder = Path(directory)
        sample = folder / "sample"
        sample.write_bytes(b"\x00\xffa")
        os.utime(sample, (946684800, 946684800))
        future = folder / "future"
        future.touch()
        stamp = int(time.time()) + 86400
        os.utime(future, (stamp, stamp))
        (folder / "sub").mkdir()
        expected = ["sample file", "future file", "sub directory"]
        if os.name == "posix":
            (folder / "alias").symlink_to(sample.name)
            (folder / "broken").symlink_to("missing")
            os.mkfifo(folder / "pipe")
            expected.extend(["alias symlink", "broken symlink", "pipe other"])
        rows = subprocess.check_output([program, "fixtures"], cwd=folder, text=True, timeout=15)
        assert sorted(rows.splitlines()) == sorted(expected), rows


def check_pack(sdk, pack, driver, work):
    lines = (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
    assert "portable" in lines
    host = next(line.split()[1] for line in lines if line.startswith("host: "))
    target = next(line.split()[1] for line in lines if line.startswith("target: "))
    select = ["--target", target] if pack != sdk else []
    program = work / ("app.exe" if "-windows-" in target else "app")
    for case in ("programs/text/byte_runs.rv", "programs/text/regex_time.rv",
                 "programs/formats/crypto.rv", "programs/runtime/process.rv",
                 "programs/types/typed_json.rv", "programs/formats/toml_records.rv"):
        subprocess.run([driver, "build", *select, ROOT / "tests" / case, "-o", program],
                       cwd=work, check=True, timeout=120)
        check_target(program, target)
        if host == target:
            subprocess.run([program], cwd=work, check=True, timeout=15)
    if "headless" not in lines and (not select or host == target):
        project = work / "song"
        subprocess.run([driver, "new", "--lantern", "--template", "garden", project],
                       cwd=work, check=True, timeout=15)
        subprocess.run([driver, "check", project], cwd=work, check=True, timeout=120)
        if (sdk / "site/compiled").is_dir():
            html = work / "song.html"
            subprocess.run([driver, "web", "--playground", project, "-o", html],
                           cwd=work, check=True, timeout=120)
            assert html.is_file() and html.stat().st_size > 100_000
    for package in ("clock_metrics", "directory_reader", "directory_tree", "file_metadata", "host_metrics", "volume_metrics",
                    "pressure_metrics", "windows_metrics", "temp_space", "gzip"):
        if not (pack / f"packages/lib{package}.rlib").exists():
            continue
        subprocess.run([driver, "build", *select, "--sdk-only", ROOT / f"tests/programs/packages/{package}.rv",
                        "-o", program], cwd=work, check=True, timeout=120)
        check_target(program, target)
        if host == target:
            if package == "directory_reader":
                check_directory_reader(program, work)
                continue
            if package == "file_metadata":
                check_file_metadata(program, work)
                continue
            # The Windows probe requests seven nonempty group selections.
            timeout = 35 if package == "windows_metrics" else 15
            subprocess.run([program], cwd=work, check=True, timeout=timeout)
    before = program.read_bytes()
    rejected = work / "unsupported.rv"
    for item in ("std git", "std audio", "rust url"):
        rejected.write_text(f"use {item};\nfn main() {{}}\n", encoding="utf-8")
        result = subprocess.run([driver, "build", *select, rejected, "-o", program],
                                cwd=work, capture_output=True, text=True, timeout=15)
        assert result.returncode != 0 and "portable SDK" in result.stderr, result.stderr
        assert before == program.read_bytes()
        assert not (work / ".rustv").exists()
    print(f"{driver.name} {target} passed ({'executed' if host == target else 'cross-linked'})")


def exercise(sdk):
    targets = sdk / "targets"
    packs = sorted(p for p in targets.iterdir() if p.is_dir()) if targets.is_dir() else [sdk]
    assert packs, "SDK contains no target packs"
    for stage in ("rustv0", "rustv1"):
        driver = sdk / (stage + SUFFIX)
        with tempfile.TemporaryDirectory(prefix="rustv port ") as directory:
            work = Path(directory)
            check_profile(driver, packs, work, os.environ)
            for pack in packs:
                check_pack(sdk, pack, driver, work)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: python3 tests/sdk/portable_sdk.py SDK [SDK ...]")
    for path in sys.argv[1:]:
        exercise(Path(path).resolve())
