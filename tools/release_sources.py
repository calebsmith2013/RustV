"""Inventory the SDK's upstream sources and produce checksum-verified release assets."""
import argparse
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile
import tempfile
from functools import lru_cache
import time
import tomllib
from urllib.parse import quote, urljoin
from urllib.request import Request, urlopen


def output(*args):
    return subprocess.check_output(args, text=True)


def binary_sources(packages=None, admindir=None):
    command = ["dpkg-query"]
    if admindir is not None:
        command.append("--admindir=" + str(admindir))
    command.extend(["-W", "-f=${db:Status-Status}\t${binary:Package}\t${Version}\t${source:Package}\t${source:Version}\n"])
    command.extend(packages or [])
    records = []
    for line in output(*command).splitlines():
        status, package, version, source, source_version = line.split("\t")
        if status == "installed":
            records.append(dict(binary=package, version=version, source=source, source_version=source_version))
    return sorted(records, key=lambda row: row["binary"])


def backend_inventory(root, sysroot, files, native_packages):
    locks = ["stdlib/Cargo.lock", "tools/rust-import/Cargo.lock", "ports/gitbox/compat/Cargo.lock",
             "playground/Cargo.lock", "tools/portable-driver/Cargo.lock", "stdlib/vendor/graphics.lock"]
    crates = {}
    for lock in locks:
        files["sources/locks/" + lock] = root / lock
        for crate in tomllib.loads((root / lock).read_text())["package"]:
            if "source" not in crate:
                continue
            if crate["source"] != "registry+https://github.com/rust-lang/crates.io-index":
                raise ValueError("source inventory needs a locator for " + crate["source"])
            name, version = crate["name"], crate["version"]
            filename = f"{name}-{version}.crate"
            crates[filename] = dict(path="crates/" + filename, sha256=crate["checksum"],
                                    url=f"https://static.crates.io/crates/{name}/{filename}")
    rustc = dict(line.split(": ", 1) for line in output("rustc", "-vV").splitlines()[1:])
    manifest = sysroot / "lib/rustlib/multirust-channel-manifest.toml"
    if manifest.exists():
        date = tomllib.loads(manifest.read_text())["date"]
        files["sources/rust-toolchain-manifest.toml"] = manifest
    else:
        date = None
    release = rustc["release"]
    channel = "nightly" if "nightly" in release else "beta" if "beta" in release else release
    if channel in ("nightly", "beta") and date is None:
        raise ValueError("packaging a prerelease rustc requires its dated distribution manifest")
    filename = f"rustc-{channel}-src.tar.xz"
    url = "https://static.rust-lang.org/dist/" + ((date + "/") if date else "") + filename
    rustc["source"] = dict(url=url, checksum_url=url + ".sha256", path="rust/" + filename)
    return dict(format=1, rustc=rustc, crates=list(sorted(crates.values(), key=lambda row: row["path"])),
                debian=binary_sources(native_packages))


def paragraphs(lines):
    fields = {}
    key = None
    for line in lines:
        line = line.rstrip("\n")
        if not line:
            if fields:
                yield fields
            fields = {}
        elif line[0].isspace():
            if key in ("Checksums-Sha256", "Checksums-Sha1"):
                fields[key] += "\n" + line.lstrip()
        else:
            key, _, value = line.partition(":")
            fields[key] = value.strip()
    if fields:
        yield fields


def get(url):
    request = Request(url, headers={"User-Agent": "RustV release source inventory/1"})
    return urlopen(request, timeout=45)


def file_record(source, version, filename, size, digest, url):
    if Path(filename).name != filename or not re.fullmatch(r"[a-f0-9]{64}", digest):
        raise ValueError(f"invalid source entry for {source} {version}")
    return dict(path=f"debian/{source}/{version}/{filename}", size=int(size), sha256=digest, url=url)


