# SPDX-License-Identifier: GPL-3.0-only
"""Check the optional data libraries without building any application dependencies."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile

from portable_sdk import SUFFIX, check_target

LIBRARIES = ("chrono", "chrono_tz", "ipnet", "rusqlite", "serde", "serde_json", "tokio",
             "tracing", "uuid")
SOURCE = Path(__file__).resolve().with_suffix(".rs")


def check(sdk, work):
    driver = sdk / ("rustv1" + SUFFIX)
    env = os.environ.copy()
    env.pop("RUSTV_TARGET_DIR", None)
    host_mode = b"--rust-host" in subprocess.check_output([driver, "--help"], env=env, timeout=30)
    targets = subprocess.check_output([driver, "targets"], text=True, env=env, timeout=30).splitlines()
    assert targets
    for target in targets:
        pack = sdk / "targets" / target if (sdk / "targets").is_dir() else sdk
        manifest = (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
        assert "data-libs" in manifest, f"rebuild {target} with --data-libs"
        host, = (line.split()[1] for line in manifest if line.startswith("host: "))
        output = work / (target + (".exe" if "-windows-" in target else ""))
        if host_mode:
            command = [driver, "build", "--sdk-only", "--rust-host", SOURCE, "--target", target,
                       "--deny-warnings"]
            for name in LIBRARIES:
                command.extend(["--sdk-crate", name])
        else:
            embedded = sdk / "toolchain/rust/bin" / ("rustc" + SUFFIX)
            deps = pack / "stdlib-deps"
            command = [embedded if embedded.is_file() else "rustc", "--edition=2024", "-Dwarnings",
                       "--target", target, "-L", deps, SOURCE]
            if host != target:
                command.append("--emit=metadata")
            for name in LIBRARIES:
                path, = deps.glob(f"lib{name}-*.rlib")
                command.extend(["--extern", f"{name}={path}"])
        subprocess.run([*command, "-o", output], cwd=work, env=env, check=True, timeout=180)
        if host_mode or host == target:
            check_target(output, target)
        if host == target:
            subprocess.run([output], cwd=work, env=env, check=True, timeout=30)
        print(target, "ran" if host == target else "linked" if host_mode else "type checked")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/portable_data.py SDK")
    with tempfile.TemporaryDirectory(prefix="portable data ") as directory:
        check(Path(sys.argv[1]).resolve(), Path(directory))
