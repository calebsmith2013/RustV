"""Validate archives, cached sources and Cargo resolution with no user cache."""
from contextlib import contextmanager
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import vendor_sdk


class ShortReads(BytesIO):
    def read(self, size):
        return super().read(min(size, 73))


for length in (0, 1, 65535, 65536, 65537, 3 * 65536):
    payload = b"v" * length
    for stream in (BytesIO, ShortReads):
        assert vendor_sdk.stream_hash(stream(payload)) == hashlib.sha256(payload).hexdigest()


@contextmanager
def rejected(message):
    try:
        yield
    except ValueError as error:
        assert message in str(error), error
    else:
        raise AssertionError("accepted invalid source: " + message)


with tempfile.TemporaryDirectory() as td:
    # vendor.toml uses a resolved path. On macOS the temporary directory
    # may be reached through /var while Cargo reports /private/var.
    build = Path(td).resolve()
    listed = list(vendor_sdk.inventory())
    assert vendor_sdk.graphics_pins(vendor_sdk.GRAPHICS) == vendor_sdk.GRAPHICS.read_bytes()
    # Detached checkout builds accept only an immutable commit identity.
    for value in ("HEAD", "0" * 39, "A" * 40, "0" * 40 + ":src", "--all"):
        result = subprocess.run([sys.executable, ROOT / "tools/build_lantern.py", build],
                                env={"LANTERN_ENGINE_REVISION": value},
                                capture_output=True)
        assert result.returncode and b"full lowercase Git commit" in result.stderr, result
    temp_lock = build / "Cargo.lock"
    temp_lock.write_text('[[package]]\nname = "private-application"\nversion = "1.0.0"\n\n' +
                         vendor_sdk.GRAPHICS.read_text())
    assert vendor_sdk.graphics_pins(temp_lock) == vendor_sdk.GRAPHICS.read_bytes()
    temp_lock.write_text(temp_lock.read_text().replace('name = "adler2"', 'name = "../adler2"'))
    with rejected("invalid archive record"):
        vendor_sdk.graphics_pins(temp_lock)
    archives = set(vendor_sdk.registry())
    # A clean core checkout has no staged LanternEngine for Cargo metadata.
    # Its web lock can still be checked against the mirror independently.
    mirrored = vendor_sdk.registry()
    for package in vendor_sdk.packages(ROOT / "web/Cargo.lock"):
        name = f"{package['name']}-{package['version']}.crate"
        assert mirrored[vendor_sdk.VENDOR / name] == package["checksum"], name
    assert archives == set(vendor_sdk.VENDOR.glob("*.crate")), "stale or missing crate archives"
    bindings, files = vendor_sdk.prepare(build)
    assert len(bindings) == len(listed)
    assert len(archives) == len(files) - 1
    for workspace in vendor_sdk.MANIFESTS:
        meta = json.loads(subprocess.check_output([
            "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
            "--config", build / "vendor.toml", "--manifest-path", workspace / "Cargo.toml",
        ], env={**os.environ, "CARGO_HOME": str(build / "empty-home")}))
        for package in meta["packages"]:
            if package["source"]:
                assert Path(package["manifest_path"]).parent == (
                    build / "registry" / f"{package['name']}-{package['version']}")
    checksums = files[-1].read_text().splitlines()
    assert checksums == [f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}" for p in files[:-1]]
    name, archive, digest = listed[0]
    stage = bindings[name]
    target = stage / "Cargo.toml"
    pristine = target.read_bytes()
    mtime = target.stat().st_mtime_ns
    vendor_sdk.unpack_verified(archive, stage, digest)
    assert target.stat().st_mtime_ns == mtime
    receipt = stage / ".cargo-checksum.json"
    original = receipt.read_bytes()
    assert json.loads(original)["package"] == digest
    # The second run checks every digest without decompressing the
    # archives again. A different list of locked crates invalidates the pin.
    root = build / "registry"
    ordered = vendor_sdk.registry()
    receipts = vendor_sdk.cached_receipts(ordered, root)
    assert set(receipts) == archives, "regenerate stdlib/vendor/receipts.sha256 with --receipts"
    with patch.object(vendor_sdk, "RECEIPTS", build / "stale.sha256"):
        assert not vendor_sdk.cached_receipts(ordered, root)
        vendor_sdk.RECEIPTS.write_bytes(b"0" * 64)
        assert not vendor_sdk.cached_receipts(ordered, root)
        vendor_sdk.RECEIPTS.write_bytes(b"0" * 64 + b"\n")
        assert not vendor_sdk.cached_receipts(ordered, root)
    assert not vendor_sdk.cached_receipts(dict(list(ordered.items())[1:]), root)
    changed = dict(ordered)
    changed[archive] = "0" * 64
    assert not vendor_sdk.cached_receipts(changed, root)
    with patch.object(vendor_sdk, "unpack_verified", side_effect=AssertionError("unpacked cached crate")):
        vendor_sdk.prepare(build)
    assert target.stat().st_mtime_ns == mtime

    def check_cached():
        vendor_sdk.verify_files(stage, json.loads(original)["files"], original)

    target.write_bytes(pristine.replace(b"[package]", b"[altered]"))
    os.utime(target, ns=(mtime, mtime))
    with rejected("modified"):
        check_cached()
    # Even a receipt adjusted to match a changed file must be rejected.
    forged = json.loads(original)
    forged["files"]["Cargo.toml"] = vendor_sdk.sha256(target)
    receipt.write_text(json.dumps(forged, sort_keys=True, separators=(",", ":")))
    assert not vendor_sdk.cached_receipts(ordered, root)
    with rejected("modified"):
        vendor_sdk.unpack_verified(archive, stage, digest)
    target.write_bytes(pristine)
    receipt.unlink()
    receipt.symlink_to(archive)
    assert not vendor_sdk.cached_receipts(ordered, root)
    with rejected("source link"):
        check_cached()
    receipt.unlink()
    receipt.write_bytes(original)
    check_cached()
    # A fresh pin must come from the archive, never from a generated file.
    assert vendor_sdk.unpack_verified(archive, stage, digest) == hashlib.sha256(original).hexdigest()
    receipt.write_text("{}")
    with rejected("modified"):
        vendor_sdk.unpack_verified(archive, stage)
    receipt.write_bytes(original)
    target.write_bytes(pristine.replace(b"[package]", b"[altered]"))
    with rejected("modified"):
        vendor_sdk.unpack_verified(archive, stage)
    target.unlink()
    with rejected("missing"):
        vendor_sdk.unpack_verified(archive, stage)
    target.symlink_to(archive)
    with rejected("source link"):
        vendor_sdk.unpack_verified(archive, stage)
    target.unlink()
    target.write_bytes(pristine)
    (stage / "extra.rs").touch()
    with rejected("unexpected"):
        vendor_sdk.unpack_verified(archive, stage)
    damaged = build / "damaged.crate"
    damaged.write_bytes(archive.read_bytes()[:-1])
    with rejected("differs"):
        vendor_sdk.verified(damaged, digest)
    for path, kind in [("damaged/../../outside", tarfile.REGTYPE), ("damaged/file", tarfile.SYMTYPE),
                       ("/damaged/root", tarfile.REGTYPE), ("elsewhere/Cargo.toml", tarfile.REGTYPE),
                       ("damaged/.cargo-checksum.json", tarfile.REGTYPE)]:
        with tarfile.open(damaged, "w:gz") as tar:
            member = tarfile.TarInfo(path)
            member.type = kind
            tar.addfile(member, BytesIO())
        with rejected("invalid archive entry"):
            vendor_sdk.unpack_verified(damaged, build / "invalid")
    assert not (build / "outside").exists()
print(f"Verified {len(archives)} locked crates, offline resolution, cached files and rejected invalid entries")
