"""Compile API examples as written, without running native code that may modify files."""
import argparse
import base64
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from functools import partial
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
DRIVER = BUILD / "rustv1"
LANTERN = Path(os.getenv("RUSTV_LANTERN_SDK", BUILD / "lantern-local")).resolve()
ENGINE = LANTERN / "lantern-engine"
MANUAL = BUILD / "site/compiled/manual.js"


def compile_example(example, *, check_only=False):
    key, source, assets, requires_engine = example
    with tempfile.TemporaryDirectory(prefix="api-", dir=BUILD) as temporary:
        directory = Path(temporary)
        path = directory / "main.rv"
        path.write_text(source)
        for name, data in assets:
            asset = directory / base64.b64decode(name).decode()
            assert asset.resolve().is_relative_to(directory)
            asset.parent.mkdir(parents=True, exist_ok=True)
            asset.write_bytes(base64.b64decode(data))

        def run(*args):
            result = subprocess.run(args, cwd=directory, capture_output=True, text=True, timeout=120,
                                    env={**os.environ, "CARGO_NET_OFFLINE": "true"})
            if result.returncode:
                raise RuntimeError(f"{key} failed\n{result.stdout}{result.stderr}")

        if "use lantern engine;" in source:
            run(DRIVER, "emit-sync", path, "-o", "callback.rs")
            library = ENGINE / "liblantern_engine.rlib"
            if not library.exists():
                return "emitted (host SDK unavailable)"
            run("rustc", "--edition=2024", "--crate-type=lib", "--emit=metadata", "--extern",
                f"lantern_engine={library}", "-L", ENGINE, "callback.rs")
            return "type-checked host callbacks"
        if "use native;" in source:
            run(DRIVER, "emit-header", path, "-o", "example.h")
            if not check_only:
                run(DRIVER, "build-lib", path, "-o", "example.a")
            run(DRIVER, "emit-sync", "--slices", path, "-o", "slices.rs")
            run("rustc", "--edition=2024", "--crate-type=lib", "--emit=metadata", "slices.rs")
            return "headers and slice modules" if check_only else "native libraries and slice modules"
        if check_only:
            run(DRIVER, "check", path)
            return "type-checked Lantern programs" if requires_engine else "type-checked programs"
        driver = LANTERN / "rustv1" if requires_engine else DRIVER
        if requires_engine and not driver.exists():
            run(DRIVER, "check", path)
            return "type-checked Lantern programs"
        run(driver, "build", path, "-o", "program")
        return "compiled programs"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true",
                        help="use the core SDK to type-check programs without linking")
    options = parser.parse_args()
    if "RUSTV_LANTERN_SDK" in os.environ and not (LANTERN / "rustv1").exists():
        raise SystemExit(f"Missing compiler in RUSTV_LANTERN_SDK={LANTERN}")
    manual = json.loads(MANUAL.read_text().split(" = ", 1)[1].strip().removesuffix(";"))
    files = {item["id"]: item.get("files", []) for item in manual["lessons"]}
    calls = {item["name"]: item for item in manual["api"]}
    tasks = []
    for module, guide in manual["apiGuides"].items():
        for topic in guide["topics"]:
            key = module + "/" + topic["id"]
            # A core example can present its result with an engine call, as
            # lantern.shade does with lantern.frame. Check the whole program.
            engine = any(calls[name]["platform"] == "engine" for name in topic["uses"])
            assets = topic.get("files") or files.get(topic.get("assets"), [])
            tasks.append((key, topic["source"], assets, engine))
    with ThreadPoolExecutor(max_workers=min(3, os.cpu_count() or 1)) as pool:
        totals = Counter(pool.map(partial(compile_example, check_only=options.check), tasks))
    print(f"{len(tasks)} API examples · " + ", ".join(f"{n} {name}" for name, n in totals.items()))


if __name__ == "__main__":
    main()
