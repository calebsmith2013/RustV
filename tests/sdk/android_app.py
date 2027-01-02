#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Check a moved source kit, the JNI boundary and optionally a two-ABI APK."""
import argparse
import importlib.util
import os
from pathlib import Path
import runpy
import struct
import subprocess
import sys
import tempfile
import zipfile
from unittest.mock import patch
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import lantern_package


def command(*args):
    subprocess.run([str(arg) for arg in args], check=True)


def reject(action):
    try:
        action()
    except ValueError:
        return
    raise AssertionError("accepted an invalid SDK input")


def stage(work):
    folder = work / "sources/android-app"
    files = lantern_package.android_app_sources(folder, stage=True)
    assert {path.relative_to(folder).as_posix() for path in folder.rglob("*") if path.is_file()} == set(
        lantern_package.android_app_inputs())
    assert all(name.startswith("sources/android-app/") for name in files)
    ui = folder / "ui.rv"
    ui.write_bytes(ui.read_bytes() + b"\n")
    reject(lambda: lantern_package.android_app_sources(folder))
    ui.unlink()
    outside = work / "outside"
    outside.write_bytes(b"unchanged")
    ui.symlink_to(outside)
    reject(lambda: lantern_package.android_app_sources(folder, stage=True))
    assert outside.read_bytes() == b"unchanged"
    ui.unlink()
    lantern_package.android_app_sources(folder, stage=True)
    moved = work / "moved kit"
    folder.rename(moved)
    assert lantern_package.android_app_sources(moved).keys() == files.keys()
    # Both kits use the same source validation. Keep the existing path intact.
    http = work / "sources/winhttp"
    assert lantern_package.platform_http_sources(http, stage=True) == lantern_package.platform_http_sources(http)
    return moved


def check_notices(archive):
    for name in ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md"):
        asset = "assets/rustv-notices/" + name
        assert archive.namelist().count(asset) == 1
        assert archive.read(asset) == (ROOT / name).read_bytes()


def notices(kit, work):
    for i, folder in enumerate((ROOT / "stdlib/android/app", kit)):
        add = runpy.run_path(str(folder / "build.py"))["add_notices"]
        with zipfile.ZipFile(work / f"notices-{i}.zip", "w") as archive:
            add(archive)
            add(archive)
            check_notices(archive)
        with zipfile.ZipFile(work / f"conflict-{i}.zip", "w") as archive:
            archive.writestr("assets/rustv-notices/LICENSE", b"existing")
            reject(lambda: add(archive))
            assert archive.read("assets/rustv-notices/LICENSE") == b"existing"


def jvm(kit, work, driver, backend):
    build = runpy.run_path(str(kit / "build.py"))
    build["translate"](driver, kit / "example", work)
    library = "librustv_app.dylib" if sys.platform == "darwin" else "librustv_app.so"
    build["compile_native"](backend, work, work / library)
    command("javac", "--release", "11", "-encoding", "UTF-8", "-d", work,
            kit / "java/org/rustv/android/Bridge.java", ROOT / "tests/android/app/BridgeCheck.java")
    command("java", "-Xcheck:jni", "-cp", work, f"-Djava.library.path={work}", "org.rustv.android.BridgeCheck")


