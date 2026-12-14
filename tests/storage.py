# SPDX-License-Identifier: GPL-3.0-only
"""Exercise named saves without accessing the user's data directory."""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile

from module_examples import ROOT, STAGES, SUFFIX, examples

MEMORY = ("RUSTV_LANTERN_PREVIEW_FILE", "RUSTV_LANTERN_RECORD", "RUSTV_LANTERN_REPLAY")


def windows_owner(root):
    # An elevated account can have a default owner different from its SID.
    # Use the Windows PowerShell runtime's file APIs directly. A shell
    # launched under pwsh can inherit an incompatible Get-Acl module.
    script = r"""
$ErrorActionPreference = "Stop"
$user = [Security.Principal.WindowsIdentity]::GetCurrent().User
$root = $env:RUSTV_TEST_SAVE_ROOT
foreach ($name in "", "app-score-demo.lock", "app-score-demo.json") {
    $file = [IO.Path]::Combine($root, $name)
    $security = if ($name) {
        [IO.File]::GetAccessControl($file)
    } else {
        [IO.Directory]::GetAccessControl($file)
    }
    $owner = $security.GetOwner([Security.Principal.SecurityIdentifier])
    if (!$user.Equals($owner) -or !$security.AreAccessRulesProtected) {
        throw "Wrong owner or inherited permissions on $file"
    }
}
"""
    subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", script],
                   env=dict(os.environ, RUSTV_TEST_SAVE_ROOT=str(root)), timeout=45, check=True)


def exercise(work, stage):
    exe = work / ("saves" + SUFFIX)
    work.mkdir()
    env = dict(os.environ, RUSTV_STORAGE_DIR=str(work))
    for key in MEMORY:
        env.pop(key, None)
    subprocess.run([stage, "build", ROOT / "tests/versioned_storage.rv", "-o", exe], check=True, timeout=180)
    assert subprocess.check_output([exe], cwd=work, env=env, text=True, timeout=30).strip() == '{"level":2,"stars":3}'
    subprocess.run([stage, "build", ROOT / "tests/storage.rv", "-o", exe], check=True, timeout=180)

    def run(*args, fail=False, **extra):
        result = subprocess.run([exe, *args], cwd=work, env=dict(env, **extra), capture_output=True,
                                text=True, encoding="utf-8", timeout=45)
        assert (result.returncode != 0) == fail, (stage, args, result.stdout, result.stderr)
        if fail:
            assert result.stderr.strip(), args
        return result.stdout.strip()

    assert run("mode") == "disk"
    assert run() == "storage checks passed"
    assert run("load") == "missing"
    root = work / "rustv-saves"
    target = root / "app-score-demo.json"
    assert run("best", "101") == "101" and run("best", "0") == "101"
    assert run("load") == "101"
    old = target.read_bytes()
    for key in MEMORY:
        isolated = {key: "memory"}
        assert run("mode", **isolated) == "memory"
        assert run("load", **isolated) == "missing"
        assert run("best", "16", **isolated) == "16"
        assert target.read_bytes() == old
    run("budget")
    run("budget", RUSTV_LANTERN_REPLAY="memory")
    run("best", "111", fail=True, RUSTV_STORAGE_DIR="relative")
    # Separate processes update a shared namespace. A late lower score must
    # not replace a new record, and independent keys must all survive.
    def high(i):
        run("save", f"slot{i}", str(i))
        assert int(run("best", str(500 + i))) >= 500 + i

    with ThreadPoolExecutor(max_workers=5) as pool:
        list(pool.map(high, [3, 12, 5, 4, 6, 1, 7, 11, 2, 9, 0, 10, 8]))
    slots = json.loads(target.read_bytes())
    assert slots == {"points": "512", **{f"slot{i}": str(i) for i in range(13)}}, slots
    if os.name == "nt":
        windows_owner(root)
    assert run("load") == "512"
    run("remove")
    assert run("load") == "missing"
    for bad in [b"{", b'{"bad key":"x"}', b'{"points":1}', b"x" * (800 * 1024)]:
        target.write_bytes(bad)
        run("best", "4", fail=True)
        assert target.read_bytes() == bad
    if os.name == "posix":
        assert stat.S_IMODE(root.stat().st_mode) & 0o077 == 0
        assert stat.S_IMODE(target.stat().st_mode) & 0o077 == 0
        target.write_bytes(old)
        target.chmod(0o644)
        run("load", fail=True)
        saved = root / "original"
        target.rename(saved)
        saved.chmod(0o600)
        target.symlink_to(saved)
        run("best", "9", fail=True)
        assert target.is_symlink() and saved.read_bytes() == old
        target.unlink()
        os.mkfifo(target, 0o600)
        run("load", fail=True)
    print(f"{stage.name} passed durable saves, concurrent writers, size limits and replay isolation")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="RustV saved games ") as path:
        work = Path(path).resolve()
        for i, stage in enumerate(STAGES):
            exercise(work / f"native {i}", stage)
        os.environ["RUSTV_STORAGE_DIR"] = str(work / "guide")
        print(f"Checked {examples(work, 'storage', 3)} storage guide examples")
