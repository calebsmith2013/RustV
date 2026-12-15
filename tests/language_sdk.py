# SPDX-License-Identifier: GPL-3.0-only
"""Exercise a native development kit and a real offline upgrade in disposable directories."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from installers import exercise

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
from package_portable_release import HOSTS, add_notices, archive_kit, inspect_kit, sha256

STABLE = "0.0.4"


def previous(target, dest, source):
    """Use the published SDK only after matching the digest pinned in this checkout."""
    platform = HOSTS[target]
    name = f"rustv-{platform}-portable-sdk" + (".zip" if "-windows-" in target else ".tar.gz")
    pins = Path(__file__).with_name(f"portable-{STABLE}.sha256").read_text().splitlines()
    digest, = [line.split()[0] for line in pins if line.split()[1] == name]
    dest.mkdir()
    archive = dest / name
    if source:
        shutil.copyfile(source / name, archive)
    else:
        url = f"https://github.com/ktheindifferent/RustV/releases/download/v{STABLE}/{name}"
        curl = "curl.exe" if os.name == "nt" else "curl"
        subprocess.run([curl, "-q", "--fail", "--silent", "--show-error", "--location",
                        "--proto", "=https", "--proto-redir", "=https", "--retry", "3",
                        "--output", archive, url], check=True, timeout=900)
    if sha256(archive) != digest:
        raise ValueError(f"unexpected digest for RustV {STABLE} {name}")
    (dest / "SHA256SUMS").write_text(f"{digest}  {name}\n", encoding="ascii")
    return STABLE, dest


def verify(kit, target, components, source):
    version = inspect_kit(kit, target)
    # This fixture uses a real, standalone API reference in place of the full
    # site. Keep it out of build/dist and never upload it as a release kit.
    with tempfile.TemporaryDirectory(prefix="rustv-language-") as tmp:
        work = Path(tmp)
        baseline = previous(target, work / "previous", source)
        extra, dist = work / "reference", work / "candidate"
        index = extra / "site/index.html"
        index.parent.mkdir(parents=True)
        compiler = kit / ("rustv.exe" if os.name == "nt" else "rustv")
        subprocess.run([compiler, "doc", "--private", ROOT / "core/graph.rv", "-o", index],
                       cwd=work, check=True, timeout=180)
        assert "directed" in index.read_text(encoding="utf-8")
        (extra / "hello.rv").write_text('fn main() { print("Hello, RustV!"); }\n', encoding="utf-8")
        add_notices(extra)
        if components:
            if not (kit / "components/lantern.sha256").is_file():
                raise ValueError("expected a matching Lantern component pin")
            dist.mkdir()
            name = f"rustv-{HOSTS[target]}-lantern.tar.gz"
            shutil.copyfile(components / name, dist / name)
        print(f"Checking RustV {version} on {target} with a temporary API reference", flush=True)
        archive_kit(kit, extra, target, dist)
        exercise(dist, target, language_only=True, previous=baseline)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=Path)
    parser.add_argument("target", choices=HOSTS)
    parser.add_argument("--components", type=Path, help="directory with the matching Lantern archive")
    sources = parser.add_mutually_exclusive_group(required=True)
    sources.add_argument("--from-stable", type=Path, help="directory with the published 0.0.4 host SDK")
    sources.add_argument("--fetch-stable", action="store_true", help="download the pinned 0.0.4 host SDK")
    args = parser.parse_args()
    verify(args.kit.resolve(), args.target, args.components, args.from_stable)
