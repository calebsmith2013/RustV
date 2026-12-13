"""Compile and run a packaged SDK on its native OS, or Windows GNU under Wine.

    python tests/native_sdk.py /path/to/sdk --report receipt.json
    python tests/native_sdk.py /path/to/win-sdk --wine /usr/bin/wine --wine-prefix /path/to/wine
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile
import time

WINDOWS = "x86_64-pc-windows-gnu"
MACOS = "aarch64-apple-darwin"
GITBOX_HELP_SHA256 = "37a889171e695f4575bb9affcd27e29c28f1b0943bdfc13f808efb4e1cf7d1bf"
CORE = """fn main() {
    let values = ["native", "SDK"];
    print(text_join(values, " "));
}
"""
RECORDS = """use std json;
json struct Item(text name, int value);
fn check() -> result<int> {
    let row:Item = json.decode("{\\"name\\":\\"record\\",\\"value\\":42}")?;
    print(row.name);
    return ok(row.value);
}
fn main() -> int {
    match check() {
        ok(value) { if value == 42 { return 0; } return 1; }
        err(error) { stderr(error); return 1; }
    }
}
"""


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def quote_batch(value):
    if any(char in value for char in '"\r\n'):
        raise ValueError(f"unsupported filename in Wine command: {value!r}")
    return '"' + value.replace("%", "%%") + '"'


def qualify(sdk, work, wine, prefix, report):
    metadata = json.loads((sdk / "native-sdk.json").read_bytes())
    target, profile = metadata["target"], metadata["profile"]
    windows = target == WINDOWS
    native = (os.name == "nt" and windows and platform.machine().lower() in ("x86_64", "amd64")
              or platform.system() == "Darwin" and platform.machine() == "arm64" and target == MACOS)
    if not (native or (windows and wine)):
        raise ValueError(f"{target} must be tested on a matching native OS or supported Wine runner")
    if wine and not windows:
        raise ValueError("Wine can only run the Windows SDK")
    report.update(target=target, profile=profile, runner="wine" if wine else "native", path="empty", checks=[])
    exe = ".exe" if windows else ""
    driver = sdk / ("rustv1" + exe)

    def pathname(path):
        return "Z:" + str(path.resolve()).replace("/", "\\") if wine else str(path)

    def run(label, command, expected=None, data=b""):
        args = [pathname(arg) if isinstance(arg, Path) else arg for arg in command]
        env = {k: v for k, v in os.environ.items() if k.upper() in {
            "SYSTEMROOT", "WINDIR", "COMSPEC", "PATHEXT", "SYSTEMDRIVE", "PROCESSOR_ARCHITECTURE"}}
        private = {key: pathname(work) for key in ("HOME", "USERPROFILE", "LOCALAPPDATA", "APPDATA",
                         "TMP", "TEMP", "TMPDIR", "XDG_CACHE_HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME")}
        private.update(PATH="", RUSTV_SDK=pathname(sdk), GIT_CONFIG_NOSYSTEM="1")
        if wine:
            # Wine initializes a Windows PATH even with an empty Unix PATH. Set it in
            # cmd before starting the driver or program. Every executable path is absolute.
            script = work / "run.cmd"
            lines = ["@echo off", "setlocal DisableDelayedExpansion",
                     *["set " + quote_batch(k + "=" + v) for k, v in private.items()],
                     " ".join(quote_batch(arg) for arg in args), "exit /b %errorlevel%"]
            script.write_bytes(("\r\n".join(lines) + "\r\n").encode())
            args = [str(wine), "cmd", "/d", "/c", pathname(script)]
            env = {**os.environ, "WINEDEBUG": "-all", "WINEPREFIX": str(prefix)}
        else:
            env.update(private)
        start = time.perf_counter()
        result = subprocess.run(args, env=env, cwd=work, capture_output=True, input=data, timeout=900)
        check = {"name": label, "exit": result.returncode,
                 "elapsed_seconds": round(time.perf_counter() - start, 3),
                 "stdout_sha256": hashlib.sha256(result.stdout).hexdigest()}
        report["checks"].append(check)
        if result.returncode:
            raise RuntimeError(f"{label} failed ({result.returncode})\n" + result.stderr.decode(errors="replace"))
        if expected is not None and result.stdout.replace(b"\r\n", b"\n") != expected:
            raise AssertionError(f"{label} unexpected stdout: {result.stdout[:1024]!r}")
        return result.stdout

    version = (sdk / "VERSION").read_text().strip()
    run("compiler version", [driver, "--version"], ("rustv " + version + "\n").encode())
    backend_version = run("backend identity", [sdk / "backend/bin" / ("rustc" + exe), "-vV"])
    if backend_version.decode().splitlines() != metadata["compiler"]:
        raise AssertionError("packaged rustc differs from native-sdk.json")
    for label, source, expected in [("core", CORE, b"native SDK\n"), ("records", RECORDS, b"record\n")]:
        if label == "records" and profile == "core":
            continue
        rv = work / (label + ".rv")
        rv.write_text(source, encoding="utf-8")
        app = work / (label + exe)
        run("compile " + label, [driver, "build", rv, "-o", app])
        run("run " + label, [app], expected)
        report["checks"][-1]["binary_sha256"] = digest(app)
    if profile == "gitbox":
        # Place the sources under a short private path so cmd.exe's 8191-character
        # command limit remains above the real 75-module Gitbox build under Wine.
        source_files = sorted((sdk / "ports/gitbox").glob("*.rv"))
        if not source_files or not any(path.name == "main.rv" for path in source_files):
            raise AssertionError("shipped Gitbox source is missing")
        for source in source_files:
            (work / source.name).write_bytes(source.read_bytes())
        app = work / ("gitbox" + exe)
        run("compile Gitbox", [driver, "build", *[path.name for path in source_files], "-o", app])
        output = run("Gitbox help", [app, "--help"])
        if hashlib.sha256(output.replace(b"\r\n", b"\n")).hexdigest() != GITBOX_HELP_SHA256:
            raise AssertionError("Gitbox help differs from the pinned main reference")
        config = work / "config"
        run("Gitbox config init", [app, "config", "init", "--config", config])
        if b"[source github]" not in config.read_bytes():
            raise AssertionError("missing Gitbox config contents")
        workspace = work / "workspace"
        workspace.mkdir()
        (workspace / ".gitbox-mcp.toml").write_text("version = 1\n")
        request = b'{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}\n'
        response = json.loads(run("Gitbox MCP initialize", [app, "mcp", "serve", workspace], data=request))
        if response["id"] != 1 or response["result"]["serverInfo"]["name"] != "gitbox":
            raise AssertionError("Gitbox MCP initialize result mismatch")
        report.update(gitbox_sha256=digest(app), gitbox_modules=len(source_files))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sdk", type=Path)
    parser.add_argument("--wine", type=Path, help="explicit Wine executable for a Windows package")
    parser.add_argument("--wine-prefix", type=Path, help="isolated Wine environment (default new temporary prefix)")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    report = {"format": 1, "passed": False}
    try:
        with tempfile.TemporaryDirectory(prefix="rustv-native-") as tmp:
            temp = Path(tmp)
            qualify(args.sdk.resolve(), temp, args.wine.resolve() if args.wine else None,
                    (args.wine_prefix or temp / "wine").resolve(), report)
            report["passed"] = True
    finally:
        data = json.dumps(report, indent=2) + "\n"
        if args.report:
            args.report.write_text(data)
        print(data, end="")


if __name__ == "__main__":
    main()
