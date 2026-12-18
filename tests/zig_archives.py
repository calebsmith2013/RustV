# SPDX-License-Identifier: GPL-3.0-only
"""Exercise target archive creation, indexing and Rust bundling without running target code."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import build_portable_sdk as sdk


def check(target):
    sdk.BUILD.mkdir(exist_ok=True)
    version = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(s[6:] for s in version.splitlines() if s.startswith("host: "))
    env = dict(os.environ, RUSTV_PORTABLE_HOST=host)
    with tempfile.TemporaryDirectory(prefix="archive test ", dir=sdk.BUILD) as folder:
        work = Path(folder)
        native = work / ("adapter" + sdk.SUFFIX)
        subprocess.run(["rustc", "--edition=2021", ROOT / "bootstrap/zig.rs", "-o", native], check=True)
        pack = work / "pack"
        pack.mkdir()
        # Never replace another SDK build's tools.
        sdk.BUILD = work
        sdk.install_zig_wrappers(pack, target, env, native)
        suffix = "_" + target.replace("-", "_")
        generated = [Path(env[name + suffix]) for name in ("CC", "AR", "RANLIB")]
        assert all(p.is_file() for p in generated)
        # A kit must remain usable after its setup tree is gone.
        moved = pack.rename(work / "moved kit")
        shutil.rmtree(work / "portable-generated")
        cc, ar, ranlib = [moved / p.name for p in generated]
        assert {p.name for p in moved.iterdir()} == {p.name for p in generated}

        def run(*args):
            return subprocess.check_output(args, cwd=work, env=env)

        members = []
        for index in range(2):
            stem = f"object_with_long_name_{index}"
            (work / f"{stem}.c").write_text(
                f"int value_{index}(void) {{ return {index}; }}\n", encoding="utf-8")
            run(cc, "-c", stem + ".c", "-o", stem + ".o")
            members.append(stem + ".o")
        library = "libsample.a"
        run(ar, "rcS", library, *members)
        before = (work / library).read_bytes()
        run(ranlib, library)
        assert (work / library).read_bytes() != before
        assert run(ar, "t", library).decode().splitlines() == members
        (work / "bridge.rs").write_text(
            '#[link(name="sample", kind="static")]\n'
            'extern "C" { pub fn value_0() -> i32; pub fn value_1() -> i32; }\n',
            encoding="utf-8")
        run("rustc", "--edition=2021", "--crate-type=rlib", "--target", target,
            "-L", "native=.", "bridge.rs", "-o", "libbridge.rlib")
        assert (work / "libbridge.rlib").stat().st_size > 0
        print(f"Indexed and bundled {target} objects on {host}")


if __name__ == "__main__":
    check(sys.argv[1])
