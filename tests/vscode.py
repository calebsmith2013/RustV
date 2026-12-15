# SPDX-License-Identifier: GPL-3.0-only
"""Run inside a fresh Code profile, with either the checkout or a .vsix."""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import zipfile

root = Path(__file__).resolve().parents[1]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else root / "build/rustv").resolve()
extension = root / ".vscode/extensions/rustv"
code = shutil.which(os.environ.get("CODE", "code"))
if not code:
    raise SystemExit("Put VS Code on PATH or set CODE to its CLI")

with tempfile.TemporaryDirectory(prefix="rustv-editor-") as tmp:
    temp = Path(tmp).resolve()
    data = temp / "data"
    user = data / "User"
    user.mkdir(parents=True)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    (user / "settings.json").write_text(json.dumps({
        "rustv.server.path": str(driver),
        "rustv.preview.openBrowser": False,
        "rustv.preview.port": port,
        "telemetry.telemetryLevel": "off", "extensions.autoUpdate": False,
        "extensions.autoCheckUpdates": False, "update.mode": "none",
        "workbench.startupEditor": "none", "window.restoreWindows": "none",
    }))
    folder = temp / "Score board"
    shutil.copytree(root / "examples/modules", folder, ignore=shutil.ignore_patterns(".rustv"))
    if not os.environ.get('RUSTV_EDITOR_ONLY'):
        game = folder / "Cloud & Moon"
        subprocess.run([driver, "new", "--lantern", game], check=True, stdout=subprocess.PIPE, timeout=20)
        (game / "tests").mkdir(exist_ok=True)
        (game / "tests/flight.rv").write_text("fn test_score() -> bool { true }\n")
    if len(sys.argv) > 2:
        with zipfile.ZipFile(sys.argv[2]) as package:
            package.extractall(temp / "unpacked")
            extension = temp / "unpacked/extension"
    env = os.environ.copy()
    for var in list(env):
        if var.startswith("VSCODE_") or var == "ELECTRON_RUN_AS_NODE":
            env.pop(var)
    run = subprocess.run([code, "--wait", "--verbose", "--user-data-dir=" + str(data), "--extensions-dir=" + str(temp / "extensions"),
                    "--disable-workspace-trust", "--disable-extensions", "--disable-gpu", "--skip-welcome",
                    "--skip-release-notes", "--disable-telemetry", "--disable-updates",
                    "--extensionDevelopmentPath=" + str(extension),
                    "--extensionTestsPath=" + str(root / "tests/vscode.cjs"), str(folder)],
                   cwd=temp, env=env, timeout=140, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if run.returncode or not (folder / "tested").exists():
        print(run.stdout.decode(errors="replace")[-12000:])
        raise SystemExit("Extension host tests failed")
    assert (folder / "tested").read_text() == "passed\n"
print("RustV VS Code extension host checks passed")
