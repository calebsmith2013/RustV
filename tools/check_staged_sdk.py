"""Compile and run consumers against the exact staged Linux SDK."""
import argparse
import base64
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

import lantern_package


def check_sdk(sdk, work):
    env = {"HOME": str(work), "PATH": ""}
    for notice in ("LICENSE.color.txt", "LICENSE.math.txt", "LICENSE.syntax.txt", "LICENSE.unicode.txt", "LICENSE.roots.txt", "LICENSE.zones.txt", "stdlib/sdl/LICENSE.txt", "stdlib/sdl/LICENSE.rotate.txt",
                   "stdlib/sdl/LICENSE.yuv2rgb.txt", "stdlib/sdl.lock"):
        if not (sdk / notice).is_file():
            raise RuntimeError(f"missing attribution file {notice}")
    for module in ("pressure_metrics/scope", "windows_metrics/sample"):
        path = sdk / "stdlib/packages" / module
        if path.with_suffix(".rs").is_file() and not (path / "tests.rs").is_file():
            raise RuntimeError(f"missing unit tests for {module}")
    for name, source in {
        "static": 'use std text; fn main() { print(text.trim(" ready ")); }',
        "command": '''
use std cli;
use std encoding;
use std hash;
fn main() -> result<unit> {
    let spec = cli.command("probe", "", "", [cli.number("size", "s", "N", "Length")]);
    let ok(values) = cli.parse(spec, [path("-s4")]) else { return err("parse"); };
    let some(size) = cli.get_int(values, "size") else { return err("size"); };
    let bytes = hash.output(hash.blake3(), 0, size)?;
    if encoding.hex(bytes) != "af1349b9" { return err("digest"); }
    print("ready");
    return ok(());
}
''',
        "sdl": '''
use std sdl;
fn main() -> result<unit> {
    let art = image_from_pixels(2, 1, [0xff0000ff, 0x0000ffff])?;
    let mask = sdl.index_spec(1, "msb")?;
    let pair = [0xff0000ff, 0x0000ffff];
    let chip = sdl.encode_indexed(art, mask, pair)?;
    if chip != hex"40" || sdl.index_bytes(2, 1, mask)? != 1 ||
       sdl.pack_indices(hex"0001", 2, 1, mask)? != chip ||
       sdl.unpack_indices(chip, 2, 1, mask)? != hex"0001" ||
       image_bytes(sdl.indexed_image(chip, 2, 1, mask, pair)?) != image_bytes(art) {
        return err("indexed sprite storage");
    }
    let receiver = sdl.pixel_spec("nv12", "bt709")?;
    let joined = sdl.pack_rows(hex"1011ffff1213ffff8081", 2, 2, 4, receiver)?;
    let patch = sdl.rect(1.0, 0.0, 1, 1);
    if sdl.pixel_pitch(2, receiver)? != 2 || joined != hex"101112138081" ||
       sdl.update_pixels(joined, 2, 2, receiver, patch, hex"20abcd", 0)? != hex"10201213abcd" {
        return err("SDL padded video update");
    }
    let linear = sdl.pixel_spec("rgba64_float", "linear")?;
    let rgba = sdl.pixel_spec("rgba32", "srgb")?;
    let data = sdl.encode_pixels(art, linear)?;
    if sdl.pixel_bytes(2, 1, linear)? != 16 ||
       sdl.convert_pixels(data, 2, 1, linear, rgba)? != hex"ff0000ff0000ffff" ||
       image_bytes(sdl.decode_pixels(data, 2, 1, linear)?) != image_bytes(art) {
        return err("linear pixel storage");
    }
    let icon = sdl.resize(art, 4, 2, "nearest")?;
    let left = sdl.rect(-1.0, 1.0, 3, 1);
    let blue = sdl.blit_region(icon, art, sdl.rect(1.0, 0.0, 1, 1), left, 0x80ff40ff, "none")?;
    let both = sdl.blit(blue, art, sdl.rect(2.0, 1.0, 2, 1), 0xffffffff, "blend")?;
    if image_pixel(both, 0, 1) != 0x000040ff || image_pixel(both, 2, 1) != 0xff0000ff {
        return err("SDL sprite clipping or modulation");
    }
    if image_pixel(icon, 2, 0) != 0x0000ffff { return err("resized color"); }
    let turned = sdl.rotate(icon, -90.0, "linear")?;
    if image_height(turned) != 4 || image_pixel(turned, 0, 0) != 0x0000ffff {
        return err("rotation");
    }
    let a = sdl.vertex(0.0, 0.0, 0.0, 0.0, 0xffffffff);
    let b = sdl.vertex(4.0, 0.0, 0.0, 0.0, 0xffffffff);
    let c = sdl.vertex(0.0, 2.0, 0.0, 0.0, 0xffffffff);
    let face = sdl.geometry(icon, art, [a, b, c], [0, 1, 2])?;
    if image_pixel(face, 2, 0) != 0xff0000ff || image_pixel(face, 2, 1) != 0x0000ffff {
        return err("textured geometry");
    }
    let page = sdl.surface(3, 1, 0x000000ff)?;
    let dot = sdl.point(1.0, 0.0);
    let row = sdl.draw_lines(page, [sdl.point(-1.0, 0.0), dot], 0xff000080, "blend")?;
    let line = sdl.draw_points(row, [dot], 0x002000ff, "add")?;
    let done = sdl.fill_rects(line, [sdl.rect(2.0, 0.0, 2, 1)], 0x01020304, "none")?;
    if image_pixel(done, 1, 0) != 0x802000ff || image_pixel(done, 2, 0) != 0x01020304 {
        return err("drawing on a surface");
    }
    if sdl.crc32(0, b"123456789") != 0xcbf43926 { return err("CRC"); }
    print("ready");
    return ok(());
}
''',
        "image": '''
use std qr;
use std raster;
fn main() -> result<unit> {
    let symbol = qr.encode(b"ready", "M")?;
    let png = raster.encode(qr.image(symbol, 4, 6, false)?, "png")?;
    let bmp = raster.encode(raster.decode(png)?, "bmp")?;
    if bmp[0..2] != b"BM" || bmp[14] != 124 { return err("RustV-SDL BMP"); }
    let texts = qr.read(raster.decode(bmp)?)?;
    if list_len(texts) != 1 { return err("missing QR symbol"); }
    print(texts[0]);
    return ok(());
}
''',
        "shared": '''
use std parquet;
use std syntax;
use std json;
use std text;
use sdk gitbox_storage;
json struct Probe(text message);
fn verify(path snapshot) -> result<int> {
    let tree=syntax.parse("rust","fn check() {}")?;
    let nodes=syntax.nodes(tree,["function_item"],1);
    if list_len(nodes)!=1 {return err("expected function");}
    if let some(name)=syntax.field(nodes[0],"name") {
        let stored=json.store_zstd(snapshot,Probe(syntax.text(name,80)),65536,65536)?;
        let record:Probe=json.read_zstd(snapshot,65536,65536)?;
        if record.message!="check" {return err("snapshot mismatch");}
    } else {return err("missing syntax field");}
    let rules = await_rust(gitbox_storage.text_rules("check.txt", "ordinary prose"));
    if list_len(rules)!=0 {return err("unexpected rule");}
    print(text.trim(" ready "));return ok(0);
}
fn main() -> int {
    match verify(args()[0]) {ok(code) {return code;} err(reason) {stderr(reason);return 1;}}
}
''',
    }.items():
        program = work / f"{name}.rv"
        program.write_text(source + "\n")
        executable = work / name
        subprocess.run([sdk / "rustv1", "check", program], check=True, env=env)
        subprocess.run([sdk / "rustv1", "build", program, "-o", executable], check=True, env=env)
        if subprocess.check_output([executable, work / "snapshot.zst"], env=env) != b"ready\n":
            raise RuntimeError(f"staged {name} SDK consumer produced the wrong output")


