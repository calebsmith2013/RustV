# SPDX-License-Identifier: GPL-3.0-only
"""Measure the RustV compiler components by regenerating them with each stage."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"


def inspect(source, stages, folder):
    content = source.read_bytes()
    text = content.decode("utf-8")
    emitted = []
    for stage in stages:
        target = folder / f"{source.stem}-{stage.name}.rs"
        subprocess.run([stage, "emit-module", source, "-o", target], check=True)
        emitted.append(target.read_bytes())
    if len(set(emitted)) != 1:
        mismatch = next(i for i, value in enumerate(emitted) if value != emitted[0])
        raise SystemExit(f"{source.name} differs between {stages[0].name} and {stages[mismatch].name}")
    # Count directly declared functions. Source size alone isn't a measure
    # of how much compiler behavior is independent of the host.
    return {
        "source": source.relative_to(ROOT).as_posix(),
        "source_sha256": hashlib.sha256(content).hexdigest(),
        "functions": len(re.findall(r"^(?:pub\s+)?fn\s+\w+", text, re.MULTILINE)),
        "code_lines": sum(1 for line in text.splitlines() if line.strip() and not line.lstrip().startswith("//")),
        "generated_bytes": len(emitted[0]),
        "generated_sha256": hashlib.sha256(emitted[0]).hexdigest(),
    }


def main():
    stages = [BUILD / f"rustv{i}" for i in range(3)]
    sources = sorted((ROOT / "compiler").glob("*.rv"))
    if not sources:
        raise SystemExit("No RustV compiler sources found")
    output = BUILD / "bootstrap-progress.json"
    with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
        folder = Path(tmp)
        results = [inspect(source, stages, folder) for source in sources]
        # The installed compiler runs the assembled synchronous frontend.
        # Verify that exact input as well as each asynchronous module above.
        bundles = []
        for stage in stages:
            target = folder / f"frontend-{stage.name}.rs"
            subprocess.run([stage, "emit-sync", "--inline", *sources, "-o", target], check=True)
            bundles.append(target.read_bytes())
        if len(set(bundles)) != 1:
            raise SystemExit("The assembled synchronous frontend differs between stages")
        for suffix in ("", "-stage2"):
            built = BUILD / f"scanner{suffix}.rs"
            if not built.is_file() or built.read_bytes() != bundles[0]:
                raise SystemExit(f"Rebuilt frontend differs from {built.name}. Check the stage inputs.")
        target.replace(BUILD / "scanner-stage3.rs")
        report = {
            "version": (ROOT / "VERSION").read_text().strip(),
            "stages": [stage.name for stage in stages],
            "components": results,
            "frontend_sha256": hashlib.sha256(bundles[0]).hexdigest(),
            "totals": {field: sum(row[field] for row in results)
                       for field in ("functions", "code_lines", "generated_bytes")},
        }
        temp = folder / "progress.json"
        temp.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        temp.replace(output)
    print("RustV compiler sources      Functions   Code lines   Generated SHA-256 prefix")
    for row in results:
        print(f"{row['source']:27} {row['functions']:9} {row['code_lines']:12}   {row['generated_sha256'][:16]}")
    print(f"{len(results)} components, {report['totals']['functions']} RustV functions. "
          f"All {len(stages)} stages emitted identical code for each component.")
    print(output.relative_to(ROOT))


if __name__ == "__main__":
    main()
