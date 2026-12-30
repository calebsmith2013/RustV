"""Build an offline game pack from the manual's Lantern lessons."""
import argparse
import json
from pathlib import Path
import re
import shutil
from project_notices import copy_project_notices
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SITE = BUILD / "site"


def index(cards):
    # Share the manual's card layout. The resulting page needs no scripts.
    markup = subprocess.check_output([
        "node", "-e", "const render = require('./docs/gallery.js');"
        "process.stdout.write(render(JSON.parse(require('fs').readFileSync(0, 'utf8')),true));"
    ], cwd=ROOT, input=json.dumps(cards), text=True)
    return """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'self'; font-src 'self'; img-src 'self'">
<title>Lantern gallery · RustV</title>
<link rel="icon" href="assets/mark.svg" type="image/svg+xml">
<link rel="stylesheet" href="site.css">
<link rel="stylesheet" href="gallery.css">
</head>
<body>
<header class="mast"><div class="bar frame">
<a href="index.html" class="brand"><img src="assets/mark.svg" width="33" height="33" alt="">RustV</a>
<a href="README.txt" class="more">Controls and source</a>
</div></header>
<main class="frame">
""" + markup + "\n</main>\n</body>\n</html>\n"


def prepare_game(compiler, folder, item):
    name = item["id"]
    if not re.fullmatch("[a-z0-9_-]+", name):
        raise ValueError(f"Invalid game name {name!r}")
    source = ROOT / item["path"]
    target = folder / "source" / (name + ".rv")
    shutil.copyfile(source, target)
    for asset in item.get("assets", []):
        file = (source.parent / asset).resolve(strict=True)
        relative = file.relative_to(source.parent.resolve())
        destination = target.parent / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        if destination.exists() and destination.read_bytes() != file.read_bytes():
            raise ValueError(f"Gallery projects have conflicting files at {relative}")
        shutil.copyfile(file, destination)
    replay = []
    if "replay" in item:
        tape = target.with_suffix(".json")
        shutil.copyfile(ROOT / item["replay"], tape)
        replay = ["--replay", tape]
    if compiler:
        print(f"Compiling {name}", flush=True)
        subprocess.run([compiler, "web", "--controls", item["controls"], *replay,
                        target, "-o", folder / (name + ".html"), "--", *item.get("args", [])], check=True)
    poster = SITE / "compiled/scenes" / (name + ".png")
    shutil.copy2(poster, folder / "compiled/scenes" / poster.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--sdk", type=Path, default=BUILD / "lantern-local", help="compile with a Lantern Web SDK")
    mode.add_argument("--playground", action="store_true", help="export through the offline manual without an engine SDK")
    args = parser.parse_args()
    compiler = None if args.playground else args.sdk.resolve() / "rustv1"
    gallery = BUILD / ("lantern-starters" if args.playground else "lantern-gallery")
    output = BUILD / ("RustV-Lantern-starters.zip" if args.playground else "RustV-Lantern-games.zip")
    lessons = json.loads((ROOT / "docs/tutorials/lessons.json").read_text())
    games = sorted((g for g in lessons if g.get("live") and g.get("gallery")),
                   key=lambda g: g["gallery"]["rank"])
    if not games or len({g["id"] for g in games}) != len(games):
        raise ValueError("The gallery needs a nonempty set of distinct games")
    with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
        folder = Path(tmp) / "gallery"
        (folder / "source").mkdir(parents=True)
        (folder / "compiled/scenes").mkdir(parents=True)
        shutil.copytree(SITE / "assets/fonts", folder / "assets/fonts")
        for file in ["assets/mark.svg", "site.css", "gallery.css"]:
            shutil.copy2(SITE / file, folder / file)
        copy_project_notices(folder / "source")
        notes = [
            "RustV · Lantern gallery",
            "Extract the folder and open index.html, or open any game HTML file on its own.",
            "Select the picture for keyboard controls. If paused, choose Resume. Sound starts muted.",
            "Replays can contain typed text. Check the file before sharing a recording.",
        ]
        if args.playground:
            notes.extend([
                "These games run in the offline RustV playground. No engine installation is needed.",
                "Use Save RustV source or Save RustV project to keep the program and its assets.",
            ])
        else:
            sdk = compiler.parent
            notice = (sdk / "lantern-engine/NOTICE").read_text()
            if notice != (sdk / "lantern-web/NOTICE").read_text():
                raise ValueError("Lantern web and desktop notices differ")
            notes.extend(["", notice.rstrip()])
        for item in games:
            prepare_game(compiler, folder, item)
            notes.extend(["", item["gallery"]["title"] + " (" + item["id"] + ".html)", item["controls"]])
            if generator := item["gallery"].get("generator"):
                if not re.fullmatch("[a-z0-9_]+\\.rv", generator):
                    raise ValueError(f"Invalid asset generator name {generator!r}")
                generator_file = folder / "source" / "generators" / generator
                generator_file.parent.mkdir(exist_ok=True)
                shutil.copyfile(ROOT / "examples/lantern" / generator, generator_file)
                notes.append(f"Use the Lantern SDK to run source/generators/{generator} in an empty folder to redraw the assets.")
            if "replay" in item:
                notes.append("Open Replays and choose Watch example for a complete playthrough.")
        if args.playground:
            subprocess.run(["node", ROOT / "tools/export_gallery.cjs", folder],
                           input=json.dumps(games), text=True, check=True)
        notes.extend(["", "The source folder contains the RustV programs, local assets and example replays.",
                      "With the matching Lantern Web SDK, try these commands from this folder.", "",
                      "    rustv1 run source/glow.rv",
                      "    rustv1 web source/sunskip.rv --replay source/sunskip.json -o jump.html",
                      "", "Each game links to notices for its bundled software."])
        (folder / "README.txt").write_text("\n".join(notes) + "\n")
        (folder / "index.html").write_text(index(games))
        # File order and mtimes should not depend on the build machine.
        archive = Path(tmp) / output.name
        with zipfile.ZipFile(archive, "w") as pack:
            for file in sorted(folder.rglob("*")):
                if file.is_file():
                    entry = zipfile.ZipInfo(file.relative_to(folder).as_posix())
                    entry.external_attr = 0o100644 << 16
                    pack.writestr(entry, file.read_bytes(), compress_type=zipfile.ZIP_DEFLATED)
        if gallery.exists():
            gallery.rename(Path(tmp) / "previous")
        folder.rename(gallery)
        archive.replace(output)
    print(f"Built {len(games)} standalone games in {gallery} and build/{output.name}")


if __name__ == "__main__":
    main()
