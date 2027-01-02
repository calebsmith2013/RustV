# SPDX-License-Identifier: GPL-3.0-only
"""Measure the optional compute package on selected Linux devices."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import contract_coverage as coverage

ROOT = Path(__file__).resolve().parents[1]
SYNC = ("geometry", "cpu_rows", "execution", "graph")
NATIVE = ("lib", "replay", "cpu", "vulkan", "opencl")
SOURCES = frozenset(f"stdlib/compute/{name}.rv" for name in (*SYNC, *NATIVE))
DEVICES = {"vulkan": "vulkan", "opencl": "opencl", "opencl-cpu": "opencl"}
# These functions are shared by both device backends.
DEVICE_ONLY = {"stdlib/compute/geometry.rv/dispatch_grid", "stdlib/compute/lib.rv/grid",
               "stdlib/compute/geometry.rv/buffer_sizes",
               "stdlib/compute/lib.rv/buffers", "stdlib/compute/lib.rv/pair"}


def inputs(root):
    """Bind a report to its kernels, provider pins, builder, probes and programs."""
    for name in ("stdlib/compute/kernels/compute.comp", "stdlib/sdl.lock",
                 "tools/build_compute_sdk.py", "tools/contract_compute.py",
                 "tools/contract_coverage.py", "tests/sdk/compute.py",
                 "tests/programs/compute/buffers.rv", "tests/programs/compute/resident.rv",
                 "examples/ai/compute_resident.rv", "examples/ai/compute_graph.rv",
                 "tests/programs/compute/graphs.rv",
                 "tests/programs/compute/tensors.rv", "tests/programs/compute/chains.rv",
                 "examples/ai/compute.rv", "examples/ai/compute_marks.rv", "examples/ai/ink.rv",
                 "examples/ai/compute_loupe.rv", "examples/ai/loupe.rv", "examples/ai/loupe_samples.rv",
                 "examples/ai/loupe.safetensors"):
        yield root / name


def catalog(root=ROOT):
    digest = hashlib.sha256()
    for path in sorted([*(root / name for name in SOURCES), *inputs(root)]):
        digest.update(path.relative_to(root).as_posix().encode() + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    bodies = sorted(f"{file}/{name}" for file in SOURCES
                    for name in coverage.definitions(root / file))
    if not DEVICE_ONLY.issubset(bodies) or len(set(bodies)) != len(bodies):
        raise ValueError("inconsistent compute body inventory")
    return dict(source_id=digest.hexdigest(), bodies=bodies)


def selected(plan, devices):
    """Include CPU checks in every run. Count buffer sizing and grids only with a device."""
    providers = {DEVICES[name] for name in devices}
    omitted = tuple(f"stdlib/compute/{name}.rv/" for name in set(DEVICES.values()) - providers)
    return [key for key in plan["bodies"] if not key.startswith(omitted) and (providers or key not in DEVICE_ONLY)]


def validate(proof, plan):
    if not isinstance(proof, dict) or proof.get("source_id") != plan["source_id"]:
        raise ValueError("compute report has different inputs")
    devices = proof.get("devices")
    if (not isinstance(devices, list) or not all(isinstance(name, str) and name in DEVICES for name in devices)
            or devices != sorted(set(devices))):
        raise ValueError("invalid compute device list")
    if proof.get("hits") != selected(plan, devices):
        raise ValueError("incomplete or unknown compute function coverage")
    return proof


def measure(base, devices):
    import build_compute_sdk as builder

    plan = catalog()
    markers = {key: str(i) for i, key in enumerate(plan["bodies"])}

    def probe(key):
        return (
            ' { static FIRST: ::std::sync::Once = ::std::sync::Once::new();'
            ' FIRST.call_once(|| { let dir = ::std::env::var_os("RUSTV_COMPUTE_HITS").unwrap();'
            f' ::std::fs::File::create(::std::path::Path::new(&dir).join("{markers[key]}"))'
            '.expect("compute coverage marker"); }); }' + "\n"
        )

    def instrument(folder, providers):
        for name in ("geometry", "lib", "replay", *sorted(providers)):
            stems = SYNC if name == "geometry" else (name,)
            names = {}
            for stem in stems:
                source = f"stdlib/compute/{stem}.rv"
                if source not in SOURCES:
                    raise ValueError(f"unregistered compute source {source}")
                for key in plan["bodies"]:
                    if key.startswith(source + "/"):
                        symbol = key.rsplit("/", 1)[1]
                        if symbol in names:
                            raise ValueError(f"ambiguous compute function {symbol}")
                        names[symbol] = key
            transform = coverage.instrument if name == "geometry" else coverage.instrument_native
            target = folder / (name + ".rs")
            code = transform(target.read_text(encoding="utf-8"), names, probe)
            target.write_text(code, encoding="utf-8")

    providers = {"cpu", *(DEVICES[name] for name in devices)}
    with tempfile.TemporaryDirectory(dir=builder.BUILD, prefix=".measured-compute-") as tmp:
        folder = Path(tmp)
        sdk = builder.package(base, folder, providers, transform=instrument)
        hits = folder / "hits"
        hits.mkdir()
        subprocess.run([sys.executable, ROOT / "tests/sdk/compute.py", "--base", base,
                        "--sdk", sdk, *devices], check=True,
                       env=dict(os.environ, RUSTV_COMPUTE_HITS=str(hits)))
        reached = sorted(key for key, name in markers.items() if (hits / name).is_file())
        if missing := sorted(set(selected(plan, devices)) - set(reached)):
            raise ValueError("Compute functions not reached: " + ", ".join(missing))
        return validate(dict(source_id=plan["source_id"], devices=devices, hits=reached), catalog())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, default=ROOT / "build/standalone-sdk")
    parser.add_argument("--report", type=Path)
    parser.add_argument("devices", nargs="*", metavar="vulkan|opencl|opencl-cpu")
    args = parser.parse_args()
    if set(args.devices) - set(DEVICES):
        parser.error("supported devices are vulkan, opencl and opencl-cpu")
    proof = measure(args.base.resolve(), sorted(set(args.devices)))
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile("w", dir=args.report.parent, delete=False) as output:
            json.dump(proof, output, sort_keys=True)
            output.write("\n")
        Path(output.name).replace(args.report)
    print(f"Compute functions reached {len(proof['hits'])}/{len(catalog()['bodies'])} "
          f"on {', '.join(['cpu', *proof['devices']])}")
