"""Exercise the actual LanternEngine backend with a headless SDL video driver."""
import argparse
import array
import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
from lantern_pixels import png_content

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("sdk", type=Path)
sdk = parser.parse_args().sdk.resolve()
compiler = sdk / "rustv1"
version = (sdk / "lantern-engine/REVISION").read_text().strip()
for entry in (sdk / "sdk.version").read_text().splitlines():
    expected, sep, file = entry.partition("  build/")
    if sep:
        assert not (sdk / file).is_symlink(), file
        assert hashlib.sha256((sdk / file).read_bytes()).hexdigest() == expected, file
assert subprocess.check_output([compiler, "--lantern"], text=True).strip() == f"LanternEngine {version}"
pin = tomllib.loads((ROOT / "stdlib/sdl.lock").read_text())
sdl = f"RustV-SDL {pin['sdl']} {pin['revision']}"
assert subprocess.check_output([compiler, "--sdl"], text=True).strip() == sdl
assert sdl in (sdk / "sdk.version").read_text().splitlines()
if (sdk / "backend").is_dir():
    assert (sdk / "sources/rustv-sdl/sdl.lock").read_bytes() == (ROOT / "stdlib/sdl.lock").read_bytes()
    for path in (ROOT / "stdlib/sdl").rglob("*"):
        if path.is_file():
            assert (sdk / "sources/rustv-sdl/port" / path.relative_to(ROOT / "stdlib/sdl")).read_bytes() == path.read_bytes()


def postcard(data):
    _, pixels = png_content(data, 512, 288)
    assert not any(pixels[::2049])
    # Golden pixels, including the engine's gradient and edge coverage.
    assert hashlib.sha256(pixels).hexdigest() == "019ae869559d76a384f408eb5757d7116f7f60818e61f6a61504d8378faeab9e"


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    isolated = {"PATH": "", "HOME": tmp, "CARGO_HOME": tmp, "CARGO_NET_OFFLINE": "true"}
    run_env = {**isolated, "SDL_VIDEO_DRIVER": "dummy", "SDL_AUDIO_DRIVER": "dummy"}

    def run(source, *args):
        executable = work / source.stem
        subprocess.run([compiler, "build", source, "-o", executable], check=True, cwd=work,
                       env=isolated if (sdk / "backend").is_dir() else None, timeout=90)
        return subprocess.check_output([executable, *args], cwd=work, env=run_env, timeout=15)

    assert run(ROOT / "tests/images.rv") == b""
    assert run(ROOT / "tests/lantern.rv") == b""
    assert run(ROOT / "tests/sprites.rv") == b""
    assert run(ROOT / "tests/textured_mesh.rv") == b""
    assert run(ROOT / "tests/tinted.rv") == b""
    assert run(ROOT / "tests/paths.rv") == b""
    assert run(ROOT / "tests/burst.rv") == b""
    subprocess.run([sys.executable, ROOT / "tools/lantern_fonts.py", sdk, "--check"], check=True)
    postcard(run(ROOT / "examples/lantern/postcard.rv"))
    card = run(ROOT / "examples/lantern/source_card.rv")
    expected = png_content((ROOT / "tests/fixtures/source-card.png").read_bytes(), 704, 336)
    assert png_content(card, 704, 336) == expected, "regenerate the source card"
    study = ROOT / "examples/lantern/color_study.rv"
    palette = png_content((ROOT / "docs/assets/color-study.png").read_bytes(), 888, 474)
    assert png_content(run(study), 888, 474) == palette, "regenerate the color study"
    assert png_content(run(study, "teal", "#ff7510"), 888, 474) != palette
    assert run(ROOT / "examples/lantern/window.rv", "--smoke") == b"four frames\n"
    effects = ROOT / "tests/lantern_effects.rv"
    assert run(effects, "silent") == b""
    for mode in ["tone", "noise", "sample", "pcm", "song"]:
        output = work / f"{mode}.pcm"
        disk = {**run_env, "SDL_AUDIO_DRIVER": "disk", "SDL_AUDIO_DISK_OUTPUT_FILE": str(output)}
        result = subprocess.run([work / effects.stem, mode], env=disk, cwd=work,
                                capture_output=True, timeout=10)
        assert result.returncode == 0 and not result.stdout, result
        assert b"format=F32LE channels=2 freq=44100" in result.stderr, result.stderr
        samples = array.array("f", output.read_bytes())
        left, right = samples[::2], samples[1::2]
        assert left and len(left) == len(right)
        if mode in ("sample", "pcm"):
            assert not any(left) and max(right) == 0.5 and min(right) == 0.0
            assert right.count(0.5) >= 64 and not any(right[-64:])
        elif mode == "song":
            assert not any(left) and max(right) > 0.25 and min(right) < -0.25
            assert sum(x != 0 for x in right) > 256 and not any(right[-64:])
        elif mode == "tone":
            assert left == right and 0.48 < max(left) <= 0.5
            assert sum(a <= 0 < b for a, b in zip(left, left[1:])) == 80
        else:
            assert left == right and 0.38 < max(left) <= 0.4 and min(left) < -0.38
            assert sum(x != 0 for x in left) == 4410
    print("Verified stereo samples from Lantern tone, noise, WAV, PCM and music via SDL disk audio")
    # The shared SDK path and engine must agree on Image and Vec2 identities.
    if (sdk / "backend").is_dir():
        shared = work / "shared.rv"
        shared.write_text("use std parquet;\n" + (ROOT / "examples/lantern/postcard.rv").read_text())
        postcard(run(shared))
        shared.write_text("use std parquet;\n" + (ROOT / "examples/lantern/source_card.rv").read_text())
        assert png_content(run(shared), 704, 336) == expected
    print("LanternEngine pixel, texture, input, window and callback checks passed")

subprocess.run([sys.executable, ROOT / "tests/lantern_host.py", sdk], check=True)
