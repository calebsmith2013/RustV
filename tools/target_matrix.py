# SPDX-License-Identifier: GPL-3.0-only
"""Build the target inventory shared by the frontend, editor and manual."""
import argparse
import json
import re
import subprocess
from pathlib import Path

from docs_api import MEDIA_SOURCES, ROOT, TEXTURE_SOURCE, collect, modules, rustv_exports
from sdk_packages import core_source

FILE = ROOT / "bootstrap/capabilities.api"
TARGETS = ("full", "portable", "sync", "web", "playground")
# Imported features whose support is independent of an API call.
FEATURES = {
    "fixed-arrays": "FPSWB", "const-lengths": "FPSWB", "generic-methods": "FPSWB",
    "stored-functions": "FPSWB", "fixed-integers": "FPSWB", "named-arguments": "FPSWB",
    "spawn": "FP---", "host-functions": "--S--", "cargo": "F----",
    "csv-records": "FP-W-", "json-records": "FP-WB", "embedded-assets": "FPSWB",
}


def read():
    for line in FILE.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            kind, name, targets, requirement = line.split("\t")
            yield kind, name, targets, requirement


def exports(path):
    return set(re.findall(r"^pub (?:async )?fn rv_(\w+)", (ROOT / path).read_text(), re.M))


def worker_inventory(api):
    # Allow new API entries to be registered before a manual build. Use
    # the real interpreter assembled by the same code as the offline site.
    from build_docs import worker_source
    worker = worker_source(entries=api)
    script = worker + "\nconsole.log(JSON.stringify(module.exports.operations()));"
    calls = set(json.loads(subprocess.check_output(["node"], input=script.encode(), cwd=ROOT)))
    return {"calls": sorted(calls),
            "nativeCore": [i["name"] for i in api if "." not in i["name"] and i["name"] not in calls]}


