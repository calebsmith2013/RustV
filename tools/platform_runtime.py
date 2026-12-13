# SPDX-License-Identifier: GPL-3.0-only
"""Prepare native linker inputs once. Application builds never run Zig."""

import os
from pathlib import Path
import re
import shutil
import subprocess

SUFFIX = ".exe" if os.name == "nt" else ""
TARGETS = {
    "x86_64-unknown-linux-gnu": "x86_64-linux-gnu",
    "aarch64-unknown-linux-gnu": "aarch64-linux-gnu",
    "x86_64-pc-windows-gnu": "x86_64-windows-gnu",
    "x86_64-apple-darwin": "x86_64-macos",
    "aarch64-apple-darwin": "aarch64-macos",
}
WINDOWS_LIBS = (
    "bcrypt", "advapi32", "kernel32", "ntdll", "userenv", "ws2_32", "dbghelp",
    "user32", "shell32", "ole32", "crypt32", "secur32", "iphlpapi", "gdi32", "psapi",
)
LINUX_LIBS = ("c", "dl", "m", "pthread", "resolv", "rt", "util")
WINDOWS_START = {"crt2.obj", "libmingw32.lib", "unwind.lib", "compiler_rt.lib"}
LINUX_START = {"Scrt1.o", "libc_nonshared.a", "libcompiler_rt.a", "libunwind.a"}


def runtime_inputs(cache, trace, windows):
    """Select only the final probe link's named runtime inputs from Zig's object cache."""
    flavor = "lld-link " if windows else "ld.lld "
    link = next((line for line in reversed(trace.splitlines()) if line.startswith(flavor)), None)
    if link is None:
        raise RuntimeError("Zig did not report the expected LLD command, try Zig 0.14.1")
    # Do not split paths on whitespace or copy arbitrary files from compiler
    # output. Resolve object IDs relative to the explicitly selected cache.
    paths = {}
    required = ((WINDOWS_START | {name + ".lib" for name in WINDOWS_LIBS}) if windows else
                (LINUX_START | {"lib" + name + ".so" for name in LINUX_LIBS}))
    for key, file in re.findall(r'[/\\]o[/\\]([a-fA-F0-9]{32})[/\\]([a-zA-Z0-9._+-]+)', link):
        name = file if windows else re.sub(r"(\.so)(?:\.\d+)+$", r"\1", file)
        if name not in required and not (windows and re.fullmatch(r"api-ms-win-crt-[\w-]+\.lib", name)):
            continue
        path = cache / "o" / key / file
        if path.is_symlink() or not path.is_file() or not path.resolve().is_relative_to(cache.resolve()):
            raise RuntimeError(f"invalid Zig runtime input for {name}")
        if paths.setdefault(name, path) != path:
            raise RuntimeError(f"conflicting runtime inputs for {name}")
    missing = sorted(required - paths.keys())
    if missing:
        raise RuntimeError("missing Zig linker inputs: " + ", ".join(missing))
    if windows and not any(name.startswith("api-ms-win-crt-runtime-") for name in paths):
        raise RuntimeError("missing Windows UCRT import libraries")
    if not windows:
        # rustc requests -lgcc_s. Zig's Linux driver resolves it to LLVM unwind.
        paths["libgcc_s.a"] = paths.pop("libunwind.a")
    return paths


def install(pack, target, work, build, source):
    windows = "-windows-" in target
    dest = pack / "runtime"
    dest.mkdir()
    if target.endswith("-apple-darwin"):
        # Rust's Mach-O linker uses the external Apple SDK directly.
        return
    cache = Path(os.environ.get("ZIG_GLOBAL_CACHE_DIR", build / "zig-runtime")).absolute()
    cache.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, ZIG_GLOBAL_CACHE_DIR=str(cache))
    probe = work / "probe.c"
    probe.write_text("int main(void) { return 0; }\n", encoding="ascii")
    flags = (["-lunwind", *["-l" + lib for lib in WINDOWS_LIBS]] if windows
             else ["-pie", "-lgcc_s", "-lm", "-lpthread", "-lutil", "-lrt", "-ldl"])
    exe = work / ("probe-" + target + (".exe" if windows else ""))
    command = [env.get("ZIG", "zig"), "cc", "-target", TARGETS[target], "-v",
               "-nodefaultlibs", "-lc", *flags, probe, "-o", exe]
    result = subprocess.run(command, env=env, stderr=subprocess.PIPE)
    trace = result.stderr.decode("utf-8", errors="replace")
    if result.returncode:
        raise RuntimeError(f"{target} runtime probe failed\n{trace[-3000:]}")
    for name, path in runtime_inputs(cache, trace, windows).items():
        shutil.copy2(path, dest / name)
    if windows:
        subprocess.run(["rustc", "--edition=2021", source / "bootstrap/windows_lld.rs",
                        "-o", dest / ("windows-lld" + SUFFIX)], check=True)