def source_indexes(wanted):
    found = {}
    targets = output("apt-get", "indextargets", "--format", "$(TRUSTED) $(REPO_URI) $(FILENAME)", "Identifier: Sources")
    for line in targets.splitlines():
        trusted, url, filename = line.split(" ", 2)
        if trusted != "yes" or not Path(filename).exists():
            continue
        url = url.replace("http://", "https://", 1)
        with subprocess.Popen(["/usr/lib/apt/apt-helper", "cat-file", filename], stdout=subprocess.PIPE, text=True) as stream:
            for row in paragraphs(stream.stdout):
                key = row["Package"], row["Version"]
                if key not in wanted or key in found:
                    continue
                prefix = urljoin(url.rstrip("/") + "/", row["Directory"].rstrip("/") + "/")
                entries = []
                for item in row["Checksums-Sha256"].splitlines():
                    if item:
                        digest, size, name = item.split()
                        entries.append(file_record(*key, name, size, digest, urljoin(prefix, quote(name))))
                found[key] = entries
            if stream.wait() != 0:
                raise RuntimeError("could not read APT index " + filename)
    return found


@lru_cache(maxsize=512)
def snapshot_entries(source, version):
    url = f"https://snapshot.debian.org/mr/package/{quote(source, safe='')}/{quote(version, safe='')}/srcfiles?fileinfo=1"
    with get(url) as stream:
        response = json.load(stream)
    return {item[0]["name"]: (digest, item[0]["size"]) for digest, item in response["fileinfo"].items()}


def snapshot(key):
    entries = snapshot_entries(*key)
    dsc, = [name for name in entries if name.endswith(".dsc")]
    dsc_sha1, size = entries[dsc]
    archive = "https://snapshot.debian.org/file/"
    with get(archive + dsc_sha1) as stream:
        data = stream.read()
    if len(data) != size or hashlib.sha1(data).hexdigest() != dsc_sha1:
        raise ValueError("snapshot .dsc checksum mismatch: " + dsc)
    records = [file_record(*key, dsc, size, hashlib.sha256(data).hexdigest(), archive + dsc_sha1)]
    text = data.decode("utf-8", errors="replace")
    checksums = re.search(r"(?m)^Checksums-Sha256:\n((?: [^\n]+\n)+)", text)
    if not checksums:
        raise ValueError("missing signed source checksum list: " + dsc)
    for row in checksums.group(1).splitlines():
        digest, length, name = row.split()
        records.append(file_record(*key, name, length, digest, archive + entries[name][0]))
    return records


def sdk_manifests(sdk):
    if sdk.is_dir():
        read = lambda name: json.loads((sdk / name).read_bytes())
        backend = read("sources/backend-components.json")
        engine = sdk / "engines/var/lib/dpkg"
        binaries = binary_sources(admindir=engine) if engine.exists() else []
        return backend, binaries
    # Read the Debian database without following entries or extracting the rootfs.
    backend = status = None
    with tarfile.open(sdk, "r|*") as archive:
        for item in archive:
            if item.name == "sources/backend-components.json":
                backend = json.load(archive.extractfile(item))
            elif item.name == "engines/var/lib/dpkg/status":
                status = archive.extractfile(item).read()
    if backend is None:
        raise ValueError("archive lacks sources/backend-components.json")
    if status is None:
        return backend, []
    with tempfile.TemporaryDirectory() as temp:
        (Path(temp) / "status").write_bytes(status)
        return backend, binary_sources(admindir=temp)


def inventory(sdk, target):
    backend, binaries = sdk_manifests(sdk)
    packages = [*backend["debian"], *binaries]
    wanted = {(row["source"], row["source_version"]) for row in packages}
    found = source_indexes(wanted)
    missing = sorted(wanted - set(found))
    if missing:
        print(f"Resolving {len(missing)} historical Debian source versions", flush=True)
        with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
            results = pool.map(snapshot, missing)
            found.update(zip(missing, results))
    rust = backend["rustc"]["source"].copy()
    with get(rust.pop("checksum_url")) as stream:
        rust["sha256"], name = stream.read().decode().strip().split()
        if name.lstrip("*") != Path(rust["path"]).name:
            raise ValueError("unexpected Rust source checksum filename")
    files = [rust, *backend["crates"], *(entry for key in sorted(found) for entry in found[key])]
    result = dict(format=1, rustc=backend["rustc"], backend_debian=backend["debian"],
                  engine_debian=binaries, files=sorted(files, key=lambda row: row["path"]))
    target.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")
    print(f"{len(wanted)} Debian sources, {len(backend['crates'])} Cargo archives, one Rust toolchain source tree")


