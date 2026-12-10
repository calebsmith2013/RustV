"""Inventory direct Cargo requirements in selected Git repository snapshots."""

import argparse
import collections
import json
import os
from pathlib import Path, PurePosixPath
import subprocess
import tomllib


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args])


def survey(repo, ref, exclusions):
    commit = git(repo, "rev-parse", "--verify", f"{ref}^{{commit}}").decode().strip()
    paths = git(repo, "ls-tree", "-rz", "--name-only", commit).split(b"\0")
    manifests = {}
    for name in paths:
        path = PurePosixPath(os.fsdecode(name))
        if path.name != "Cargo.toml":
            continue
        if set(path.parts) & {
            "vendor",
            "vendored",
            "third-party",
            "third_party",
            "node_modules",
            "target",
        }:
            continue
        if any(
            (PurePosixPath(repo.name) / path).is_relative_to(prefix)
            for prefix in exclusions
        ):
            continue
        manifests[path] = tomllib.loads(
            git(repo, "show", f"{commit}:{path}").decode("utf-8-sig")
        )

    crates = collections.defaultdict(set)
    for path, manifest in manifests.items():
        package = manifest.get("package", manifest.get("project"))
        if package is None:
            continue
        tables = [manifest, *manifest.get("target", {}).values()]
        for table in tables:
            for alias, spec in table.get("dependencies", {}).items():
                if isinstance(spec, dict) and spec.get("workspace") is True:
                    if "workspace" in package:
                        root = (
                            PurePosixPath(
                                os.path.normpath(path.parent / package["workspace"])
                            )
                            / "Cargo.toml"
                        )
                    else:
                        root = next(
                            p / "Cargo.toml"
                            for p in path.parents
                            if "workspace" in manifests.get(p / "Cargo.toml", {})
                        )
                    spec = manifests[root]["workspace"]["dependencies"][alias]
                if isinstance(spec, dict) and "path" in spec:
                    continue
                name = spec.get("package", alias) if isinstance(spec, dict) else alias
                crates[name].add(str(path))
    return {
        "commit": commit,
        "manifests": sorted(map(str, manifests)),
        "dependencies": {k: sorted(v) for k, v in sorted(crates.items())},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repositories", nargs="+", metavar="DIRECTORY[@REVISION]")
    parser.add_argument(
        "--exclude", action="append", default=[], metavar="REPO/DIRECTORY"
    )
    args = parser.parse_args()
    repositories = {}
    for value in args.repositories:
        path, separator, ref = value.rpartition("@")
        repo = Path(path if separator else value).resolve()
        if repo.name in repositories:
            parser.error(f"duplicate repository name: {repo.name}")
        repositories[repo.name] = survey(
            repo, ref if separator else "HEAD", args.exclude
        )
    counts = collections.Counter(
        k for repo in repositories.values() for k in repo["dependencies"]
    )
    print(
        json.dumps(
            {
                "repositories": repositories,
                "repository_counts": dict(counts.most_common()),
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