def check_lessons(sdk, work, all_lessons):
    lessons = json.loads((sdk / "docs/tutorials/lessons.json").read_text())
    env = {"PATH": "", "HOME": str(work), "CARGO_HOME": str(work), "CARGO_NET_OFFLINE": "true"}
    checked = 0
    visual_checks = 0
    for item in lessons:
        source = (sdk / item["path"]).resolve(strict=True)
        if not source.is_relative_to(sdk) or source.suffix != ".rv":
            raise ValueError(f"unexpected lesson path {source}")
        if "replay" in item:
            replay = (sdk / item["replay"]).resolve(strict=True)
            if not replay.is_relative_to(sdk) or replay.suffix != ".json":
                raise ValueError(f"unexpected lesson replay {replay}")
            json.loads(replay.read_text())
        assets = {}
        for name in item.get("assets", []):
            if Path(name).is_absolute() or ".." in Path(name).parts:
                raise ValueError(f"unexpected lesson asset {name}")
            asset = (source.parent / name).resolve(strict=True)
            if not asset.is_relative_to(source.parent) or not asset.is_file():
                raise ValueError(f"unexpected lesson asset {asset}")
            assets[name] = asset
        if not all_lessons and item["id"] not in {
            "names", "contrast", "station-report", "test-a-sign", "swatches", "kingfisher", "ferry", "lens"
        }:
            continue
        if item.get("visual") and not (sdk / "lantern-engine").is_dir():
            subprocess.run([sdk / "rustv1", "check", source], check=True, env=env, cwd=work, timeout=90)
            visual_checks += 1
            continue
        binary = work / "lesson"
        subprocess.run([sdk / "rustv1", "build", source, "-o", binary], check=True, env=env,
                       cwd=work, timeout=90)
        runtime = env
        if item.get("live"):
            image = work / (item["id"] + ".png")
            runtime = dict(env, RUSTV_LANTERN_PREVIEW_FRAME="17", RUSTV_LANTERN_PREVIEW_FILE=str(image))
        # Runtime fixtures are relative to the project, even for a standalone
        # executable. Keep edits and undeclared files out of the next run.
        with tempfile.TemporaryDirectory(dir=work) as project:
            for name, asset in assets.items():
                target = Path(project) / name
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(asset, target)
            output = subprocess.run([binary, *item.get("args", [])], input=item.get("stdin", "").encode(),
                                    capture_output=True, env=runtime, cwd=project, timeout=15)
        if item.get("live") and not image.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"):
            raise RuntimeError(f"no preview for {item['id']}")
        if output.returncode or output.stderr or output.stdout != item["output"].encode():
            raise RuntimeError(f"staged lesson {item['id']} failed: {output}")
        checked += 1
    if checked < 2:
        raise RuntimeError("missing packaged SDK lessons")
    print(f"Ran {checked} bundled lessons and checked {visual_checks} more with an empty PATH")


