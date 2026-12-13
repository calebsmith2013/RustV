"""Export from the core CLI and compare the bytes with the editor's real exporter."""
import argparse
import base64
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("sdk", type=Path, nargs="?", default=ROOT / "build")
sdk = parser.parse_args().sdk.resolve()
compiler = sdk / "rustv1"
bundled_manual = (sdk / "site").is_dir()
manual = Path(os.environ.get("RUSTV_DOCS") or (sdk / "site" if bundled_manual else ROOT / "build/site")).resolve()
lessons = json.loads((ROOT / "docs/tutorials/lessons.json").read_text())
games = [item for item in lessons if item.get("live") and item.get("gallery")]
book = json.loads((manual / "compiled/manual.js").read_text().split(" = ", 1)[1].strip().removesuffix(";"))
commands = {item["id"]: item["starterCommands"] for item in book["lessons"] if "gallery" in item}

with tempfile.TemporaryDirectory(prefix="playground export ") as name:
    root = Path(name)
    env = {"PATH": "", "HOME": name, "CARGO_HOME": name, "TMPDIR": name, "CARGO_NET_OFFLINE": "true"}
    if not (sdk / "backend").is_dir():
        env = {**os.environ, **env, "PATH": os.environ["PATH"], "HOME": os.environ["HOME"]}
    env.pop("RUSTV_SDK", None)
    # Exercise lookup beside the compiler when testing the combined SDK.
    if bundled_manual and not os.environ.get("RUSTV_DOCS"):
        env.pop("RUSTV_DOCS", None)
    else:
        env["RUSTV_DOCS"] = str(manual)

    def run(*args, error=None):
        result = subprocess.run([compiler, "web", "--playground", *args], cwd=root, env=env,
                                text=True, capture_output=True, timeout=90)
        assert not list(root.glob(".rustv-*")), args
        if error is None:
            assert result.returncode == 0 and "playground HTML" in result.stdout, (args, result)
        else:
            assert result.returncode and error in result.stderr, (args, error, result)

    # Use the same stand-alone inputs as the browser gallery. Check the
    # compiler, project archive, demo, notices and player, not just the title.
    source = root / "source"
    source.mkdir()
    for item in games:
        original = ROOT / item["path"]
        target = source / (item["id"] + ".rv")
        shutil.copyfile(original, target)
        for asset in item.get("assets", []):
            (source / asset).parent.mkdir(exist_ok=True, parents=True)
            shutil.copyfile(original.parent / asset, source / asset)
        if "replay" in item:
            shutil.copyfile(ROOT / item["replay"], target.with_suffix(".json"))
    subprocess.run(["node", ROOT / "tools/export_gallery.cjs", root, manual],
                   input=json.dumps(games), text=True, check=True)
    out = root / "one game.html"
    for item in games:
        # Execute the manual's exact commands, including optional project
        # files and tapes. No shell or explicit controls text is needed.
        create, export = (line.split() for line in commands[item["id"]].split(" &&\n"))
        assert create[:3] == ["rustv1", "new", "--lantern"] and export[:3] == ["rustv1", "web", "--playground"]
        subprocess.run([compiler, *create[1:]], cwd=root, env=env, capture_output=True, check=True, timeout=30)
        run(*export[3:])
        page = root / ("my-" + item["id"]) / "game.html"
        assert (root / (item["id"] + ".html")).read_bytes() == page.read_bytes(), item["id"]

    def controls(*args):
        run(*args, "-o", out)
        data = json.loads(re.search(r"^const RUSTV_INPUT = (.+);$", out.read_text(), re.M)[1])
        assert "replay" not in data
        return base64.b64decode(data["hint"], validate=True).decode()

    copy = root / "renamed.rv"
    original = (ROOT / "examples/lantern/terrarium.rv").read_text()
    copy.write_text(original)
    assert controls(copy) == next(x["controls"] for x in games if x["id"] == "terrarium")
    assert controls(copy, "--controls", "New keys") == "New keys"
    assert controls(copy, "--controls", "") == ""
    copy.write_text(original + "\n// new keys\n")
    assert controls(copy) == ""

    drawing = root / "drawing.html"
    picture = ROOT / "docs/tutorials/draw.rv"
    run(picture, "-o", drawing)
    first = drawing.read_bytes()
    assert b"Save PNG" in first and b"source" in first
    run(picture, "--replay", ROOT / "examples/lantern/cove.json", "-o", drawing, error="still drawing")
    assert drawing.read_bytes() == first

    app = root / "two words"
    app.mkdir()
    main = app / "main.rv"
    secret = app / "unrelated.txt"
    secret.write_text("This file must stay out of the export.")
    label = app / "label.txt"
    label.write_text("snow 雪")
    hint = "</script><script>window.outside=1</script>"
    starter = '''use lantern as art;
fn main() -> result<unit> {
    let title = embed_text("label.txt");
    print(embed_text("label.txt"));
    return art.sketch(title, 16, 12, |frame, e| {
        art.clear(frame, 0x203040);
        return ok(());
    });
}'''
    main.write_text(starter + "\n// " + hint)
    args = ["--playground", "--", "-o", hint, "雪"]
    run(app, "--controls", hint, "-o", out, "--", *args)
    html = out.read_text()
    assert hint not in html and html.lower().count("</script") == 1
    assert str(root) not in html and secret.read_text() not in html
    data = json.loads(re.search(r"^const RUSTV_INPUT = (.+);$", html, re.M)[1])
    decode = lambda s: base64.b64decode(s, validate=True).decode()
    assert decode(data["source"]) == main.read_text() and decode(data["hint"]) == hint
    assert list(map(decode, data["args"])) == args
    assert [[decode(key), decode(body)] for key, body in data["files"]] == [["label.txt", "snow 雪"]]

    # Type qualifiers are legal even though the types aren't callable. A
    # forward declaration may shadow a desktop-only prelude operation.
    main.write_text("use std editing as ed; " + starter.replace("let title =", """
    let line = ed.navigate(ed.select("☀", 0, 0), ed.Motion::End, false);
    let phase = art.DayPhase::Dawn;
    print(int_text(space(line.caret)));
    let title =""") + "\nfn space(int x) -> int { return x + 1; }")
    run(app, "-o", root / "enums.html")

    # Validation and failed type checking must leave the last game playable.
    run("--playground", app, "-o", out, error="duplicate")
    run(app, "-o", "game.wasm", error=".html")
    run(main, main, "-o", out, error="duplicate playground source")
    # Explicit and discovered sources must preserve the same entry point,
    # including a helper that sorts before main.rv and embeds adjacent data.
    multi = root / "multi"
    multi.mkdir()
    (multi / "lib").mkdir()
    (multi / "RustV.toml").write_text('[package]\nsources=["lib/greeting.rv"]\n')
    (multi / "ignored.rv").write_text("excluded from this game")
    (multi / "lib/title.txt").write_text("a private path must stay out of the page")
    entry = multi / "main.rv"
    module = multi / "lib/greeting.rv"
    entry.write_text(starter.replace('embed_text("label.txt")', 'greeting()'))
    module.write_text('fn greeting() -> text { return embed_text("title.txt"); }\n')
    page = multi / "game.html"
    run(multi, "-o", page)
    snapshot = page.read_bytes()
    run(module, entry, "-o", page)
    assert page.read_bytes() == snapshot
    packed = json.loads(re.search(r"^const RUSTV_INPUT = (.+);$", page.read_text(), re.M)[1])
    assert decode(packed["source"]) == entry.read_text()
    assert [(decode(k), decode(v)) for k, v in packed["files"]] == [
        ("lib/greeting.rv", module.read_text()), ("lib/title.txt", (multi/"lib/title.txt").read_text())]
    module.write_text('fn greeting() -> text { return 42; }')
    run(multi, "-o", page, error="greeting.rv:1:")
    assert page.read_bytes() == snapshot
    run(app, "-o", out, "--", "x" * 32768, "a", error="32 KiB")
    alias = root / "linked.html"
    alias.hardlink_to(label)
    run(app, "-o", alias, error="aliases")
    assert alias.read_text() == "snow 雪"
    label.write_text("x" * 131073)
    run(app, "-o", out, error="128 KiB")
    label.write_text("ok")
    for program, message in [
        (starter.replace("0x203040", '"blue"'), "main.rv:6:"),
        (starter + " " * 32768, "32 KiB"),
        ('fn main() { print("no game"); }', "lantern.run"),
        ("use std http; " + starter, "unavailable"),
        ("use std random as rng; " + starter.replace("print(embed_text", "let n = rng.int(); print(embed_text"),
         "main.rv:4:17: random.int is unavailable in the playground"),
        (starter.replace("art.clear", "art.claer"), "did you mean `lantern.clear`?"),
        ("use std seq; use std random; " + starter.replace("print(embed_text",
         'let n = seq.map([1], random.bytes); print(embed_text'), "random.bytes is unavailable"),
        (starter.replace("print(embed_text", "spawn hello(); print(embed_text"), "native scheduler"),
        (starter.replace("print(embed_text", "sleep(10); print(embed_text"), "native scheduler"),
        (starter.replace("print(embed_text", "let dirs = mounts(); print(embed_text"),
         "mounts is unavailable in the playground"),
        ("use std seq; " + starter.replace("print(embed_text",
         'let sizes = seq.map([path("x")], space); print(embed_text'), "space is unavailable"),
        ('use rust hello; ' + starter, "standard and Lantern"),
        (starter.replace("label.txt", "main.rv"), "portable"),
    ]:
        main.write_text(program)
        run(app, "-o", out, error=message)
    main.write_text(starter)
    env["RUSTV_DOCS"] = str(root)
    run(app, "-o", out, error="RUSTV_DOCS")
    (root / "compiled").mkdir()
    (root / "compiled/playground.json").write_text('{"version":"old"}')
    run(app, "-o", out, error="offline manual")
    shutil.copyfile(manual / "compiled/playground.json", root / "compiled/playground.json")
    (root / "compiled/player.js").write_text('const RUSTV_PLAYER = "@@OPTIONS@@ @@PROGRAM@@";')
    (root / "compiled/compiler.js").write_text('const RUSTV_COMPILER = "AGFzbQE=</script>";')
    run(app, "-o", out, error="incomplete playground compiler")
    assert out.read_text() == html
    print(f"All {len(games)} CLI exports matched the editor. Inputs, asset limits and failed writes checked.")