def download(entry, root):
    name = entry["path"]
    if Path(name).is_absolute() or ".." in Path(name).parts:
        raise ValueError("invalid source archive path")
    path = root / name
    expected = entry["sha256"]
    if path.exists():
        with path.open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() == expected:
                return
    path.parent.mkdir(parents=True, exist_ok=True)
    local = []
    if name.startswith("crates/"):
        cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
        local = list((cargo_home / "registry/cache").glob("*/" + path.name))
    url = entry["url"]
    for attempt in range(3):
        try:
            with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
                tmp = Path(out.name)
                try:
                    with (local[0].open("rb") if local else get(url)) as src:
                        digest = hashlib.sha256()
                        while block := src.read(256 * 1024):
                            out.write(block)
                            digest.update(block)
                    if digest.hexdigest() != expected:
                        raise ValueError("mismatched checksum for " + name)
                    out.close()
                    os.replace(tmp, path)
                    return
                finally:
                    tmp.unlink(missing_ok=True)
        except OSError:
            if attempt == 2:
                raise
            parts = Path(name).parts
            if attempt == 0 and len(parts) == 4 and parts[0] == "debian":
                versions = snapshot_entries(parts[1], parts[2])
                url = "https://snapshot.debian.org/file/" + versions[parts[3]][0]
            time.sleep(1 + attempt)


def mirror(manifest, dest, output_dir):
    entries = json.loads(manifest.read_text())["files"]
    with concurrent.futures.ThreadPoolExecutor(max_workers=8) as pool:
        list(pool.map(lambda item: download(item, dest), entries))
    output_dir.mkdir(parents=True, exist_ok=True)
    version = (Path(__file__).resolve().parents[1] / "VERSION").read_text().strip()
    # GitHub release assets must be smaller than 2 GiB. Individual Debian
    # orig archives can exceed this, so split the complete tar byte stream.
    prefix = f"rustv-{version}-third-party-sources.tar.part-"
    with tempfile.TemporaryDirectory(dir=output_dir) as temp:
        staging = Path(temp)
        with subprocess.Popen(["split", "-b", "1800M", "-d", "-a", "3", "-", str(staging / prefix)], stdin=subprocess.PIPE) as split:
            with tarfile.open(fileobj=split.stdin, mode="w|") as archive:
                for path, name in [(manifest, "SOURCE-MANIFEST.json"), *((dest / item["path"], item["path"]) for item in entries)]:
                    info = tarfile.TarInfo(name)
                    info.size = path.stat().st_size
                    info.mode = 0o644
                    with path.open("rb") as data:
                        archive.addfile(info, data)
            split.stdin.close()
            if split.wait() != 0:
                raise RuntimeError("failed to split source assets")
        (staging / "SOURCE-MANIFEST.json").write_bytes(manifest.read_bytes())
        checksums = []
        for file in sorted(staging.iterdir()):
            with file.open("rb") as data:
                checksums.append(f"{hashlib.file_digest(data, 'sha256').hexdigest()}  {file.name}\n")
        (staging / "SHA256SUMS-sources").write_text("".join(checksums))
        fresh = {file.name for file in staging.iterdir()}
        for file in sorted(staging.iterdir()):
            file.replace(output_dir / file.name)
        for prior in output_dir.glob(prefix + "[0-9][0-9][0-9]"):
            if prior.name not in fresh:
                prior.unlink()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    make = commands.add_parser("inventory")
    make.add_argument("sdk", type=Path)
    make.add_argument("manifest", type=Path)
    fetch = commands.add_parser("mirror")
    fetch.add_argument("manifest", type=Path)
    fetch.add_argument("cache", type=Path)
    fetch.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.command == "inventory":
        inventory(args.sdk, args.manifest)
    else:
        mirror(args.manifest, args.cache, args.output)


if __name__ == "__main__":
    main()
