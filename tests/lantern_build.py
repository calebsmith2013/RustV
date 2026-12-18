"""Check the SDK's native engine selection and the older input bridge."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest import TestCase

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import build_lantern as sdk

checks = TestCase()
repo = Path(sys.argv[1]).resolve()
revision = (sdk.LOCAL / "lantern-engine/REVISION").read_text().strip()
notice = (sdk.LOCAL / "lantern-engine/NOTICE").read_text()
assert revision == sdk.REVISION and revision in notice
licensed = sdk.lantern_package.verify(sdk.LOCAL / "lantern-engine", sdk.SOURCE)
if revision == sdk.DEFAULT_REVISION:
    assert licensed and (sdk.SOURCE / "LICENSE").read_bytes() == (ROOT / "LICENSE").read_bytes()
    assert (sdk.SOURCE / "LICENSE").read_bytes() == subprocess.check_output(
        ["git", "-C", repo, "show", f"{revision}:LICENSE"])
    lock = subprocess.check_output(["git", "-C", repo, "show", f"{revision}:Cargo.lock"])
    assert (sdk.SOURCE / "Cargo.lock").read_bytes() == sdk.update_pinned_lock(lock)
    with checks.assertRaisesRegex(RuntimeError, "unrecognized pinned"):
        sdk.update_pinned_lock(lock + lock)
assert ("compiled with the rustv feature" in notice) == sdk.rustv_engine()
# A desktop-only build may precede make docs. Once it exists, the same
# manual must be available to the two local compilers without an override.
site = sdk.LOCAL / "site"
assert site.readlink() == Path("../site")
index = sdk.BUILD / "site/index.html"
if index.is_file():
    env = os.environ.copy()
    env.pop("RUSTV_DOCS", None)
    url = subprocess.check_output([sdk.LOCAL / "rustv", "docs", "--gallery", "--print"],
                                  env=env, text=True, timeout=10).strip()
    assert url == index.resolve().as_uri() + "#gallery", url

if (sdk.SOURCE / "src/rustv/pointer.rv").is_file():
    assert not (sdk.SOURCE / "src/rustv_contacts.rs").exists()
    for name in ["src/lib.rs", "src/input.rs", "src/sdl.rs", "src/audio.rs", "build.rs"]:
        original = subprocess.check_output(["git", "-C", repo, "show", f"{revision}:{name}"])
        assert original == (sdk.SOURCE / name).read_bytes(), name
else:
    assert (sdk.SOURCE / "src/rustv_contacts.rs").read_bytes() == (ROOT / "native/contact_stream.rs").read_bytes()
    assert (sdk.SOURCE / "src/sdl.rs").read_bytes().count(b"rustv_contacts::capture(") == 1
assert (sdk.SOURCE / "src/audio.rs").read_bytes().count(b"pub fn stereo_frames(") == 1

# Check that a build script or a cached library with the opposite feature
# selection cannot stand in for a correctly configured engine library.
def artifact(enabled, kind="lib"):
    return json.dumps({
        "reason": "compiler-artifact", "target": {"name": "lantern_engine", "kind": [kind]},
        "features": ["rustv"] if enabled else [], "filenames": [],
    })


with TemporaryDirectory() as temp:
    sdk.SOURCE = Path(temp)
    for enabled in [False, True]:
        (sdk.SOURCE / "Cargo.toml").write_text("[features]\nrustv = []\n" if enabled else "")
        assert len(list(sdk.engine_artifacts(artifact(enabled)))) == 1
        with checks.assertRaisesRegex(RuntimeError, "wrong RustV feature"):
            list(sdk.engine_artifacts(artifact(not enabled)))
        with checks.assertRaisesRegex(RuntimeError, "missing LanternEngine"):
            list(sdk.engine_artifacts(artifact(enabled, "custom-build")))
print("Verified engine source, input bridge and Cargo feature selection")
