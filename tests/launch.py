"""Run projects through the SDK driver from a path with spaces and no shell."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
from lantern_pixels import rgba

ROOT = Path(__file__).resolve().parents[1]
cli = argparse.ArgumentParser()
cli.add_argument("sdk", type=Path, nargs="?", default=ROOT / "build")
sdk = cli.parse_args().sdk.resolve()
compiler = sdk / "rustv1"
engine = (sdk / "lantern-engine").is_dir()

with tempfile.TemporaryDirectory(prefix="rustv run ") as tmp:
    root = Path(tmp)
    scratch = root / "temporary files"
    scratch.mkdir()
    env = {"HOME": tmp, "PATH": "", "CARGO_HOME": tmp, "CARGO_NET_OFFLINE": "true",
           "TMPDIR": str(scratch), "SDL_VIDEO_DRIVER": "unavailable", "SDL_AUDIO_DRIVER": "unavailable"}
    if not (sdk / "backend").is_dir():
        env = {**os.environ, **env, "PATH": os.environ["PATH"], "HOME": os.environ["HOME"]}

    def call(*args, code=0):
        result = subprocess.run([compiler, *args], cwd=root, env=env, capture_output=True, timeout=90)
        assert result.returncode == code, (args, result)
        assert not list(scratch.glob(".rustv-*")), args
        return result

    assert call("--help").stdout == call("-h").stdout
    assert b"new --lantern" in call("--help").stdout
    assert b"check [--lib] PROJECT" in call("--help").stdout
    assert b"--playground" in call("--help").stdout
    listed = call("new", "--lantern", "--list").stdout.decode()
    catalog = json.loads(call("new", "--lantern", "--list", "--json").stdout)
    assert json.loads(call("new", "--lantern", "--json", "--list").stdout) == catalog
    for invalid in (("--json",), ("--list", "--json", "unused"), ("--list", "--json", "--json")):
        call("new", "--lantern", *invalid, code=1)
    assert not (root / "unused").exists()
    assert [entry["name"] for entry in catalog] == [line.split()[0] for line in listed.splitlines()
                                                    if line.startswith("  ")]
    lessons = json.loads((ROOT / "docs/tutorials/lessons.json").read_text())
    aliases = {"stars": "sketch", "flutter": "sprite", "bells": "music"}
    choices = {aliases.get(item["id"], item["id"]): item for item in lessons if item.get("gallery")}
    assert len(choices) == sum("gallery" in item for item in lessons)
    assert set(choices) == {line.split()[0] for line in listed.splitlines() if line.startswith("  ")}
    assert not (root / "--list").exists()
    for name, item in choices.items():
        example = ROOT / item["path"]
        line = next(line for line in listed.splitlines() if line.split()[0] == name)
        assert item["gallery"]["title"] in line and ("[demo]" in line) == ("replay" in item), line
        entry = next(row for row in catalog if row["name"] == name)
        assert entry["title"] + " · " + entry["description"] == line.split(maxsplit=1)[1].removesuffix(" [demo]")
        assert entry["demo"] == ("replay" in item)
        directory = root / ("make " + name)
        args = ["--template", name, directory] if name != "sprite" else [directory, "--template", name]
        notice = call("new", "--lantern", *args).stdout
        assert b"rustv1 run" in notice and b"rustv1 preview" in notice and b"rustv1 web" in notice
        assert b"rustv1 check" in notice
        assert b"rustv1 web --playground" in notice
        expected = {"main.rv": example.read_bytes(),
                    "RustV.toml": f'[package]\nname = "make_{name}"\nversion = "0.1.0"\n'.encode()}
        expected.update({asset: (example.parent / asset).read_bytes() for asset in item.get("assets", [])})
        assert {p.relative_to(directory).as_posix(): p.read_bytes()
                for p in directory.rglob("*") if p.is_file()} == expected
        assert not call("check", directory).stdout
        if "replay" in item:
            demo = root / ("demo " + name)
            notice = call("new", "--lantern", "--with-demo", "--template", name, demo).stdout
            assert b"--replay" in notice and b"demo.json" in notice
            assert (demo / "demo.json").read_bytes() == (ROOT / item["replay"]).read_bytes()
            assert (demo / "main.rv").read_bytes() == example.read_bytes()
    for alias, name in aliases.items():
        folder = root / alias
        call("new", "--lantern", "--template", alias, folder)
        assert (folder / "main.rv").read_bytes() == (ROOT / choices[name]["path"]).read_bytes()

    # A failure partway through an asset project must leave the user's
    # existing files, links and directories alone.
    busy = root / "existing files"
    art = busy / "ferry"
    art.mkdir(parents=True)
    horn = art / "horn.wav"
    horn.write_bytes(b"keep")
    call("new", "--lantern", "--template", "ferry", busy, code=1)
    assert horn.read_bytes() == b"keep" and list(art.iterdir()) == [horn]
    assert not (busy / "main.rv").exists()
    linked = root / "linked"
    linked.mkdir()
    (busy / "post").symlink_to(linked, target_is_directory=True)
    call("new", "--lantern", "--template", "aurora", "--with-demo", busy, code=1)
    assert not list(linked.iterdir()) and not (busy / "demo.json").exists()
    taken = root / "taken"
    taken.mkdir()
    (taken / "main.rv").write_text("my source")
    call("new", "--lantern", "--with-demo", "--template", "aurora", taken, code=1)
    assert list(taken.iterdir()) == [taken / "main.rv"]
    assert (taken / "main.rv").read_text() == "my source"
    (taken / "demo.json").write_text("my recording")
    call("new", "--lantern", "--with-demo", "--template", "aurora", taken, code=1)
    assert not (taken / "post").exists() and (taken / "demo.json").read_text() == "my recording"
    # Test files are part of the same transaction as assets and demos.
    collision = root / "my tests"
    collision.mkdir()
    mine = collision / "strips_test.rv"
    mine.write_text("personal checks")
    call("new", "--lantern", "--with-tests", "--template", "aurora", "--with-demo", collision, code=1)
    assert list(collision.iterdir()) == [mine] and mine.read_text() == "personal checks"
    paint = root / "paint.rv"
    paint.write_text('use lantern as art; fn draw(art.Frame p) { art.clear(p, 0x102038); }')
    call("check", "--lib", paint)
    paint.write_text('use lantern as art; fn draw(art.Frame p) { art.clear(p, "blue"); }')
    invalid = call("check", "--lib", paint, code=1).stderr
    assert b"paint.rv:1:" in invalid and b"expected `int`, found `text`" in invalid, invalid
    assert b"This SDK includes Lantern core" not in invalid
    paint.write_text('use lantern; fn title(lantern.Input e) -> text { return e.txt; }')
    assert b"did you mean `text`" in call("check", "--lib", paint, code=1).stderr
    bad = root / "missing"
    typo = call("new", "--lantern", "--template", "skecth", bad, code=1).stderr
    assert b"--list" in typo and b"did you mean `sketch`" in typo
    assert b"no example recording" in call("new", "--lantern", "--with-demo", bad, code=1).stderr
    assert b"duplicate" in call("new", "--lantern", "--with-demo", bad, "--with-demo", code=1).stderr
    assert b"duplicate" in call("new", "--lantern", "--with-tests", bad, "--with-tests", code=1).stderr
    assert not bad.exists()
    assert b"duplicate" in call("new", "--lantern", "--template", "glow", "--template", "stack", bad, code=1).stderr
    call("new", "--lantern", bad, "--template", code=1)
    call("new", "--lantern", bad, "--list", code=1)
    call("new", "--lantern", "--unknown", code=1)
    assert not bad.exists() and not (root / "--unknown").exists()
    project = root / "two words"
    call("new", "--lantern", project)
    source = project / "main.rv"
    original = (ROOT / "docs/tutorials/glow.rv").read_bytes()
    assert source.read_bytes() == original
    call("new", "--lantern", project, code=1)
    call("new", "--lantern", "--template", "sketch", project, code=1)
    assert source.read_bytes() == original
    command = root / "argument.rv"
    command.write_text('fn main() -> int { print("value"); return 7; }')
    previous_incremental = env.get("RUSTV_INCREMENTAL_DIR")
    env["RUSTV_INCREMENTAL_DIR"] = str(root / "incremental checks")
    previous_files = set(root.iterdir())
    assert not call("check", command).stdout
    assert b"usage" in call("check", code=1).stderr
    assert b"usage" in call("check", command, "-o", command, code=1).stderr
    helper = root / "my helpers.rv"
    helper.write_text("struct main();")
    assert b"check --lib" in call("check", helper, code=1).stderr
    helper.write_text("enum main { Day, Night }")
    call("check", command, helper)
    helper.write_text('fn title() -> text { return "first"; }')
    assert b"check --lib" in call("check", helper, code=1).stderr
    call("check", "--lib", helper)
    helper.write_text('fn title() -> text {\n    let wrong: int = "no";\n    return int_text(wrong);\n}')
    issue = call("check", command, helper, code=1)
    assert b"my helpers.rv:2:22:" in issue.stderr and b"expected `int`, found `text`" in issue.stderr
    assert b"my helpers.rv:2:22:" in call("check", "--lib", helper, code=1).stderr
    helper.write_text('fn title() -> text { return embed_text("title.txt"); }')
    assert b"title.txt" in call("check", "--lib", helper, code=1).stderr
    (root / "title.txt").write_text("Ready")
    call("check", command, helper)
    assert set(root.iterdir()) == previous_files | {helper, root / "title.txt"}
    assert b"expected a value" in call("check", command, "--incremental-dir", code=1).stderr
    assert b"expected a directory" in call("check", command, "--incremental-dir", "", code=1).stderr
    assert b"duplicate" in call("check", "--incremental-dir", "a", "--incremental-dir", "b", command, code=1).stderr
    cache = root / "explicit check cache"
    call("check", "--incremental-dir", cache, command, helper)
    assert any(p.is_file() for p in cache.rglob("*"))
    call("check", "--lib", helper, "--incremental-dir", cache)
    assert set(root.iterdir()) == previous_files | {helper, root / "title.txt", cache}
    if previous_incremental is None:
        env.pop("RUSTV_INCREMENTAL_DIR")
    else:
        env["RUSTV_INCREMENTAL_DIR"] = previous_incremental
    assert call("run", command, "--", "--frame", code=7).stdout == b"value\n"
    command.write_text('fn main() -> result<unit> { print(path_text(args()[0])?); return ok(()); }')
    assert call("run", "-O", command, "--", "-o", "two words").stdout == b"-o\n"
    assert call("run", command, "--", "two words").stdout == b"two words\n"
    call("run", code=1)
    call("run", source, "-o", source, code=1)
    call("preview", "--frame", "-1", source, "-o", "late.png", code=1)
    call("preview", source, "-o", "a", "-o", "b", code=1)
    if engine:
        out = root / "screen shot.png"
        assert call("preview", root / "make sketch", "--frame", "15", "-o", out).stdout == b"5 tips\n"
        assert rgba(out.read_bytes(), 256, 144)
        song = call("preview", root / "make garden", "--frame", "15", "-o", out, "--", "--silent")
        assert song.stdout == b"240\n" and rgba(out.read_bytes(), 320, 184)
        won = call("preview", "--replay", ROOT / "examples/lantern/stack.json",
                   root / "make stack", "-o", out, "--", "--silent")
        assert won.stdout == b"Breakfast is served!\n"
        assert rgba(out.read_bytes(), 320, 180)
        solved = call("preview", "--replay", ROOT / "examples/lantern/honey.json",
                      root / "make honey", "-o", out)
        assert solved.stdout == b"Three flowers!\n"
        assert rgba(out.read_bytes(), 320, 200)
        peaks = root / "make peaks"
        assert call("preview", peaks, "-o", out).stdout == b"Postcard 0042\n"
        dusk = rgba(out.read_bytes(), 256, 160)
        assert call("preview", peaks, "-o", out, "--", "0042").stdout == b"Postcard 0042\n"
        assert dusk == rgba(out.read_bytes(), 256, 160)
        assert call("preview", peaks, "-o", out, "--", "44").stdout == b"Postcard 0044\n"
        moon = out.read_bytes()
        assert dusk != rgba(moon, 256, 160)
        assert b"seed" in call("preview", peaks, "-o", out, "--", "10000", code=1).stderr
        assert out.read_bytes() == moon
        captures = ROOT / "tests/lantern_captures.rv"
        for name, args in [("sketch", []), ("game", ["--game"])]:
            preview = call("preview", "--frame", "2", captures, "-o", out, "--", *args)
            assert preview.stdout == "".join(f"{name} {n} 0\n" for n in range(3)).encode()
            assert rgba(out.read_bytes(), 16, 12) == bytes([0, 0, 3, 255]) * (16 * 12)
        choir = root / "make jelly"
        reef = ROOT / "examples/lantern/jelly.json"
        assert call("preview", "--replay", reef, choir, "-o", out).stdout == b"All three reefs!\n"
        assert rgba(out.read_bytes(), 320, 220)
        terrarium = root / "make terrarium"
        seeds = root / "demo terrarium/demo.json"
        assert call("preview", "--replay", seeds, terrarium, "-o", out).stdout == b"It blinks!\n"
        assert rgba(out.read_bytes(), 320, 180)
        parade = root / "make parade"
        replay = ROOT / "examples/lantern/parade.json"
        assert call("preview", "--replay", replay, parade, "-o", out).stdout == b"80D8\n"
        assert rgba(out.read_bytes(), 256, 176)
        call("preview", parade, "-o", out)
        default = out.read_bytes()
        call("preview", parade, "-o", out, "--", "--silent")
        assert out.read_bytes() == default
        call("preview", parade, "-o", out, "--", "80d8")
        single = out.read_bytes()
        call("preview", parade, "-o", out, "--", "--silent", "80D8")
        assert out.read_bytes() == single
        for flags in [[], ["--silent"]]:
            extra = call("preview", parade, "-o", out, "--", *flags, "80D8", "41A2", code=1)
            assert b"Choose just one postcard code" in extra.stderr and out.read_bytes() == single
        for code, hint in [("000", b"four hex digits"), ("ZZZZ", b"digits 0 to 9"), ("0000" * 7, b"six lights")]:
            assert hint in call("preview", parade, "-o", out, "--", code, code=1).stderr
            assert out.read_bytes() == single
        caught = call("preview", "--replay", ROOT / "examples/lantern/lily.json",
                      root / "make lily", "-o", out, "--", "--silent")
        assert caught.stdout == b"Five lights!\n"
        assert rgba(out.read_bytes(), 320, 192)
        photos = call("preview", "--replay", ROOT / "examples/lantern/lens.json",
                      root / "make lens", "-o", out)
        assert photos.stdout == b"Photo of AMBER\nPhoto of TIDE\nPhoto of PLUM\n"
        assert rgba(out.read_bytes(), 320, 192)
        def take(i):
            output = call("preview", project, "--frame", str(i), "-o", out)
            assert output.stdout == b"80\n" and not output.stderr
            return rgba(out.read_bytes(), 256, 144)
        a = take(0)
        b = take(22)
        assert a != b and b == take(22)
        alias = project / "alias.png"
        os.link(source, alias)
        call("preview", project, "-o", alias, code=1)
        alias.unlink()
        alias.symlink_to(out)
        call("preview", project, "-o", alias, code=1)
        assert source.read_bytes() == original
        call("preview", command, "-o", out, "--", "hello", code=1)
        early = root / "early.rv"
        early.write_bytes(original.replace(b"if lantern.pressed", b"if event.frame == 2 || lantern.pressed"))
        assert b"stopped at frame 2" in call("preview", early, "--frame", "3", "-o", out, code=1).stderr
        assert rgba(out.read_bytes(), 256, 144) == b
        assert not list(root.glob(".rustv-*"))
        controls = call("preview", "--replay", ROOT / "tests/controls.json",
                        ROOT / "tests/controls.rv", "-o", out)
        assert controls.stdout == (b"Space / Cross / Tap\nstart\nforward\nSpace\nforward\nSouth\n"
                                   b"forward\nend\nstart\nend\nTap\nstart\nS\nend\n")
        assert rgba(out.read_bytes(), 16, 12)
        multitouch = call("preview", "--replay", ROOT / "tests/contacts.json",
                          ROOT / "tests/contacts.rv", "-o", out)
        assert multitouch.stdout == b"pinch\ncancel\ntap\n"
        assert rgba(out.read_bytes(), 64, 48)
        focus = call("preview", "--replay", ROOT / "tests/focus.json",
                     ROOT / "tests/focus.rv", "-o", out)
        assert focus.stdout == b"out\nin\nout\nin\n"
        assert rgba(out.read_bytes(), 16, 10)
        tape = root / "my game.json"
        probe = ROOT / "tests/replay.rv"
        tape.write_bytes((ROOT / "tests/replay.json").read_bytes())
        played = call("preview", "--replay", tape, probe, "-o", out)
        assert played.stdout == b"recorded input\n"
        last = rgba(out.read_bytes(), 32, 20)
        call("preview", probe, "--replay", tape, "--frame", "1", "-o", out)
        partial = out.read_bytes()
        assert last != rgba(partial, 32, 20)
        call("preview", probe, "--replay", tape, "-o", tape, code=1)
        call("preview", project, "--replay", tape, "-o", out, code=1)
        call("preview", probe, "--replay", tape, "--frame", "4", "-o", out, code=1)
        call("preview", probe, "--record", root / "bad", "-o", out, code=1)
        call("run", probe, "--replay", tape, "--record", root / "bad", code=1)
        assert tape.read_bytes() == (ROOT / "tests/replay.json").read_bytes()
        for item in [{"ticks": 0}, {"ticks": 36001}, {"focused": 1}, {"focusLost": "false"}, {"keys": ["Typo"]},
                     {"repeated": ["A", "A"]}, {"clickedAt": [0, 1]},
                     {"clicked": True, "clickedAt": [0]}, {"repeated": ["Typo"]},
                     {"pad": {"axes": [1, 0, 0, 0, -0.5]}}, {"extra": True}]:
            tape.write_text(json.dumps({"version": 1, "frames": [item]}))
            assert b"replay" in call("preview", probe, "--replay", tape, "-o", out, code=1).stderr
        assert out.read_bytes() == partial
        # Capture the last successful drawing on the main thread, even
        # if a helper creates, reads or fails to paint another canvas.
        tape.write_bytes((ROOT / "tests/replay.json").read_bytes())
        still = root / "still art.rv"
        art = """use lantern;

