# SPDX-License-Identifier: GPL-3.0-only
"""Run RustV native, SDL, rendering and audio kernels through their checked slice adapters."""
import os
from pathlib import Path
import re
import subprocess
import tempfile
from types import SimpleNamespace

import contract_coverage
import contract_sites
from sdk_packages import core_source

ROOT = Path(__file__).resolve().parents[1]
TESTS = Path("tests/contracts")
CASE = re.compile(r"^export fn (test_\w+)\(", re.M)
DECLARATION = re.compile(r"^(export )?fn (\w+)\b", re.M)


# The native prelude reuses the SDK codecs internally. Even their exported
# free functions (e.g. deflate) are not public native ABI entries. Keep
# decoder-only fragments in sync with native_algorithms in synchronous.rs.
NATIVE_HELPERS = (
    "deflate", "inflate", "raster_binary", "raster_png_blocks", "raster_photo_blocks",
    "raster_jpeg", "raster_jpeg_dct", "raster_jpeg_lossless", "raster_jpeg_layout",
    "raster_jpeg_pixels", "raster_jpeg_scan", "raster_jpeg_tables",
    "raster_vp8", "raster_vp8_filter", "raster_vp8_frame", "raster_vp8_modes",
    "raster_vp8_pixels", "raster_vp8_predict", "raster_vp8_tables", "raster_vp8_transform",
    "raster_webp", "raster_webp_lossless", "raster_webp_prefix", "raster_webp_transform",
)


def sources(root):
    # Keep the build order within SDL_KERNELS and each codec.
    codecs = (name for group in contract_coverage.CODEC_MODULES.values() for name in group)
    extra = ("mesh", "ink", "stamp", "sound", "notes", "light_pass", "checksum", "git_http", *codecs)
    return [*sorted((root / "stdlib/sdl/src").glob("*.rv")),
            *(core_source(name, root) for name in dict.fromkeys(extra))]


def native_sources(root):
    # native_core.rv imports the synchronous runtime for --export-runtime.
    # It is built separately from the native ABI's allocation-free kernels.
    kernels = (p for p in (root / "core/native").glob("native_*.rv") if p.name != "native_core.rv")
    return [*sorted(kernels), root / "core/initrd/cpio.rv", root / "core/uefi/disk_tables.rv",
            root / "core/uefi/fat_tables.rv", *(core_source(name, root) for name in NATIVE_HELPERS)]


def source_prefixes(root):
    files = dict.fromkeys(sources(root), "kernel.")
    files.update(dict.fromkeys(native_sources(root), "kernel.native."))
    return files


def origins(root):
    paths = {}
    # The stream codec and the native image helpers both compile
    # DEFLATE. Attribute both spellings to the same source body.
    for group, prefix in ((sources(root), "kernel."), (native_sources(root), "kernel.native.")):
        for path in group:
            relative = path.relative_to(root).as_posix()
            for name in contract_coverage.definitions(path):
                paths[prefix + name] = f"{relative}/{name}"
    return paths


def source_hits(root, suites):
    # A kernel wrapper and its native implementation can have identical
    # names. Resolve the complete probe key before sharing a helper hit.
    paths = origins(root)
    return {paths[key] for suite in suites for row in suite["results"].values()
            for key in row.get("hits", ()) if key in paths}


def functions(root):
    names = {}
    for file in sources(root):
        for exported, name in DECLARATION.findall(file.read_text(encoding="utf-8")):
            if name in names:
                raise ValueError(f"duplicate kernel function {name}")
            names[name] = bool(exported)
    # The slice ABI embeds these RustV definitions under native. Non-private
    # names are callable from the kernel source, with no export modifier.
    for file in native_sources(root):
        for _, name in DECLARATION.findall(file.read_text(encoding="utf-8")):
            if "native." + name in names:
                raise ValueError(f"duplicate native function {name}")
            names["native." + name] = file.stem not in NATIVE_HELPERS and not name.startswith("_")
    return names


def declarations(cases, root):
    # Share the fixed values from the ordinary test harness. Only the
    # unsigned constant expressions used for edges are needed here.
    code = (root / TESTS / "support.rv").read_text(encoding="utf-8")
    edges = re.search(r"let edges = \[([^]]+)\];", code)
    if not edges or not re.fullmatch(r"[,\s0-9a-fx<\-]+", edges[1].replace("MAX_INT", "0")):
        raise ValueError("unrecognized fixed inputs in tests/contracts/support.rv")
    literals = edges[1].replace("MAX_INT", "u64::MAX")
    rows = []
    for name in cases:
        kind = "Arrays" if name.startswith("test_kernel_typed_") else "Bytes"
        rows.append(f'    ("{name}", Case::{kind}(rustv::rv_{name})),')
    table = "\n".join(rows)
    return f"const EDGES: &[u64] = &[{literals}];\nconst CASES: &[(&str, Case)] = &[\n{table}\n];\n"


