"""Build the generated application as a normal Cargo binary with the project's lockfile."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path


def lock_build(stream):
    if os.name == "nt":
        import errno
        import msvcrt
        import time

        # All writers lock the same byte, including when the file is empty.
        stream.seek(0)
        while True:
            try:
                msvcrt.locking(stream.fileno(), msvcrt.LK_NBLCK, 1)
                return
            except OSError as error:
                if error.errno != errno.EACCES:
                    raise
                time.sleep(0.1)
    else:
        import fcntl

        fcntl.flock(stream, fcntl.LOCK_EX)


def build(source, output, flags):
    manifest = next(
        (
            p / "Cargo.toml"
            for p in source.resolve().parents
            if (p / "Cargo.toml").is_file()
        ),
        None,
    )
    if manifest is None:
        raise ValueError("use rust requires a Cargo.toml with a rustv_app binary")
    config = tomllib.loads(manifest.read_text())
    if not any(
        b.get("name") == "rustv_app" and b.get("path") == ".rustv/main.rs"
        for b in config.get("bin", [])
    ):
        raise ValueError(
            'declare [[bin]] name="rustv_app", path=".rustv/main.rs" in Cargo.toml'
        )
    cache = manifest.parent / ".rustv"
    cache.mkdir(exist_ok=True)
    generated = cache / "main.rs"
    if output.resolve() in (manifest.resolve(), generated.resolve()):
        raise ValueError("output aliases a build input")
    version = Path(__file__).with_name("sdk.version").read_text()
    program = (
        sys.stdin.buffer.read() + b'\nconst _: &str = env!("RUSTV_SDK_VERSION");\n'
    )
    with (cache / "build.lock").open("a+b") as lock:
        lock_build(lock)
        if not generated.exists() or generated.read_bytes() != program:
            with tempfile.NamedTemporaryFile(dir=cache, delete=False) as tmp:
                tmp.write(program)
            os.replace(tmp.name, generated)
        # Ask Cargo for check-mode dependency artifacts too. In this mode it
        # emits no executable to copy and still returns type diagnostics.
        checking = "--emit=metadata" in flags
        if checking:
            flags.remove("--emit=metadata")
        cmd = [
            "cargo",
            "rustc",
            *(["--profile", "check"] if checking else []),
            "--manifest-path",
            str(manifest),
            "--bin",
            "rustv_app",
            "--message-format=json-render-diagnostics",
            "--",
            *flags,
            "-Aunused",
            "-Anonstandard_style",
        ]
        artifacts = subprocess.check_output(
            cmd, text=True, env={**os.environ, "RUSTV_SDK_VERSION": version}
        )
        if checking:
            return
        binary = next(
            Path(e["executable"])
            for e in map(json.loads, artifacts.splitlines())
            if e.get("executable") and e["target"]["name"] == "rustv_app"
        )
        with tempfile.NamedTemporaryFile(dir=output.parent, delete=False) as tmp:
            staged = Path(tmp.name)
        try:
            shutil.copy2(binary, staged)
            os.replace(staged, output)
        finally:
            staged.unlink(missing_ok=True)


if __name__ == "__main__":
    try:
        build(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:])
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