fn paint() -> result<unit> {
    let postcard = lantern.frame(3, 2)?;
    lantern.transparent(postcard);
    let tile = lantern.frame(7, 1)?;
    lantern.clear(tile, 0x245599);
    lantern.set(postcard, 2.0, 1.0, 0x12a4ff)?;
    let scratch = lantern.frame(1, 1)?;
    let snapshot = lantern.freeze(tile)?;
    if let ok(value) = lantern.set(tile, 99999.0, 0.0, 0) { return err("invalid coordinate"); }
    print("postcard");
    return ok(());
}

fn main() -> result<unit> {
    let scratch = lantern.frame(4, 5)?;
    lantern.clear(scratch, 0xffffff);
    return paint();
}
"""
        still.write_text(art)
        taken = call("preview", still, "-o", out)
        assert taken.stdout == b"postcard\n" and not taken.stderr
        want = out.read_bytes()
        assert rgba(want, 3, 2) == bytes(20) + bytes.fromhex("12a4ffff")
        call("preview", still, "--frame", "0", "-o", out)
        assert out.read_bytes() == want
        assert b"only frame 0" in call("preview", still, "--frame", "1", "-o", out, code=1).stderr
        assert b"replay" in call("preview", "--replay", tape, still, "-o", out, code=1).stderr
        assert call("run", still).stdout == b"postcard\n"
        still.write_text(art.replace('return paint();', 'paint()?; return err("paint failed");'))
        assert b"paint failed" in call("preview", still, "-o", out, code=1).stderr
        still.write_text('use lantern; fn main() -> int { let x = lantern.frame(4, 3); return 7; }')
        call("preview", still, "-o", out, code=7)
        still.write_text('use lantern; fn main() { print("only text"); }')
        assert b"lantern.frame" in call("preview", still, "-o", out, code=1).stderr
        assert out.read_bytes() == want
        assert not list(root.glob(".rustv-*"))

        still.write_text('use lantern; fn main() -> result<unit> { let a = lantern.frame(2, 4)?; '
                         'let b = lantern.frame(3, 1)?; return ok(()); }')
        call("preview", still, "-o", out)
        assert len(rgba(out.read_bytes(), 2, 4)) == 32

        # A running game can use offscreen scratch canvases as well.
        composite = root / "layers.rv"
        composite.write_bytes(original.replace(b"return ok(some(next));",
            b"let layer = lantern.frame(2, 2)?; return ok(some(next));"))
        call("preview", composite, "--frame", "22", "-o", out)
        assert rgba(out.read_bytes(), 256, 144) == b

        env.update(SDL_VIDEO_DRIVER="dummy", SDL_AUDIO_DRIVER="dummy")
        live = ROOT / "examples/lantern/window.rv"
        recording = root / "recording.json"
        assert call("run", "--record", recording, live, "--", "--smoke").stdout == b"four frames\n"
        data = json.loads(recording.read_bytes())
        assert data["version"] == 1 and len(data["frames"]) == 4, data
        assert all(frame["dt"] >= 0 for frame in data["frames"])
        assert call("run", "--replay", recording, live, "--", "--smoke").stdout == b"four frames\n"
        call("run", "--record", recording, live, "--", "--smoke", code=1)
        call("run", "--record", source, live, "--", "--smoke", code=1)
        assert source.read_bytes() == original
    else:
        assert b"Lantern SDK" in call("preview", project, "-o", "x.png", code=1).stderr
        assert b"Lantern SDK" in call("run", project, code=1).stderr
        for example in (source, root / "make sketch" / "main.rv"):
            why = call("build", example, "-o", root / "game", code=1).stderr
            assert b"Lantern SDK" in why and b"HTML playground" in why and b"error[E" not in why, why
            assert not (root / "game").exists()
print("Project creation, argument passing, exit codes and preview checks passed")
