"""Mirror and verify Cargo's locked source releases for offline SDK builds."""
import argparse
import hashlib
import json
import os
import re
from contextlib import nullcontext
from pathlib import Path, PurePosixPath
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VENDOR = ROOT / "stdlib/vendor"
MANIFESTS = (ROOT / "stdlib", ROOT / "tools/rust-import", ROOT / "playground",
             ROOT / "ports/gitbox/compat", ROOT / "web/console")
GRAPHICS = VENDOR / "graphics.lock"
RECEIPTS = VENDOR / "receipts.sha256"
RETIRED = VENDOR / "retired.sha256"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
CHECKSUM = PurePosixPath(".cargo-checksum.json")


def packages(workspace):
    lock = workspace / "Cargo.lock" if workspace.is_dir() else workspace
    for package in tomllib.loads(lock.read_text())["package"]:
        if "source" not in package:
            if lock == GRAPHICS:
                raise ValueError("graphics.lock may list only registry sources")
            continue
        if package["source"] != CRATES_IO:
            raise ValueError(f"unmirrored source {package['source']}")
        if not (re.fullmatch(r"[A-Za-z0-9_-]+", package["name"])
                and re.fullmatch(r"\d+\.\d+\.\d+[a-zA-Z0-9.+-]*", package["version"])
                and re.fullmatch("[a-f0-9]{64}", package["checksum"])):
            raise ValueError(f"invalid archive record in {lock}")
        yield package


def graphics_pins(lock):
    """Keep public registry inputs, omitting local package names and paths."""
    rows = ["# Public graphics dependencies. Regenerate with tools/vendor_sdk.py --graphics-lock.\n"]
    for entry in sorted(packages(lock), key=lambda p: (p["name"], p["version"])):
        rows.append("\n[[package]]\n")
        for key in ("name", "version", "source", "checksum"):
            rows.append(f"{key} = {json.dumps(entry[key])}\n")
    return "".join(rows).encode()


def require_graphics_pins(lock):
    """Keep the engine lock and the offline mirror consistent at pin and build time."""
    if graphics_pins(lock) != GRAPHICS.read_bytes():
        raise RuntimeError(
            "LanternEngine Cargo.lock differs from stdlib/vendor/graphics.lock. "
            "Review the registry changes and refresh the graphics mirror before updating the pin."
        )


def registry():
    """Deduplicate only identical releases, preserving parallel versions."""
    archives = {}
    # The compiled web target can be locked independently of the engine.
    # Read its pins even in a checkout without the staged graphics sources.
    for workspace in (*MANIFESTS, GRAPHICS, ROOT / "web/Cargo.lock"):
        for package in packages(workspace):
            archive = VENDOR / f"{package['name']}-{package['version']}.crate"
            digest = package["checksum"]
            if archive.parent != VENDOR or archives.setdefault(archive, digest) != digest:
                raise ValueError(f"inconsistent archive: {archive}")
    return dict(sorted(archives.items()))


def inventory():
    """SDK bindings which must appear in the standard library's build output."""
    names = (VENDOR / "crates.txt").read_text().splitlines()
    if len(names) != len({entry.partition("@")[0] for entry in names}):
        raise ValueError("duplicated SDK crate name in crates.txt")
    lock = list(packages(ROOT / "stdlib"))
    for entry in names:
        name, _, version = entry.partition("@")
        matches = [p for p in lock if p["name"] == name and (not version or p["version"] == version)]
        if len(matches) != 1:
            raise ValueError(f"expected one locked registry version of {name}")
        package, = matches
        yield name, VENDOR / f"{name}-{package['version']}.crate", package["checksum"]


def sha256(path):
    with path.open("rb") as stream:
        return stream_hash(stream)


def stream_hash(stream):
    # Most Rust sources fit in a single read. Keep reading until EOF
    # even for archive streams that can return short chunks.
    h = hashlib.sha256()
    while chunk := stream.read(64 * 1024):
        h.update(chunk)
    return h.hexdigest()


def verified(path, digest):
    if path.is_symlink() or not path.is_file() or sha256(path) != digest:
        raise ValueError(f"source archive missing or differs from Cargo.lock: {path}")


def install(path, data):
    if path.is_symlink():
        raise ValueError(f"unexpected symlink: {path}")
    if path.is_file() and path.read_bytes() == data:
        return
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as output:
        output.write(data)
    os.chmod(output.name, 0o644)
    os.replace(output.name, path)


def refresh():
    """Only this explicit maintainer operation is allowed to query Cargo online."""
    for workspace in MANIFESTS:
        subprocess.run(["cargo", "fetch", "--locked", "--manifest-path", workspace / "Cargo.toml"],
                       check=True)
    cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
    for archive, digest in registry().items():
        source = next((p for p in cache.glob("*/" + archive.name) if sha256(p) == digest), None)
        if source is None:
            raise FileNotFoundError(f"{archive.name} with locked checksum missing from {cache}")
        install(archive, source.read_bytes())


