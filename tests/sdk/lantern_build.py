"""Check the SDK's native engine selection and the older input bridge."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest import TestCase

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import build_lantern as sdk

checks = TestCase()
repo = Path(sys.argv[1]).resolve()
local = Path(sys.argv[2]).resolve() if len(sys.argv) == 3 else sdk.LOCAL
revision = (local / "lantern-engine/REVISION").read_text().strip()
notice = (local / "lantern-engine/NOTICE").read_text()
assert revision == sdk.REVISION and revision in notice
sdk.lantern_package.platform_http_sources(local / "sources/winhttp")
sdk.lantern_package.android_app_sources(local / "sources/android-app")
for helper in ("cargo_build.py", "native_pack.py", "native_pack.rv", "native_libraries.py", "native_test.rv"):
    assert (local / helper).read_bytes() == (ROOT / "tools" / helper).read_bytes(), helper
licensed = sdk.lantern_package.verify(local / "lantern-engine", sdk.SOURCE)
if revision == sdk.DEFAULT_REVISION:
    assert licensed and (sdk.SOURCE / "LICENSE").read_bytes() == (ROOT / "LICENSE").read_bytes()
    for name in ("NotoSansMono-LICENSE.txt", "LICENSE-fontdue"):
        source = sdk.SOURCE / "assets/fonts" / name
        manual = ROOT / "docs/assets/fonts" / (name if name.endswith(".txt") else name + ".txt")
        assert source.read_bytes() == manual.read_bytes()
    assert (sdk.SOURCE / "LICENSE").read_bytes() == subprocess.check_output(
        ["git", "-C", repo, "show", f"{revision}:LICENSE"])
    lock = subprocess.check_output(["git", "-C", repo, "show", f"{revision}:Cargo.lock"])
    assert (sdk.SOURCE / "Cargo.lock").read_bytes() == lock
    assert (sdk.SOURCE / "src/sdk_build.rv").is_file()
    native_folder = local / "lantern-engine"
    binding, = native_folder.glob("libsdl3_sys-*.rlib")
    assert set(native_folder.glob("*.rlib")) == {
        native_folder / "liblantern_engine.rlib", native_folder / "librustv_visual.rlib", binding,
    }
    assert not list(native_folder.glob("*.so"))
    assert (native_folder / "SDL").read_text().startswith("RustV-SDL ")
    # Exercise a complete native RustV game through the SDK. Use the exported
    # tree so an uncommitted change in an engine checkout cannot affect it.
    with TemporaryDirectory(prefix="Lantern Ink ", dir=sdk.BUILD) as name:
        work = Path(name).resolve()
        driver = local / "rustv1"
        ink = sdk.SOURCE / "src/native/examples/rustv_ink.rv"
        check = ROOT / "tests/programs/lantern/ink_capture.rv"
        env = dict(os.environ, SDL_VIDEO_DRIVER="dummy", SDL_AUDIO_DRIVER="dummy",
                   SDL_RENDER_DRIVER="software", LANTERN_CAPTURE_FRAME=str(work / "ink.ppm"),
                   XDG_CONFIG_HOME=str(work / "config"), XDG_DATA_HOME=str(work / "data"),
                   XDG_CACHE_HOME=str(work / "cache"))
        for flags, output in ((["--test"], "tests"), ([], "ink")):
            subprocess.run([driver, "build", "--lantern-host", ink, *flags, "-o", work / output],
                           check=True, timeout=180)
            subprocess.run([work / output], env=env, cwd=work, check=True, timeout=45)
        with (work / "ink.ppm").open("rb") as data:
            subprocess.run([driver, "run", check], check=True, stdin=data, timeout=120)
assert ("compiled with the rustv feature" in notice) == sdk.rustv_engine()
# A desktop-only build may precede make docs. Once it exists, the same
# manual must be available to the two local compilers without an override.
site = local / "site"
assert site.readlink() == Path("../site")
index = sdk.BUILD / "site/index.html"
if index.is_file():
    env = os.environ.copy()
    env.pop("RUSTV_DOCS", None)
    url = subprocess.check_output([local / "rustv", "docs", "--gallery", "--print"],
                                  env=env, text=True, timeout=10).strip()
    assert url == index.resolve().as_uri() + "#gallery", url

if (sdk.SOURCE / "src/rustv/pointer.rv").is_file():
    assert not (sdk.SOURCE / "src/rustv_contacts.rs").exists()
    native = (sdk.SOURCE / "src/native/lib.rv").exists()
    files = ["src/native/lib.rv", "src/native/input.rv", "src/native/sdl.rv", "src/native/audio.rv",
             "src/native/storage.rv", "src/native/sdk/audio.rv"] if native else [
             "src/lib.rs", "src/input.rs", "src/sdl.rs", "src/audio.rs"]
    for name in [*files, "build.rs"]:
        original = subprocess.check_output(["git", "-C", repo, "show", f"{revision}:{name}"])
        assert original == (sdk.SOURCE / name).read_bytes(), name
else:
    assert (sdk.SOURCE / "src/rustv_contacts.rs").read_bytes() == (sdk.BUILD / "visual/contact_stream.rs").read_bytes()
    assert (sdk.SOURCE / "src/sdl.rs").read_bytes().count(b"rustv_contacts::capture(") == 1
assert sdk.engine_api("audio").count("pub fn stereo_frames(") == 1

# Run the example and its save-race tests with a fresh desktop namespace.
# A replay or preview would divert those writes to temporary memory.
with TemporaryDirectory(prefix="signal-desk-") as work:
    environment = dict(os.environ, RUSTV_STORAGE_DIR=work, RUSTV_DESK_TEST=work)
    for name in ("RUSTV_LANTERN_REPLAY", "RUSTV_LANTERN_PREVIEW_FILE", "RUSTV_LANTERN_RECORD"):
        environment.pop(name, None)
    desk = ROOT / "examples/lantern/signal_desk.rv"
    assert desk.stat().st_size <= 32768, "keep the app within the Playground file limit"
    subprocess.run([local / "rustv1", "test", desk,
                    ROOT / "tests/programs/lantern/signal_desk_save.rv"],
                   env=environment, check=True, timeout=180)

    studio = ROOT / "examples/lantern/print_studio.rv"
    assert studio.stat().st_size <= 32768, "keep the form within the Playground file limit"
    subprocess.run([local / "rustv1", "test", studio,
                    ROOT / "tests/programs/lantern/print_studio_save.rv"],
                   env=environment, check=True, timeout=180)

# Check that a build script or a cached library with the opposite feature
# selection cannot stand in for a correctly configured engine library.
def artifact(enabled, kind="lib", extra=()):
    return json.dumps({
        "reason": "compiler-artifact", "target": {"name": "lantern_engine", "kind": [kind]},
        "features": (["rustv"] if enabled else []) + list(extra), "filenames": [],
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
    (sdk.SOURCE / "Cargo.toml").write_text(
        "[features]\nrustv = []\nrustv-worker = ['rustv']\ngltf-import = []\n")
    assert sdk.native_features() == ["rustv", "gltf-import"]
    assert len(list(sdk.engine_artifacts(artifact(True, extra=["gltf-import"])))) == 1
    with checks.assertRaisesRegex(RuntimeError, "wrong glTF feature"):
        list(sdk.engine_artifacts(artifact(True)))
    worker = artifact(True, extra=["rustv-worker"])
    assert len(list(sdk.engine_artifacts(worker, worker=True))) == 1
    with checks.assertRaisesRegex(RuntimeError, "wrong glTF feature"):
        list(sdk.engine_artifacts(artifact(True, extra=["rustv-worker", "gltf-import"]), worker=True))
print("Verified engine source, input bridge and Cargo feature selection")
