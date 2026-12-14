# SPDX-License-Identifier: GPL-3.0-only
"""Read the SDK workspace package declarations once for builds and documentation."""

from pathlib import Path
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def declarations(directory):
    for path in sorted(directory.glob("*/Cargo.toml")):
        with path.open("rb") as source:
            manifest = tomllib.load(source)
        package = manifest["package"]
        name = package["name"]
        if (not re.fullmatch("[a-z][a-z0-9_]*", name) or path.parent.name != name
                or manifest.get("lib", {}).get("name", name) != name):
            raise ValueError(f"{path}: expected matching directory, package and library identifiers")
        info = package.get("metadata", {}).get("rustv", {})
        for key in ("portable", "release"):
            if not isinstance(info.get(key, False), bool):
                raise ValueError(f"{path}: {key} must be a boolean")
        if info.get("release") and not info.get("portable"):
            raise ValueError(f"{path}: a portable release package needs portable = true")
        if "guide" in info and (not isinstance(info["guide"], str) or not info["guide"].strip()):
            raise ValueError(f"{path}: expected an API guide category")
        yield name, info


WORKSPACE = dict(declarations(ROOT / "stdlib/packages"))
PORTABLE = {name for name, info in WORKSPACE.items() if info.get("portable")}
RELEASE = {name for name, info in WORKSPACE.items() if info.get("release")}
GUIDES = {name: info["guide"] for name, info in WORKSPACE.items() if "guide" in info}