def unpack_verified(archive, stage, digest=None):
    """Create a Cargo directory source and verify its complete file set on reuse."""
    if stage.is_symlink() or (stage.exists() and not stage.is_dir()):
        raise ValueError(f"invalid SDK source directory: {stage}")
    expected = {}
    pending = nullcontext(None) if stage.is_dir() else tempfile.TemporaryDirectory(dir=stage.parent.parent)
    with pending as tmp, tarfile.open(archive) as contents:
        for member in contents:
            path = PurePosixPath(member.name)
            if not member.isfile() or len(path.parts) < 2 or path.parts[0] != archive.stem or ".." in path.parts:
                raise ValueError(f"invalid archive entry {member.name!r}")
            relative = path.relative_to(archive.stem)
            if relative in expected or relative == CHECKSUM:
                raise ValueError(f"invalid archive entry {member.name!r}")
            with contents.extractfile(member) as stream:
                if tmp is None:
                    expected[relative] = stream_hash(stream)
                    continue
                # Only regular files under this directory are allowed. Never
                # apply archive owners, links, timestamps or privileged modes.
                target = Path(tmp) / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                hasher = hashlib.sha256()
                with target.open("xb") as output:
                    while chunk := stream.read(256 * 1024):
                        output.write(chunk)
                        hasher.update(chunk)
                if member.mode & 0o111:
                    target.chmod(0o755)
                expected[relative] = hasher.hexdigest()
        checksums = json.dumps({"package": digest or sha256(archive),
                                "files": {str(p): h for p, h in expected.items()}},
                               sort_keys=True, separators=(",", ":")).encode()
        if tmp is not None:
            # Publish outside Cargo's search path until every file is ready.
            (Path(tmp) / CHECKSUM).write_bytes(checksums)
            try:
                Path(tmp).rename(stage)
            except OSError:
                if not stage.is_dir() or stage.is_symlink():
                    raise
    return verify_files(stage, {str(p): h for p, h in expected.items()}, checksums)


def verify_files(stage, expected, checksums):
    """Check every file on disk, including the receipt itself."""
    if stage.is_symlink() or not stage.is_dir():
        raise ValueError(f"invalid SDK source directory: {stage}")
    digest = hashlib.sha256(checksums).hexdigest()
    expected[str(CHECKSUM)] = digest
    pending = [(stage, "")]
    while pending:
        directory, prefix = pending.pop()
        with os.scandir(directory) as entries:
            for entry in entries:
                if entry.is_symlink():
                    raise ValueError(f"unexpected source link: {entry.path}")
                relative = prefix + entry.name
                if entry.is_dir(follow_symlinks=False):
                    pending.append((entry.path, relative + "/"))
                    continue
                required = expected.pop(relative, None)
                if not required or not entry.is_file(follow_symlinks=False):
                    raise ValueError(f"unexpected SDK source file: {entry.path}")
                with open(entry.path, "rb") as stream:
                    if stream_hash(stream) != required:
                        raise ValueError(f"modified SDK source file: {entry.path}")
    if expected:
        raise ValueError(f"missing SDK source file: {stage / next(iter(expected))}")
    return digest


def receipt_pin(archives, hashes):
    """Bind the complete sorted archive inventory to canonical file lists."""
    proof = hashlib.sha256(b"RustV verified receipts v1\n")
    for archive, digest in archives.items():
        proof.update(f"{digest} {hashes[archive]} {archive.name}\n".encode())
    return (proof.hexdigest() + "\n").encode()


def cached_receipts(archives, unpacked):
    # Never trust a checksum supplied by the directory it describes.
    # The tracked aggregate is derived from the locked archives. Any
    # change falls back to reconstructing file lists from those archives.
    if RECEIPTS.is_symlink() or not RECEIPTS.is_file() or RECEIPTS.stat().st_size != 65:
        return {}
    remaining = 64 * 1024 * 1024
    receipts = {}
    hashes = {}
    for archive in archives:
        stage = unpacked / archive.stem
        path = stage / CHECKSUM
        if stage.is_symlink() or path.is_symlink() or not path.is_file():
            return {}
        limit = min(remaining, 8 * 1024 * 1024)
        with path.open("rb") as stream:
            data = stream.read(limit + 1)
        if not data or len(data) > limit:
            return {}
        remaining -= len(data)
        receipts[archive] = data
        hashes[archive] = hashlib.sha256(data).hexdigest()
    if receipt_pin(archives, hashes) != RECEIPTS.read_bytes():
        return {}
    return receipts


