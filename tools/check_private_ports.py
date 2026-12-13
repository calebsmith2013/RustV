"""Build chosen RustV ports with only an unpacked SDK, then run their local checks.

The compiler runs inside a Linux namespace containing the SDK, .rv inputs and
a fresh scratch directory. The Python comparison scripts run on the host.
Only pass checkouts with test code that you trust.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BIN_NAMES = {"toml-cli": "toml"}


def verify(opts, port):
    name = BIN_NAMES.get(port.name, port.name)
    sources = sorted(port.glob("*.rv"))
    if not sources or not (port / "check.py").is_file():
        raise SystemExit(f"missing RustV sources or check.py in {port}")
    if (port / "Cargo.toml").exists():
        raise SystemExit(f"unexpected Cargo project in {port}")
    print(f"Compiling {name} from {len(sources)} RustV file(s)", flush=True)
    with tempfile.TemporaryDirectory(prefix="rustv-review-") as tmp:
        work = Path(tmp)
        (work / "home").mkdir()
        cmd = ["bwrap", "--die-with-parent", "--unshare-all", "--clearenv",
               "--ro-bind", opts.sdk, "/sdk", "--dir", "/src", "--bind", work, "/work",
               "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp", "--chdir", "/work",
               "--setenv", "HOME", "/work/home", "--setenv", "CARGO_HOME", "/work/home",
               "--setenv", "CARGO_NET_OFFLINE", "true", "--setenv", "PATH", "",
               "--setenv", "RUSTV_RUNTIME_SDK", opts.sdk]
        for path in sources:
            cmd.extend(["--ro-bind", path, "/src/" + path.name])
        cmd.extend(["/sdk/rustv1", "build"])
        if opts.optimize:
            cmd.append("-O")
        cmd.extend("/src/" + path.name for path in sources)
        cmd.extend(["-o", "/work/" + name])
        subprocess.run(cmd, check=True, timeout=600)
        if list((work / "home").iterdir()):
            raise RuntimeError("the compiler wrote into the empty Cargo home")
        runner = [sys.executable, port / "check.py", work / name]
        if opts.reference_dir:
            runner.extend(["--reference", opts.reference_dir / name])
        subprocess.run(runner, check=True, cwd=port, timeout=600,
                       env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sdk", type=Path, help="directory with an installed Linux SDK")
    parser.add_argument("ports", type=Path, nargs="+", help="trusted RustV review checkouts")
    parser.add_argument("--reference-dir", type=Path, help="directory of corresponding Rust binaries")
    parser.add_argument("-O", "--optimize", action="store_true")
    opts = parser.parse_args()
    opts.sdk = opts.sdk.resolve(strict=True)
    if opts.reference_dir:
        opts.reference_dir = opts.reference_dir.resolve(strict=True)
    if not shutil.which("bwrap") or not (opts.sdk / "backend").is_dir():
        parser.error("isolated verification needs Bubblewrap and a packaged Linux SDK")
    for port in opts.ports:
        verify(opts, port.resolve(strict=True))


if __name__ == "__main__":
    main()
