# SPDX-License-Identifier: GPL-3.0-only
"""Package the dependency-free RustV workspace extension with VSCE."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / ".vscode/extensions/rustv"


def package():
    vsce = shutil.which(os.environ.get("VSCE", "vsce"))
    if not vsce:
        raise SystemExit("Install @vscode/vsce or set VSCE to its executable")
    metadata = json.loads((SOURCE / "package.json").read_text())
    output = ROOT / "build" / f"rustv-{metadata['version']}.vsix"
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="rustv-extension-") as tmp:
        stage = Path(tmp) / "extension"
        stage.mkdir()
        paths = [
            "README.md", "package.json", "extension.js", "client.js", "new-game.js",
            "language-configuration.json", metadata["contributes"]["grammars"][0]["path"],
        ]
        for name in paths:
            (stage / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(SOURCE / name, stage / name)
        shutil.copyfile(ROOT / "LICENSE", stage / "LICENSE")
        (stage / ".vscodeignore").write_text("# All packaged paths are explicitly staged.\n")
        artifact = Path(tmp) / output.name
        subprocess.run([vsce, "package", "--no-dependencies", "--out", artifact], cwd=stage, check=True)
        with zipfile.ZipFile(artifact) as z:
            for name in ["LICENSE", *paths]:
                entry = "extension/" + ("readme.md" if name == "README.md" else Path(name).as_posix())
                if entry not in z.namelist() and name == "LICENSE":
                    entry += ".txt"
                if z.read(entry) != (stage / name).read_bytes():
                    raise SystemExit(f"VSIX content changed for {name}")
        shutil.copyfile(artifact, output)
    print(output)


if __name__ == "__main__":
    package()