def build(work, suites, stage, invoke, timeout, root, names, sdk, sites, rustc_flags=()):
    driver = sdk / f"rustv{stage}"
    env = dict(os.environ, TMPDIR=str(work))
    env.pop("RUSTV_CONTRACT_SDK", None)
    fixtures = [root / TESTS / "kernel_support.rv"]
    if any(s["name"] == "kernel.records" for s in suites):
        # Generate the actual native reader and writer in the private work directory.
        generator = [driver, "run", "--sdk-only", root / TESTS / "packed_fixture.rv",
                     root / TESTS / "packed_kernel.rv"]
        code, (_, details) = invoke(generator, work, env, timeout)
        if code or not (work / "sample.rv").is_file():
            return details or f"Packed fixture generation failed (exit {code})"
        fixtures.extend([root / TESTS / "packed_reference.rv", work / "sample.rv"])
    module = work / "kernel.rs"
    # Use stable labels from the frozen tree. The compiler also embeds
    # the native kernels from its own prelude under relative core/ paths.
    env["RUSTV_CONTRACT_KERNEL"] = "1"
    if sites is not None:
        env["RUSTV_CONTRACT_SDK"] = " ".join(sorted(sites.files))
    relative = [source.relative_to(root).as_posix() for source in sources(root)]
    command = [driver, "emit-sync", "--slices", *relative, "core/random/random_draw.rv",
               *fixtures, *(root / s["source"] for s in suites), "-o", module]
    code, (_, details) = invoke(command, root, env, timeout)
    env.pop("RUSTV_CONTRACT_SDK", None)
    env.pop("RUSTV_CONTRACT_KERNEL")
    if code:
        return details or f"Kernel emission failed (exit {code})"
    # The exported wrappers are outside inner. Count the actual RustV
    # bodies, excluding the prelude, wrappers, random draws and fixtures.
    body, marker, wrappers = module.read_text(encoding="utf-8").partition("\npub use inner::")
    if not marker:
        raise ValueError("missing slice adapter exports")
    if "// RustV kernel sources verified\n" not in body:
        raise ValueError("No embedded kernel source check. Rebuild the selected compiler.")
    if sites is not None:
        sites.register(body)
        sites.index(root, contract_coverage.declaration_lines, origins(root))
    # The native implementation lives inside the compiler's own prelude.
    # Bound its probes to that module even if another import also compiles
    # several source files into a nested source_0, source_1, ... sequence.
    start = body.index("pub mod native {")
    end = body.index("pub type Allocation = rv_Allocation;", start)
    embedded = {name.removeprefix("native."): "kernel." + name for name in names
                if name.startswith("native.")}
    outer = {name: "kernel." + name for name in names if not name.startswith("native.")}
    marked = body[:start] + contract_coverage.instrument(body[start:end], embedded)
    marked += contract_coverage.instrument(body[end:], outer)
    module.write_text(marked + marker + wrappers, encoding="utf-8")
    table = declarations((name for suite in suites for name in suite["cases"]), root)
    (work / "cases.rs").write_text(table, encoding="utf-8")
    # Lower the frozen host for the build machine. Target flags belong to
    # rustc below. Measured SDKs carry the project importer next to the
    # driver, while a command SDK can use the independent native builder.
    source = root / TESTS / "kernel_host.rv"
    native = sdk / ("rustv-native.exe" if os.name == "nt" else "rustv-native")
    lower = [native, source] if native.is_file() else [driver, "project", "lower", source]
    try:
        host = subprocess.run(lower, cwd=work, env=contract_coverage.worker_environment(env, timed=True),
                              capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return f"Kernel adapter translation timed out after {timeout}s"
    if host.returncode or not host.stdout:
        return host.stderr[-4096:].decode("utf-8", "replace") or f"Kernel adapter translation failed (exit {host.returncode})"
    (work / "kernel_host.rs").write_bytes(host.stdout)
    command = ["rustc", *rustc_flags, "--edition=2021", "-C", "overflow-checks=yes", "-C", "opt-level=1",
               "-C", "debug-assertions=yes", "kernel_host.rs",
               "-o", work / ("checks.exe" if os.name == "nt" else "checks")]
    code, (_, details) = invoke(command, work, env, timeout)
    if code:
        return details or f"Kernel adapter build failed (exit {code})"
    return ""


def run(suites, args, invoke, root, sdk=ROOT / "build", *, rustc_flags=(), runner=()):
    # Only the slice adapter runs on the target. The compiler and the
    # optional record generator both need the host SDK.
    names = functions(root)
    public = {"kernel." + name for name, exported in names.items() if exported}
    helpers = {"kernel." + name for name, exported in names.items() if not exported}
    sites = None
    if getattr(args, "sdk_coverage", False):
        sites = contract_sites.SdkCoverage(p.relative_to(root).as_posix() for p in source_prefixes(root))
    with tempfile.TemporaryDirectory(dir=ROOT / "build/contracts") as tmp:
        work = Path(tmp)
        try:
            problem = build(work, suites, args.stage, invoke, args.timeout, root, names, sdk, sites, rustc_flags)
        except (OSError, ValueError) as error:
            problem = f"Kernel adapter build failed: {error}"
        hits = set()
        env = contract_coverage.trial_environment(args)
        env["TMPDIR"] = tmp
        program = work / ("checks.exe" if os.name == "nt" else "checks")
        for suite in suites:
            suite.update(error=problem, results={}, passed=not problem)
            if problem:
                continue
            for case in suite["cases"]:
                observed = SimpleNamespace(hits=set(), sites=sites)
                status, (rows, details) = invoke([*runner, program, case], work, env, args.timeout, observed)
                hits.update(observed.hits)
                if set(rows) != {case} or (status and rows[case]["passed"]):
                    last = re.search(r"Last input (\d+)", details)
                    result = dict(passed=False, trial=last[1] if last else None,
                                  detail=details or f"Incomplete kernel run (exit {status})")
                else:
                    result = rows[case]
                suite["results"][case] = result
                suite["passed"] &= result["passed"]
    result = dict(public=len(public), executed=len(public & hits), helpers=len(helpers),
                  observed=len(helpers & hits), missing=sorted(public - hits), untouched=sorted(helpers - hits))
    if sites is not None and not problem:
        result["coverage"] = sites.report()
    return result
