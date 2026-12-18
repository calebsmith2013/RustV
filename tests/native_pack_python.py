# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the native pack interpreter fallback even on newer Python."""
import hashlib
from pathlib import Path
from types import SimpleNamespace
import sys
import tempfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import native_pack as pack

kit = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "build"
reader = pack.ImporterToml(kit)
sample = r'''
[package]
name = "tool"
version = "1.2.3"
[package.metadata]
z = [{ second = "b", first = "a" }, "after"]
"escaped.\"key" = "tréma\t\\\n\u0001"
limits = [true, false, -1, 0.125, 2.0]
[target.'cfg(unix)'.dependencies]
local = { path = "../local", optional = true }
[[bin]]
name = "cli"
'''
parsed = reader.loads(sample)
assert parsed["target"]["cfg(unix)"]["dependencies"]["local"]["optional"] is True
assert parsed["bin"] == [{"name": "cli"}]
meta = parsed["package"]["metadata"]
assert meta['escaped."key'] == "tréma\t\\\n\x01"
assert list(map(type, meta["limits"])) == [bool, bool, int, float, float]
assert reader.loads("") == {}
if pack.tomllib is not None:
    for doc in (sample, (ROOT / "tools/rust-import/Cargo.lock").read_text(encoding="utf-8")):
        assert reader.loads(doc) == pack.tomllib.loads(doc)

for invalid in ("not a table", "k=1\nk=2", "k=nan", "k=1979-05-27"):
    try:
        reader.loads(invalid)
    except ValueError:
        pass
    else:
        raise AssertionError("invalid TOML was accepted")

with tempfile.TemporaryDirectory() as tmp:
    manifest = Path(tmp) / "Cargo.toml"
    manifest.write_text(sample, encoding="utf-8")
    members = {"local/Cargo.toml": {"name": "local"}}
    with patch.object(pack, "tomllib", reader):
        generated = pack.local_manifest(manifest, members, None)
    assert reader.loads(generated.decode()) == parsed
    if pack.tomllib is not None:
        assert pack.local_manifest(manifest, members, None) == generated

    file = Path(tmp) / "archive"
    with patch.object(pack, "hashlib", SimpleNamespace(sha256=hashlib.sha256)):
        for data in (b"", bytes(range(256)) * 8193):
            file.write_bytes(data)
            assert pack.digest(file) == hashlib.sha256(data).hexdigest()
assert list(pack.pairs([])) == []
assert list(pack.pairs(["a", "1", "b", "2"])) == [("a", "1"), ("b", "2")]
try:
    list(pack.pairs(["a", "1", "b"]))
except ValueError:
    pass
else:
    raise AssertionError("truncated native pack record was accepted")
print("Native pack TOML, SHA-256 and record checks passed")
