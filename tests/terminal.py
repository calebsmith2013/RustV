"""Exercise terminal formatting, completion, checked arithmetic and stream offsets."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
if len(sys.argv) > 1:
    sdk = Path(sys.argv[1]).resolve()
    drivers = [sdk / "rustv1" if sdk.is_dir() else sdk]
else:
    drivers = [ROOT / "build" / stage for stage in ("rustv0", "rustv1")]

with tempfile.TemporaryDirectory() as temp:
    work = Path(temp)
    app = work / "probe"
    path = work / "input"
    path.write_bytes(b"abc\n0123456789")
    env = {"HOME": temp, "CARGO_HOME": temp, "PATH": "", "NO_COLOR": "1", "TERM": "dumb"}
    for driver in drivers:
        subprocess.run([driver, "build", ROOT / "tests/terminal.rv", "-o", app], check=True,
                       env=env if len(sys.argv) > 1 else None)
        read, write = os.pipe()
        try:
            os.write(write, b"abcdef")
            os.close(write)
            argv = [app, path]
            if Path("/proc/self/fd").is_dir():
                argv.append(f"/proc/self/fd/{read}")
            proc = subprocess.run(argv, input=b"01234567", pass_fds=(read,), capture_output=True,
                                  timeout=15, env=env)
            assert (proc.returncode, proc.stdout, proc.stderr) == (0, b"", b""), proc
        finally:
            os.close(read)

    # Optimization keeps runtime arithmetic checked. The value depends on
    # the program inputs so that the backend cannot reject it as a constant.
    overflow = work / "overflow.rv"
    overflow.write_text('fn main() -> result<unit> { print(int_text(parse_int(path_text(args()[0])?)? + 1)); return ok(()); }')
    for opts in [[], ["-O"]]:
        subprocess.run([drivers[-1], "build", *opts, overflow, "-o", app], check=True,
                       env=env if len(sys.argv) > 1 else None)
        good = subprocess.run([app, "42"], capture_output=True, env=env, timeout=10)
        assert (good.returncode, good.stdout) == (0, b"43\n"), good
        bad = subprocess.run([app, str(2**64 - 1)], capture_output=True, env=env, timeout=10)
        assert bad.returncode and b"overflow" in bad.stderr, bad
