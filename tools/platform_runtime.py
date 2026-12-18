# SPDX-License-Identifier: GPL-3.0-only
"""Prepare native linker inputs once. Application builds never run Zig."""

import json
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
    root = re.escape(cache.as_posix().rstrip("/"))
    pattern = rf'(?:\s|"){root}/o/([a-fA-F0-9]{{32}})/([a-zA-Z0-9._+-]+)(?=["\s]|$)'
    for key, file in re.findall(pattern, link.replace("\\", "/")):
        name = file if windows else re.sub(r"(\.so)(?:\.\d+)+$", r"\1", file)
        if name not in required and not (windows and re.fullmatch(r"api-ms-win-crt-[\w-]+\.lib", name)):
            continue
        path = cache / "o" / key / file
        if path.is_symlink() or not path.is_file() or path.resolve() != path:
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


def install_notices(sdk, targets):
    """Retain the nearby component notices when copying Zig-generated files."""
    if all(t.endswith("-apple-darwin") for t in targets):
        return
    zig = os.environ.get("ZIG", "zig")
    details = json.loads(subprocess.check_output([zig, "env"]))
    lib = Path(details["lib_dir"]).resolve()
    notices = sdk / "runtime-notices"
    notices.mkdir()
    sources = {"zig.txt": lib.parent / "LICENSE", "libunwind.txt": lib / "libunwind/LICENSE.TXT"}
    if any("-linux-" in t for t in targets):
        sources["glibc.txt"] = lib / "libc/glibc/LICENSES"
    if any("-windows-" in t for t in targets):
        sources["mingw.txt"] = lib / "libc/mingw/COPYING"
    for dest, source in sources.items():
        if source.is_file():
            shutil.copy2(source, notices / dest)
    (notices / "zig-version.txt").write_text(details["version"] + "\n", encoding="utf-8")


def install_windows_tools(dest, work, source, env):
    """Build host tools for resources and raw-dylib imports without embedding a Zig SDK."""
    zig = env.get("ZIG", "zig")
    details = json.loads(subprocess.check_output([zig, "env"], env=env))
    compiler = Path(details["lib_dir"]).resolve() / "compiler"
    root = compiler / "resinator/main.zig"
    aro = compiler / "aro/aro.zig"
    if not root.is_file() or not aro.is_file():
        raise RuntimeError("Windows resource setup needs Zig 0.14.1 with resinator and aro")
    tool = work / ("resinator" + SUFFIX)
    subprocess.run([zig, "build-exe", "-O", "ReleaseSmall", "-fstrip", "--dep", "aro",
                    f"-Mroot={root}", f"-Maro={aro}", f"-femit-bin={tool}"], env=env, check=True)
    # Zig also emits a temporary .o beside the executable. Leave it in work.
    shutil.copy2(tool, dest / tool.name)
    for name in ("windres", "dlltool"):
        subprocess.run(["rustc", "--edition=2021", "-O", "-Cstrip=symbols",
                        source / f"bootstrap/windows_{name}.rs", "-o", dest / (name + SUFFIX)],
                       check=True)


def install(pack, target, work, build, source, *, cargo=False):
    windows = "-windows-" in target
    dest = pack / "runtime"
    if target.endswith("-apple-darwin"):
        # Rust's Mach-O linker uses the external Apple SDK directly.
        return
    dest.mkdir()
    cache = Path(os.environ.get("ZIG_GLOBAL_CACHE_DIR", build / "zig-runtime")).resolve()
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
        # This COFF object contains a weak linker directive, no executable
        # code. Compile the layout assertions with the runtime's own headers.
        subprocess.run([env.get("ZIG", "zig"), "cc", "-target", TARGETS[target],
                        "-fms-extensions", "-g0", "-Werror", "-c", source / "bootstrap/windows_time.c",
                        "-o", dest / "windows-time.obj"], env=env, check=True)
        subprocess.run(["rustc", "--edition=2021", source / "bootstrap/windows_lld.rs",
                        "-o", dest / ("windows-lld" + SUFFIX)], check=True)
        if cargo:
            install_windows_tools(dest, work, source, env)
