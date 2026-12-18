"""Verify the pinned engine export uses the reviewed dependency graph."""
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest import TestCase

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import build_lantern
import vendor_sdk

repo = Path(sys.argv[1]).resolve()
build_lantern.REVISION = build_lantern.DEFAULT_REVISION
original = subprocess.check_output(
    ["git", "-C", repo, "show", f"{build_lantern.DEFAULT_REVISION}:Cargo.lock"]
)
patched = build_lantern.update_pinned_lock(original)
with TestCase().assertRaisesRegex(RuntimeError, "unrecognized pinned"):
    build_lantern.update_pinned_lock(original + original)
with TestCase().assertRaisesRegex(RuntimeError, "unrecognized pinned"):
    build_lantern.update_pinned_lock(b"")

with tempfile.TemporaryDirectory() as temp:
    build_lantern.BUILD = Path(temp)
    build_lantern.SOURCE = Path(temp) / "source"
    build_lantern.export(repo)
    lock = build_lantern.SOURCE / "Cargo.lock"
    assert lock.read_bytes() == patched
    assert vendor_sdk.graphics_pins(lock) == vendor_sdk.GRAPHICS.read_bytes()
print("Verified pinned engine lock override and mirrored graphics pins")