def generate(api, worker):
    portable = (ROOT / "bootstrap/targets.rs").read_text()
    web = (ROOT / "bootstrap/web.rs").read_text()
    sync = (ROOT / "bootstrap/synchronous.rs").read_text()
    known = set(modules())

    def standard(source, start, end, pattern=r'"([a-z_][a-z0-9_]*)"'):
        names = set(re.findall(pattern, source.split(start, 1)[1].split(end, 1)[0]))
        if not names or not names <= known:
            raise ValueError(f"check the SDK module list at {start}")
        return names

    full = standard(portable, "fn supports(module:", "\n}")
    graphics = standard(portable, "const GRAPHICS:", "];")
    compiled = standard(web, "const MODULES:", "];")
    embedded = standard(sync, "fn supports(name:", "\n        }")
    # Bare entries request generated type aliases. Entries with an
    # explicit adapter use the same synchronous import route.
    embedded |= standard(sync, "embedded_modules! {", "\n}", r'(?m)^[ \t]*"([a-z_][a-z0-9_]*)"(?=[ \t]*(?:,|=>|$))')
    available = set(worker["calls"])
    available.update(i["name"] for i in api if i["module"] == "core" and i["name"] not in worker["nativeCore"])
    browser = {call.split(".")[0] for call in available if "." in call}
    if not available <= {item["name"] for item in api}:
        raise ValueError("rebuild the manual to refresh the playground inventory")

    rows = []

    def add(kind, name, targets, needs="-"):
        rows.append("\t".join((kind, name, targets, needs)))

    for feature, status in FEATURES.items():
        add("feature", feature, status)

    add("feature", "sdk-packages", "FP---")
    imports = {}
    for name in known:
        status = ("F" + ("-" if name in full else "P") + ("S" if name in embedded else "-")
                  + ("W" if name in compiled else "-") + ("B" if name in browser else "-"))
        imports[name] = status
        add("std", name, status, "http" if name == "http" else "graphics" if name in graphics else "-")
    add("module", "lantern", "FPSWB", "graphics")
    add("module", "engine", "--S--", "host")
    add("module", "native", "--S--", "host")
    add("module", "host", "--S--", "host")

    # These modules expose a strict subset of their native exports.
    client = exports("stdlib/modules/http/http.rv") | exports("stdlib/modules/http/http_client.rv")
    client.update(name for name, *_ in rustv_exports(ROOT / "core/http/http_client.rv"))
    seeded = {name for source in ("random", "seeded")
              for name, *_ in rustv_exports(core_source(source))}
    auth = exports("stdlib/modules/hash/auth.rv")
    encodings = {name for source in ("encoding", "encoding_sync")
                 for name, *_ in rustv_exports(core_source(source))}
    csv = exports("stdlib/modules/csv/format.rv") | exports("stdlib/modules/csv/csv_typed.rv")
    csv.update(name for name, *_ in rustv_exports(ROOT / "core/csv/csv.rv"))
    console = {"read_line", "read_stdin", "write_text", "write_line", "save_file", "stdin_terminal", "stdout_terminal", "stderr_terminal"}
    table = {"table", "accumulate", "merge", "describe", "histograms", "ranked"}
    snapshots = {"json.read_zstd", "json.store_zstd"}
    native_only = {"encoding.open_aes256_gcm", "color.random", "color.distinct",
                   "hash.mapped", "hash.pool", "hash.read"}
    core = exports("bootstrap/system.rs") | exports("bootstrap/runtime.rs")
    for source in MEDIA_SOURCES:
        core.update(exports(source))
    native = {"sleep", "sdk_path", "await_rust", "rust_result", "borrow", "owned"}
    web_core = exports("web/runtime/lib.rv") | exports(TEXTURE_SOURCE)
    # Optional clients build against the full host SDK. Distribution
    # packages are listed separately and can also run on portable kits.
    clients = {file.parent.name for file in (ROOT / "stdlib/service_clients").glob("*/lib.rv")}

    def sdk_modes(module):
        return "F----" if module in clients or module == "compute" else "FP---"

    for module in sorted({i["module"] for i in api if i["platform"] == "sdk"}):
        add("sdk", module, sdk_modes(module), "package")
    for item in api:
        name, group = item["name"], item["module"]
        member = name.rsplit(".", 1)[-1]
        needs = "-"
        if group in known:
            status = imports[group]
            if group == "http":
                if member in client:
                    needs = "http"
                else:
                    status = "F----"
            if group in graphics:
                needs = "graphics"
            if name in native_only:
                status = status.replace("W", "-")
            if name in snapshots:
                status = "F----"
            if (group == "stats" and member in table or group == "random" and member not in seeded
                    or group == "csv" and member not in csv
                    or group == "io" and member not in console):
                status = status.replace("S", "-").replace("W", "-")
            if group == "url" and member not in {"ip", "network", "contains_ip", "contains_network", "segment", "decode_segment"}:
                status = status.replace("S", "-")
            if group == "crypto" and member not in auth:
                status = status.replace("W", "-")
            if group == "encoding" and member not in encodings:
                status = status.replace("S", "-")
            if group == "unicode" and member != "from_utf16" and not member.startswith("utf16"):
                status = status.replace("S", "-")
        elif group == "core":
            status = "FPSW-"
            if name in native:
                status = "F----" if name in {"await_rust", "rust_result", "borrow", "owned"} else "FP---"
            elif name in core:
                if name != "stderr":
                    status = status.replace("S", "-")
                if name not in web_core:
                    status = status.replace("W", "-")
        elif group == "lantern":
            engine = item["platform"] == "engine"
            status = "FP-W-" if engine else "FPSW-"
            if member in {"pattern", "shade"}:
                status = status.replace("S", "-")
            needs = "lantern" if engine else "graphics"
        elif item["platform"] == "sdk":
            status, needs = sdk_modes(group), "package"
        else:
            status, needs = "--S--", "host"
        add("call", name, status[:4] + ("B" if name in available else "-"), needs)
    return ("# SPDX-License-Identifier: GPL-3.0-only\n"
            "# Generated with python3 tools/target_matrix.py --write after building the frontend.\n"
            "# Kind, name, full / portable / sync / web / browser, required component.\n"
            + "\n".join(sorted(rows)) + "\n")


def profiles():
    rows = list(read())
    portable = {n for k, n, s, _ in rows if k == "std" and "P" in s}
    return {
        "full": [n for k, n, s, _ in rows if k == "std" and "P" not in s],
        "graphics": [n for k, n, _, r in rows if k == "std" and r == "graphics"],
        "compiledWeb": [n for k, n, s, _ in rows if k == "std" and "W" in s],
        "synchronous": [n for k, n, s, _ in rows if k == "std" and "S" in s],
        "fullCalls": [n for k, n, s, _ in rows if k == "call" and "F" in s and "P" not in s
                      and n.partition(".")[0] in portable],
        "features": {n: [t for t, c in zip(TARGETS, s) if c != "-"]
                     for k, n, s, _ in rows if k == "feature"},
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--playground", type=Path, help="use a built manual’s compiled/playground.json")
    args = parser.parse_args()
    api = collect(service_clients=True)
    worker = json.loads(args.playground.read_text(encoding="utf-8")) if args.playground else worker_inventory(api)
    expected = generate(api, worker)
    if args.write:
        FILE.write_text(expected, encoding="utf-8")
    elif not FILE.is_file() or FILE.read_text(encoding="utf-8") != expected:
        parser.error("target inventory changed. Run tools/target_matrix.py --write and review the diff")
    print(f"Checked {sum(1 for _ in read())} capabilities across {len(TARGETS)} targets")
