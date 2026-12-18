# SPDX-License-Identifier: GPL-3.0-only
"""Compare optimized native SDK applications across clean source trees."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else root / "build/rustv1").resolve()
env = os.environ.copy()
env.pop("RUSTV_INCREMENTAL_DIR", None)
env["RUSTV_FORCE_REBUILD"] = "1"
bundled_macos = sys.platform == "darwin" and (driver.parent / "toolchain/rust").is_dir()
if bundled_macos:
    env.pop("DYLD_LIBRARY_PATH", None)
    env.pop("DYLD_FALLBACK_LIBRARY_PATH", None)


def build(work, optimize):
    output = work / ("sample.exe" if os.name == "nt" else "sample")
    args = [driver, "build"]
    if optimize:
        args.append("-O")
    if bundled_macos and optimize:
        result = subprocess.run([*args, "app", "-o", output], cwd=work, timeout=180,
                                env=env, capture_output=True, text=True)
        assert result.returncode == 0, (result.stdout, result.stderr)
        assert "rust-objcopy` failed" not in result.stderr, result.stderr
    else:
        subprocess.run([*args, "app", "-o", output], cwd=work, check=True, timeout=180, env=env)
    assert subprocess.check_output([output], cwd=work, timeout=30, text=True) == "light 42\n"
    code = output.read_bytes()
    assert os.fsencode(work) not in code, "absolute input path in executable"
    output.unlink()
    return code


with tempfile.TemporaryDirectory(prefix="RustV paths ") as temp:
    copies = []
    for name in ("one", "longer project directory # 2"):
        work = Path(temp) / name
        project = work / "app"
        project.mkdir(parents=True)
        dep = work / "shared"
        dep.mkdir()
        (project / "RustV.toml").write_text('[package]\nname="say"\n[dependencies]\nshared="../shared"\n')
        (project / "main.rv").write_text('use local message;\nfn main() { print(f"{message.value()} {quantity()}"); }\n')
        (project / "calc.rv").write_text("fn quantity() -> int { 40 + 2 }\n")
        (dep / "lib.rv").write_text('module message;\npub fn value() -> text { embed_text("hello.txt") }\n')
        (dep / "hello.txt").write_text("light")
        if not copies:
            normal = build(work, False)
        copies.append(build(work, True))
    assert copies[0] == copies[1], [hashlib.sha256(data).hexdigest() for data in copies]
    print("Identical clean optimized builds with a local library and embedded asset",
          f"({len(normal):,} development bytes, {len(copies[0]):,} optimized bytes)")
