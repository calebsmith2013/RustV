# SPDX-License-Identifier: GPL-3.0-only
"""Measure RustV function definitions and the remaining standard library dependencies."""
import argparse
import json
import subprocess
import tomllib
from collections import defaultdict
from pathlib import Path

import docs_api

ROOT = Path(__file__).resolve().parents[1]


def inventory(graph):
    members = set(graph["workspace_members"])
    direct = defaultdict(set)
    external = defaultdict(set)
    for package in graph["packages"]:
        if package["source"]:
            external[package["name"]].add(package["version"])
        if package["id"] in members:
            for dep in package["dependencies"]:
                if dep["source"]:
                    direct[dep["name"]].add(package["name"])
    return {
        "direct": {name: sorted(owners) for name, owners in sorted(direct.items())},
        "resolved": {name: sorted(versions) for name, versions in sorted(external.items())},
    }


def service_inventory():
    """Read direct owners and locked versions without fetching the optional crates."""
    workspace = ROOT / "stdlib/service_clients"
    # Cargo expands target tables, renamed dependencies and workspace settings.
    # --no-deps leaves the registry alone, including on a fresh offline checkout.
    graph = json.loads(subprocess.check_output([
        "cargo", "metadata", "--manifest-path", workspace / "Cargo.toml",
        "--no-deps", "--all-features", "--format-version=1", "--locked", "--offline",
    ], cwd=ROOT))
    report = inventory(graph)
    # Pure RustV packages no longer appear in the Cargo member list.
    report["functions"] = {}
    report["native_adapters"] = sorted(
        path.relative_to(workspace).as_posix() for path in workspace.glob("*/*.rv")
        if path.name != "lib.rv" and path.read_text(encoding="utf-8").startswith("use rust native;"))
    for path in sorted(workspace.glob("*/lib.rv")):
        name = path.parent.name
        source, entries = docs_api.service_exports(path)
        group = {"rustv": [], "other": []}
        group[source] = sorted(f"{name}.{fn}" for fn, *_ in entries)
        report["functions"][name] = group
    with (workspace / "Cargo.lock").open("rb") as stream:
        locked = tomllib.load(stream)["package"]
    versions = defaultdict(set)
    for package in locked:
        if package.get("source"):
            versions[package["name"]].add(package["version"])
    report["resolved"] = {name: sorted(values) for name, values in sorted(versions.items())}
    return report


def combined_inventory(first, second):
    """Count a shared owner or an identical name and version only once."""
    def union(a, b):
        return {name: sorted(set(a.get(name, ())).union(b.get(name, ())))
                for name in sorted(a.keys() | b.keys())}

    return {key: union(first[key], second[key]) for key in ("direct", "resolved")}


def functions():
    """Count explicit source bodies. A RustV body can still call a host operation."""
    rustv = set()
    modules = defaultdict(set)
    for entry in docs_api.collect(rustv_functions=rustv):
        if entry["platform"] != "standard":
            continue
        module, name = entry["name"].split(".")
        if name[0].islower():
            modules[module].add(entry["name"])
    if not rustv <= set().union(*modules.values()):
        raise ValueError("RustV export missing from the standard library catalog")
    return {
        module: {"rustv": sorted(names & rustv), "other": sorted(names - rustv)}
        for module, names in sorted(modules.items())
    }


def print_inventory(report):
    for name, owners in report["direct"].items():
        print(f"{name:30}  {', '.join(owners)}")
    print(f'{len(report["direct"])} direct external names, '
          f'{sum(map(len, report["resolved"].values()))} external package versions in the full graph.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--service-clients", action="store_true",
                        help="also report the optional host clients and the union of both workspaces")
    args = parser.parse_args()
    graph = json.loads(subprocess.check_output([
        "cargo", "metadata", "--manifest-path", ROOT / "stdlib/Cargo.toml",
        "--config", ROOT / "build/vendor.toml", "--all-features", "--format-version=1",
        "--locked", "--offline",
    ], cwd=ROOT))
    report = inventory(graph)
    report["functions"] = functions()
    if args.service_clients:
        report["service_clients"] = service_inventory()
        report["combined"] = combined_inventory(report, report["service_clients"])
    if args.json:
        print(json.dumps(report, indent=2))
        return
    groups = report["functions"]
    counts = [(len(info["rustv"]), len(info["other"])) for info in groups.values()]
    authored = sum(n for n, _ in counts)
    total = sum(n + m for n, m in counts)
    complete = sum(1 for _, m in counts if not m)
    partial = sum(1 for n, m in counts if n and m)
    print(f"{authored} of {total} public std functions ({authored / total:.1%}) have RustV source bodies.")
    print(f"Of {len(groups)} std modules, {complete} define all public functions in RustV and {partial} mix sources.")
    print("Excludes constructors, built-ins, engine bindings and SDK packages. Bodies may call host code.\n")
    print_inventory(report)
    if args.service_clients:
        print("\nOptional service clients")
        for package, group in report["service_clients"]["functions"].items():
            count = len(group["rustv"])
            total = count + len(group["other"])
            print(f"{package:30}  {count}/{total} RustV function bodies")
        for path in report["service_clients"]["native_adapters"]:
            print(f"Native service adapter {path}")
        print_inventory(report["service_clients"])
        print("\nBoth workspaces, counting shared dependencies once")
        print_inventory(report["combined"])


if __name__ == "__main__":
    main()
