# SPDX-License-Identifier: GPL-3.0-only
"""Replay a local Git revision's standalone RustV sources against all three stages."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"


def snapshot(revision, work):
    # Resolve the name once. A moving branch must not change the inputs
    # or the version halfway through the comparison.
    commit = subprocess.check_output(
        ["git", "rev-parse", "--verify", "--end-of-options", revision + "^{commit}"],
        cwd=ROOT, text=True,
    ).strip()
    archive = work / "sources.zip"
    subprocess.run(["git", "archive", "--format=zip", "-0", "-o", archive, commit],
                   cwd=ROOT, check=True)
    sources = work / "sources"
    with zipfile.ZipFile(archive) as files:
        files.extractall(sources)
    return commit, sources


def invoke(driver, root, *args):
    result = subprocess.run([driver, *args], cwd=root, timeout=60, capture_output=True,
                            env=dict(os.environ, RUSTV_RAW_ERRORS="0"))
    # A crash, timeout or missing tool is never a rejected language sample.
    if result.returncode and (result.returncode != 1 or not result.stderr.startswith(b"rustv: ")):
        raise RuntimeError(f"{driver.name} {args[0]} exited {result.returncode} on {args!r}\n"
                           + result.stderr.decode("utf-8", errors="replace"))
    return result


def emit(driver, root, source, target):
    target.unlink(missing_ok=True)
    result = invoke(driver, root, "emit-module", source, "-o", target)
    if result.returncode:
        if target.exists():
            raise RuntimeError(f"Unexpected failure from {driver.name} on {source}: {result.stderr!r}")
        return None, result.stderr.decode("utf-8", errors="replace").strip()
    return hashlib.sha256(target.read_bytes()).hexdigest(), ""


def replay(reference, stages, sources, work, lint):
    expected = (sources / "VERSION").read_text(encoding="utf-8").strip()
    actual = subprocess.check_output([reference, "--version"], text=True, timeout=20).strip()
    if actual != "rustv " + expected:
        raise ValueError(f"Expected reference rustv {expected}, got {actual}")
    checked, skipped, failures = [], [], []
    lint_rejections = []
    output = work / "module.rs"
    for path in sorted(sources.rglob("*.rv")):
        if not path.is_file():
            continue
        source = path.relative_to(sources).as_posix()
        baseline, _ = emit(reference, sources, source, output)
        if baseline is None:
            skipped.append(source)
            continue
        checked.append(source)
        # Emission can improve from release to release. Only compare bytes
        # among the current stages, using the reference to select inputs.
        results = [emit(stage, sources, source, output) for stage in stages]
        if any(error for _, error in results):
            for stage, (_, error) in zip(stages, results):
                if error:
                    failures.append(f"{source} rejected by {stage.name}\n{error}")
        elif len(set(results)) != 1:
            failures.append(f"{source} emitted different code across stages")
        if lint:
            reports = [invoke(stage, sources, "lint", "--json", source) for stage in stages]
            if len({(r.returncode, r.stdout, r.stderr) for r in reports}) != 1:
                failures.append(f"{source} produced different lint diagnostics across stages")
            elif reports[0].returncode:
                # Unlike module emission, lint expects all declarations. A
                # component can depend on symbols from a sibling source.
                lint_rejections.append(source)
            elif not isinstance(json.loads(reports[0].stdout), list):
                failures.append(f"{source} produced an invalid lint report")
        if len(checked) % 100 == 0:
            print(f"Checked {len(checked)} sources", flush=True)
    if not checked:
        raise ValueError("The reference accepted no standalone sources")
    return dict(reference=expected, checked=checked, skipped=skipped, failures=failures,
                lint=lint, lint_rejections=lint_rejections)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", required=True, type=Path, help="compiler matching the source revision")
    parser.add_argument("--revision", default="v0.0.4", help="local Git commit or tag (default v0.0.4)")
    parser.add_argument("--lint", action="store_true", help="also compare lint output and exit codes")
    args = parser.parse_args()
    exe = ".exe" if os.name == "nt" else ""
    stages = [BUILD / f"rustv{i}{exe}" for i in range(3)]
    version = (ROOT / "VERSION").read_text(encoding="utf-8").strip()
    for stage in stages:
        if not stage.is_file():
            raise SystemExit(f"Missing {stage.name}. Run `make build/rustv2` to build all three stages.")
        installed = subprocess.check_output([stage, "--version"], text=True, timeout=20).strip()
        if installed != "rustv " + version:
            raise SystemExit(f"Rebuild {stage.name} for RustV {version}")
    BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="compatibility-", dir=BUILD) as tmp:
        work = Path(tmp)
        commit, sources = snapshot(args.revision, work)
        report = replay(args.reference.resolve(), stages, sources, work, args.lint)
        report["revision"] = commit
        report["version"] = version
        output = BUILD / "source-compatibility.json"
        temporary = work / output.name
        temporary.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        temporary.replace(output)
    print(f"RustV {report['reference']} emitted {len(report['checked'])} modules. "
          f"Skipped {len(report['skipped'])} rejected by the reference.")
    if args.lint:
        print(f"All stages rejected {len(report['lint_rejections'])} of those inputs in standalone lint.")
    if report["failures"]:
        raise SystemExit("\n".join(report["failures"]))
    print(f"All three stages matched. Report saved in {output.relative_to(ROOT)}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError, zipfile.BadZipFile) as error:
        raise SystemExit(str(error)) from None