def bindings(build):
    return {name: build / "registry" / archive.stem for name, archive, _ in inventory()}


def bundled(build):
    destination = build / "sources/crates"
    return [*(destination / path.name for path in registry()), destination / "SHA256SUMS"]


def retire_sources(build, archives):
    """Move verified, retired build outputs aside when upgrading a checkout."""
    for line in RETIRED.read_text().splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  ([0-9a-f]{64})  "
                             r"([A-Za-z0-9_-]+-\d+\.\d+\.\d+[a-zA-Z0-9.+-]*)", line)
        if not match:
            raise ValueError(f"invalid retirement record in {RETIRED}")
        digest, pin, stem = match.groups()
        if VENDOR / (stem + ".crate") in archives:
            continue
        stage = build / "registry" / stem
        archive = build / "sources/crates" / (stem + ".crate")
        obsolete = []
        if stage.is_symlink():
            raise ValueError(f"unexpected source link: {stage}")
        if stage.exists():
            receipt = stage / CHECKSUM
            if receipt.is_symlink() or not receipt.is_file() or receipt.stat().st_size > 8 * 1024 * 1024:
                raise ValueError(f"invalid retired receipt: {receipt}")
            data = receipt.read_bytes()
            if hashlib.sha256(data).hexdigest() != pin or json.loads(data)["package"] != digest:
                raise ValueError(f"modified retired receipt: {receipt}")
            verify_files(stage, json.loads(data)["files"], data)
            obsolete.append(stage)
        if archive.is_symlink() or archive.exists():
            if archive.is_symlink() or archive.parent.is_symlink() or archive.parent.parent.is_symlink():
                raise ValueError(f"unexpected source link: {archive}")
            verified(archive, digest)
            obsolete.append(archive)
        if obsolete:
            saved = Path(tempfile.mkdtemp(prefix="retired-", dir=build))
            for path in obsolete:
                path.rename(saved / path.name)


def prepare(build, *, record=False):
    """Prepare Cargo source replacement and original archives for all SDKs."""
    destination = build / "sources/crates"
    destination.mkdir(parents=True, exist_ok=True)
    unpacked = build / "registry"
    if unpacked.is_symlink():
        raise ValueError("build/registry must be a real directory")
    unpacked.mkdir(parents=True, exist_ok=True)
    archives = registry()
    retire_sources(build, archives)
    stale = set(VENDOR.glob("*.crate")) - archives.keys()
    stale.update(set(unpacked.iterdir()) - {unpacked / path.stem for path in archives})
    if stale:
        raise ValueError("unexpected archives or unpacked directories, move aside: " +
                         ", ".join(map(str, sorted(stale))))
    checksums = []
    receipts = {} if record else cached_receipts(archives, unpacked)
    hashes = {}
    for archive, digest in archives.items():
        verified(archive, digest)
        stage = unpacked / archive.stem
        if receipts:
            data = receipts[archive]
            verify_files(stage, json.loads(data)["files"], data)
        else:
            hashes[archive] = unpack_verified(archive, stage, digest)
        install(destination / archive.name, archive.read_bytes())
        checksums.append(f"{digest}  {archive.name}\n")
    install(destination / "SHA256SUMS", "".join(checksums).encode())
    selected = bindings(build)
    config = ('[source.crates-io]\nreplace-with = "rustv"\n'
              '[source.rustv]\ndirectory = ' + json.dumps(str(unpacked.resolve())) + '\n')
    install(build / "vendor.toml", config.encode())
    if record:
        install(RECEIPTS, receipt_pin(archives, hashes))
    return selected, bundled(build)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--refresh", action="store_true", help="copy locked sources from Cargo")
    parser.add_argument("--prepare", action="store_true", help="prepare the build directory for Cargo")
    parser.add_argument("--receipts", action="store_true", help="recompute the receipt pin from every archive")
    parser.add_argument("--graphics-lock", type=Path,
                        help="update only public pins from an authorized engine Cargo.lock")
    args = parser.parse_args()
    if args.graphics_lock:
        if not args.refresh or args.graphics_lock.name != "Cargo.lock":
            parser.error("--graphics-lock requires a Cargo.lock and --refresh")
        pins = graphics_pins(args.graphics_lock)
        subprocess.run(["cargo", "fetch", "--locked", "--manifest-path",
                        args.graphics_lock.with_name("Cargo.toml")], check=True)
        install(GRAPHICS, pins)
    if args.refresh:
        refresh()
    if args.prepare:
        selected, files = prepare(ROOT / "build", record=args.refresh or args.receipts)
    else:
        with tempfile.TemporaryDirectory() as work:
            selected, files = prepare(Path(work), record=args.refresh or args.receipts)
    print(f"Verified {len(files)-1} locked sources, including {len(selected)} SDK bindings.")