def check_playground(sdk, work):
    # Resolve the manual relative to the installed driver. Neither the build
    # tree nor tools from the packager's shell should be needed here.
    env = {"HOME": str(work), "PATH": ""}
    driver = sdk / "rustv1"
    project = work / "new harbor"
    game = work / "lights.html"
    def run(*args):
        return subprocess.check_output([driver, *args], env=env, cwd=work, timeout=90)
    manual = (sdk / "site/compiled/manual.js").read_text()
    data = json.loads(manual.split(" = ", 1)[1].strip().removesuffix(";"))
    if set(data["modules"]) != set(run("--modules").decode().splitlines()):
        raise RuntimeError("installed compiler and manual list different modules")
    run("doctor", "--quick")
    run("new", "--lantern", "--template", "parade", "--with-tests", project)
    run("check", project)
    results = run("test", project)
    for expected in (b"ok  test_arrival", b"ok  test_postcard", b"2 passed, 0 failed"):
        if expected not in results:
            raise RuntimeError(f"staged Sky Parade tests did not run: {results!r}")
    run("web", "--playground", project, "-o", game)
    page = game.read_text()
    match = re.search(r"^const RUSTV_INPUT = (.+);$", page, re.M)
    if not match or "@@PROGRAM@@" in page or "AGFzbQ" not in page:
        raise RuntimeError("incomplete standalone playground game")
    program = json.loads(match[1])
    if program.get("files"):
        raise RuntimeError("export included unexpected files from the Sky Parade test project")
    source = base64.b64decode(program["source"], validate=True)
    if source != (sdk / "examples/lantern/parade.rv").read_bytes():
        raise RuntimeError("exported project differs from the installed Sky Parade source")
    print("Created, checked, tested and exported Sky Parade with the bundled manual and an empty PATH")


def check_package(package, all_lessons=False):
    # The expanded toolchain can be several times larger than the archive.
    # Keep the archive on its destination volume for atomic replacement.
    # Let builders put the executable test copy on a separate volume.
    parent = None if package.is_dir() else os.environ.get("TMPDIR") or package.parent
    with tempfile.TemporaryDirectory(dir=parent) as temp:
        root = Path(temp)
        if package.is_dir():
            sdk = package
        else:
            sdk = root / "sdk"
            sdk.mkdir()
            # This is the archive just written by the packager. Its generated
            # aliases are relative and all regular files are under the SDK root.
            with tarfile.open(package, "r:gz") as tar:
                tar.extractall(sdk, filter="data")
        for target, source in (("lantern-engine", "lantern"), ("lantern-web", "lantern-web")):
            folder = sdk / target
            tree = sdk / "sources" / source
            if (folder / "LICENSE").exists() or (tree / "Cargo.toml").exists():
                if not lantern_package.verify(folder, tree):
                    raise RuntimeError(f"unexpected engine sources in {target}")
        check_sdk(sdk, root)
        check_lessons(sdk, root, all_lessons)
        if (sdk / "site").is_dir() or (sdk / "lantern-web").is_dir():
            check_playground(sdk, root)
        if (sdk / "lantern-engine").is_dir():
            for font in ("NotoSansMono-LICENSE.txt", "LICENSE-fontdue"):
                notice = sdk / "licenses" / font
                source = sdk / "sources/lantern/assets/fonts" / font
                if not notice.is_file() or (source.is_file() and notice.read_bytes() != source.read_bytes()):
                    raise RuntimeError(f"missing or incorrect Lantern font notice: {font}")
            probe = Path(__file__).resolve().parents[1] / "tests/sdk/lantern.py"
            subprocess.run([sys.executable, probe, sdk], check=True)
        if (sdk / "lantern-web").is_dir():
            game = root / "pond.html"
            subprocess.run([sdk / "rustv1", "web", sdk / "docs/tutorials/kingfisher.rv", "-o", game],
                           check=True, env={"HOME": str(root), "PATH": ""}, cwd=root, timeout=90)
            page = game.read_text()
            if not page.startswith("<!doctype html>") or "@@PROGRAM@@" in page or "AGFzbQ" not in page:
                raise RuntimeError("incomplete standalone Lantern game")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path, help="Linux SDK archive or unpacked directory")
    parser.add_argument("--all-lessons", action="store_true", help="run every supported tutorial")
    args = parser.parse_args()
    check_package(args.package.resolve(), args.all_lessons)