def screens(kit, work, driver):
    spec = importlib.util.spec_from_file_location("screen_checks", kit / "test.py")
    probe = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(probe)
    package = "org.rustv.probe.p0123456789"
    source = kit / "example"
    folder = work / "screen project"
    script = source / "checks/navigation.rv"
    count = probe.prepare(source, script, folder, driver, package)
    assert count == 13 and "Jun 🌿" in (folder / "assets/steps.txt").read_text(encoding="utf-8")
    manifest = ET.parse(folder / "AndroidManifest.xml").getroot()
    android = "{http://schemas.android.com/apk/res/android}"
    assert manifest.get("package") == manifest.find("instrumentation").get(android + "targetPackage") == package
    assert manifest.find("application").get(android + "testOnly") == "true"
    assert manifest.find("uses-permission") is None
    assert {path.name for path in folder.rglob("*.java")} == {"Runner.java"}
    assert {path.name for path in folder.rglob("*.rv")} == {"main.rv"}
    command = b"back\t\t\t\n"
    malformed = [b"", b"unexpected print", b"debug\t\t\t", b"tap\tkey\tNext\t",
                 b"back\t\tvalue\t", b"input\t\t\xff\t", b"label\t\tX\tdetail",
                 b"screen\thome\t\t\r\n", command * 1025, b"input\t\t" + b"x" * 1048576 + b"\t"]
    for index, data in enumerate(malformed):
        with patch.object(probe.subprocess, "check_output", return_value=data):
            reject(lambda: probe.prepare(source, script, work / f"invalid-{index}", driver, package))
    with patch.object(probe.subprocess, "check_output", return_value=command * 1024):
        assert probe.prepare(source, script, work / "boundary", driver, package) == 1024

    # Exercise cleanup and refusal without touching a connected device.
    adb = ("adb", "-s", "selected")
    def run():
        probe.run_device(adb, "test.apk", package, count)

    with patch.object(probe, "output", return_value="package:" + package) as calls:
        reject(run)
        assert calls.call_count == 1
    for success in (True, False):
        reply = "INSTRUMENTATION_RESULT: rustv=passed 13\nINSTRUMENTATION_CODE: -1" if success else "failed"
        with patch.object(probe, "output", side_effect=["", "Success", reply, "Success"]) as calls, \
                patch("builtins.print"):
            if success:
                run()
            else:
                reject(run)
            assert all(call.args[:3] == adb for call in calls.call_args_list)
            assert calls.call_args_list[1].args[3:6] == ("install", "-R", "-t")
            assert calls.call_args_list[-1].args[3:] == ("uninstall", package)


def elf(image, machine):
    # ELF64 little-endian. Confirm the architecture and each loadable segment's alignment.
    assert image[:6] == b"\x7fELF\x02\x01"
    assert struct.unpack_from("<H", image, 18)[0] == machine
    first, = struct.unpack_from("<Q", image, 32)
    size, count = struct.unpack_from("<HH", image, 54)
    loads = 0
    for index in range(count):
        kind, _, offset, address, _, _, _, alignment = struct.unpack_from("<II6Q", image, first + size * index)
        if kind == 1:
            loads += 1
            assert alignment >= 16384 and (address - offset) % 16384 == 0
    assert loads > 0


def apk(kit, work, driver, backend):
    out = work / "multi.apk"
    command(sys.executable, kit / "build.py", kit / "example", "--rustv1", driver, "--rustc", backend,
            "--abi", "arm64-v8a", "--abi", "x86_64", "-o", out)
    with zipfile.ZipFile(out) as package:
        check_notices(package)
        assert {"AndroidManifest.xml", "classes.dex"} <= set(package.namelist())
        with out.open("rb") as stream:
            for abi, machine in (("arm64-v8a", 183), ("x86_64", 62)):
                item = package.getinfo(f"lib/{abi}/librustv_app.so")
                assert item.compress_type == zipfile.ZIP_STORED
                stream.seek(item.header_offset + 26)
                name, extra = struct.unpack("<HH", stream.read(4))
                assert (item.header_offset + 30 + name + extra) % 16384 == 0
                elf(package.read(item), machine)
    print("Both Android ABIs and the APK use 16 KB page alignment")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustv1", default=os.environ.get("RUSTV1", "rustv1"))
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    parser.add_argument("--apk", action="store_true", help="also check both Android targets with SDK and NDK")
    args = parser.parse_args()
    out = ROOT / "build"
    out.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="android-app-", dir=out) as directory:
        work = Path(directory)
        kit = stage(work)
        notices(kit, work)
        jvm(kit, work, args.rustv1, args.rustc)
        screens(kit, work, args.rustv1)
        if args.apk:
            apk(kit, work, args.rustv1, args.rustc)


if __name__ == "__main__":
    main()
