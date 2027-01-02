#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Run a RustV screen script in a disposable APK on an explicitly selected Android device."""
import argparse
import os
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import sys
import tempfile

KIT = Path(__file__).resolve().parent
TEST = KIT / "test"


def output(*args, timeout=60):
    return subprocess.check_output([str(arg) for arg in args], text=True, timeout=timeout).strip()


def prepare(project, script, folder, compiler, package):
    # Use only the controller. No application manifest, resources, Java
    # extensions, permissions, signing key or existing app storage.
    sources = sorted(project.glob("*.rv"))
    if not sources:
        raise ValueError("expected top-level RustV source files in the project")
    for name in ("java", "assets"):
        (folder / name).mkdir(parents=True)
    for source in sources:
        shutil.copyfile(source, folder / source.name)
    shutil.copyfile(TEST / "Runner.java", folder / "java/Runner.java")
    template = (TEST / "AndroidManifest.xml").read_text()
    (folder / "AndroidManifest.xml").write_text(template.replace("org.rustv.probe", package))
    steps = subprocess.check_output([compiler, "run", KIT / "ui.rv", TEST / "steps.rv", script], timeout=180)
    lines = [line for line in steps.split(b"\n") if line]
    if not 1 <= len(lines) <= 1024 or len(steps) > 1024 * 1024:
        raise ValueError("expected 1 to 1,024 commands and up to 1 MiB of test data")
    commands = {b"screen", b"label", b"input", b"tap", b"back", b"send", b"effect"}
    for index, line in enumerate(lines, 1):
        fields = line.split(b"\t")
        if (len(fields) != 4 or fields[0] not in commands or fields[3] or b"\r" in line
                or (fields[0] in (b"label", b"input", b"tap", b"back") and fields[1])
                or (fields[0] in (b"screen", b"back") and fields[2])):
            raise ValueError(f"unexpected output on step {index}")
        line.decode("utf-8")
    (folder / "assets/steps.txt").write_bytes(b"\n".join(lines) + b"\n")
    return len(lines)


def assemble(work, driver, abi):
    password = work / "pass"
    password.write_text(secrets.token_hex(24) + "\n")
    key = work / "test.p12"
    subprocess.run(["keytool", "-genkeypair", "-storetype", "PKCS12", "-keystore", key,
                    "-alias", "screen", "-keyalg", "RSA", "-keysize", "2048", "-validity", "2",
                    "-dname", "CN=RustV local test", "-storepass:file", password, "-keypass:file", password],
                   check=True, timeout=60)
    apk = work / "test.apk"
    subprocess.run([sys.executable, KIT / "build.py", work / "project", "--rustv1", driver,
                    "--abi", abi, "--keystore", key, "--alias", "screen", "--password-file", password,
                    "-o", apk], check=True, timeout=600)
    return apk


def check_device(adb):
    if output(*adb, "get-state") != "device":
        raise ValueError("selected device is unavailable")
    if int(output(*adb, "shell", "getprop", "ro.build.version.sdk")) < 30:
        raise ValueError("requires Android API 30 or above")
    for abi in output(*adb, "shell", "getprop", "ro.product.cpu.abilist64").split(","):
        if abi in ("arm64-v8a", "x86_64"):
            return abi
    raise ValueError("requires an ARM64 or x86-64 target")


def run_device(adb, apk, package, count):
    if output(*adb, "shell", "pm", "list", "packages", package):
        raise ValueError("test package name already exists")
    print("Installing temporary screen checks as", package, flush=True)
    installed = output(*adb, "install", "-R", "-t", apk, timeout=120)
    if "Success" not in installed.splitlines():
        raise ValueError("test installation failed")
    try:
        reply = output(*adb, "shell", "am", "instrument", "-w", "-r",
                       package + "/org.rustv.android.Runner", timeout=180)
        match = re.search(r"^INSTRUMENTATION_RESULT: rustv=(.+)$", reply, flags=re.MULTILINE)
        if not match:
            raise ValueError("instrumentation did not return a test result")
        if match[1].strip() != "passed " + str(count) or "INSTRUMENTATION_CODE: -1" not in reply.splitlines():
            raise ValueError("screen checks " + match[1].strip())
    finally:
        if output(*adb, "uninstall", package) != "Success":
            raise ValueError(f"could not remove test package {package}")
    print(f"Passed {count} Android screen checks and removed the test package")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("project", type=Path)
    parser.add_argument("script", type=Path)
    parser.add_argument("--serial", required=True, help="the exact test device serial from adb devices")
    parser.add_argument("--adb", default="adb")
    parser.add_argument("--rustv1", default=os.environ.get("RUSTV1", "rustv1"))
    args = parser.parse_args()
    if not args.serial.strip():
        parser.error("choose an explicit Android test device")
    adb = (args.adb, "-s", args.serial)
    try:
        abi = check_device(adb)
        package = "org.rustv.probe.p" + secrets.token_hex(12)
        with tempfile.TemporaryDirectory(prefix="rustv-screen-") as directory:
            work = Path(directory)
            count = prepare(args.project, args.script, work / "project", args.rustv1, package)
            apk = assemble(work, args.rustv1, abi)
            run_device(adb, apk, package, count)
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
