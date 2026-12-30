"""Verify compiled Lantern games through the development or extracted SDK."""
import argparse
import base64
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile
from lantern_pixels import rgba

ROOT = Path(__file__).resolve().parents[2]
cli = argparse.ArgumentParser()
cli.add_argument("sdk", type=Path, nargs="?", default=ROOT / "build/lantern-local")
cli.add_argument("--browser", action="store_true", help="also run real-browser tests with Playwright")
cli.add_argument("--compare-playground", action="store_true", help="compare audio and graphics with the built playground")
options = cli.parse_args()
sdk = options.sdk.resolve()
compiler = sdk / "rustv1"
bundled = (sdk / "backend").is_dir()
examples = sdk if bundled else ROOT
media = examples / "examples/lantern"
lessons = examples / "docs/tutorials"
controls = 'Drag or press </script><script>window.outside=true</script> ☂'

with tempfile.TemporaryDirectory(prefix="Lantern games ") as tmp:
    root = Path(tmp)
    env = {"PATH": "", "HOME": tmp, "CARGO_HOME": tmp, "CARGO_NET_OFFLINE": "true",
           "SDL_VIDEO_DRIVER": "unavailable", "SDL_AUDIO_DRIVER": "unavailable"}
    if not bundled:
        env = {**os.environ, **env, "PATH": os.environ["PATH"], "HOME": os.environ["HOME"]}

    def call(*args, status=0):
        result = subprocess.run([compiler, *args], cwd=root, capture_output=True, env=env, timeout=90)
        assert result.returncode == status, (args, result)
        assert not list(root.glob(".rustv-*")), args
        return result

    def page(program, *sources, args=(), controls=controls, replay=None):
        file = root / (program + ".html")
        flags = ["--replay", replay] if replay else []
        if controls is None:
            catalog = json.loads((lessons / "lessons.json").read_text())
            controls = next(entry["controls"] for entry in catalog if entry["id"] == program)
        else:
            flags += ["--controls", controls]
        call("web", *flags, *sources, "-o", file, "--", *args)
        html = file.read_text()
        assert html.lower().count("</script") == 1
        assert "window.outside" not in html and "connect-src 'none'" in html
        assert not re.search(r'<script [^>]*src=', html) and "@@PROGRAM@@" not in html
        assert "Playground" not in html and "rustv-frontend" not in html
        worker = json.loads(re.search(r"^const RUSTV_WORKER = (.+);$", html, re.M)[1])
        assert worker == (ROOT / "web/worker.js").read_text()
        wasm = base64.b64decode(re.search(r'^const RUSTV_GAME = "(.+)";$', html, re.M)[1], validate=True)
        assert wasm.startswith(b"\0asm") and bytes(ROOT) not in wasm and bytes(root) not in wasm
        (root / (program + ".wasm")).write_bytes(wasm)
        config = json.loads(re.search(r"^const RUSTV_INPUT = (.+);$", html, re.M)[1])
        assert [base64.b64decode(a).decode() for a in config["args"]] == list(args)
        assert base64.b64decode(config["hint"]).decode() == controls
        if replay:
            assert base64.b64decode(config["replay"]) == replay.read_bytes()
        else:
            assert "replay" not in config
        notices = base64.b64decode(re.search(r'data:application/zip;base64,([^"]+)', html)[1])
        with zipfile.ZipFile(io.BytesIO(notices)) as archive:
            assert archive.testzip() is None
            engine_notice = archive.read("LanternEngine.txt")
            assert engine_notice == (sdk / "lantern-engine/NOTICE").read_bytes()
            assert (sdk / "lantern-engine/REVISION").read_text().strip() in engine_notice.decode()
            assert archive.read("SDL-LICENSE.txt") == (ROOT / "stdlib/sdl/LICENSE.txt").read_bytes()
            assert archive.read("SDL-rotate-LICENSE.txt") == (ROOT / "stdlib/sdl/LICENSE.rotate.txt").read_bytes()
            assert archive.read("SDL-yuv2rgb-LICENSE.txt") == (ROOT / "stdlib/sdl/LICENSE.yuv2rgb.txt").read_bytes()
            notices = archive.read("third-party.txt")
            assert b"adapted from fontdue 0.9.4" in notices and b"Joe C (mooman219)" in notices
            assert b"GNU GENERAL PUBLIC LICENSE" in archive.read("RustV-LICENSE.txt")
            for name in ("RUNTIME-EXCEPTION.md", "CREDITS.md"):
                assert archive.read("RustV-" + name) == (ROOT / name).read_bytes()
        return wasm

    assert b"rustv1 web" in call("--help").stdout
    project = root / "Begin here"
    call("new", "--lantern", project)
    source = project / "main.rv"
    starter = {source: source.read_bytes(), project / "RustV.toml": (project / "RustV.toml").read_bytes(),
               project / ".gitignore": b"/.env\n/.env.*\n!/.env.example\n"}
    assert {p: p.read_bytes() for p in project.iterdir()} == starter
    preserved = root / "earlier.html"
    preserved.write_text("keep")
    invalid = root / "invalid.rv"
    for code, error in [
        ('fn main() { print("lantern::rv_run("); }', b"lantern.run"),
        ('use std fs; fn main() {}', b"standard modules"),
        ('use rust example; fn main() {}', b"standard modules"),
        ('use sdk example; fn main() {}', b"standard modules"),
        ('use lantern; fn main() { let @; }', b"invalid.rv:1:"),
    ]:
        invalid.write_text(code)
        assert error in call("web", invalid, "-o", preserved, status=1).stderr
    for args in [[], [source, "-o", "file.txt"], [source, "-o", "two.wasm", "--", "x"],
                 [source, "-o", preserved, "-o", "file.html"], [source, "--replay", "absent.json", "-o", preserved],
                 [source, "-o", preserved, "--controls", "x" * 2049],
                 [source, "-o", preserved, "--", "x" * 32769],
                 [source, "--replay", preserved, "-o", preserved]]:
        call("web", *args, status=1)
    link = root / "alias.html"
    os.link(source, link)
    assert b"aliases" in call("web", source, "-o", link, status=1).stderr
    link.unlink()
    link.symlink_to(preserved)
    call("web", source, "-o", link, status=1)
    assert preserved.read_text() == "keep"
    assert not (project / "target").exists()
    assert not (project / "Cargo.toml").exists()

    demo = media / "cove.json"
    postcard = root / "postcard.rv"
    postcard.write_text('''
use lantern as draw;
fn paint() -> result<unit> {
    let canvas = draw.frame(3, 2)?;
    draw.transparent(canvas);
    let alias = canvas;
    let tile = draw.frame(7, 1)?;
    draw.clear(tile, 0x245599);
    draw.blend_rect(alias, 2.0, 1.0, 1, 1, 0x12a4ff, 7)?;
    let scratch = draw.frame(1, 1)?;
    let snapshot = draw.freeze(tile)?;
    if let ok(value) = draw.set(tile, 99999.0, 0.0, 0) { return err("invalid coordinate"); }
    write_bytes("out.bin", b"discard");
    write_bytes("out.bin", hex"00ff807f");
    print("postcard");
    return ok(());
}
fn main() -> result<int> {
    if list_len(args()) == 1 { return ok(0); }
    let scratch = draw.frame(4, 5)?;
    draw.clear(scratch, 0xffffff);
    paint()?;
    if list_len(args()) == 2 { return err("paint failed"); }
    if list_len(args()) == 3 { return ok(7); }
    return ok(0);
}
''')
    drawings = {"reef": lessons / "signal_reef.rv", "loom": lessons / "loom.rv", "postcard": postcard,
                "tiles": ROOT / "tests/programs/lantern/tiles.rv", "lighting": ROOT / "tests/programs/lantern/lighting.rv"}
    for name, source_file in drawings.items():
        page(name, source_file)
    call("web", postcard, "-o", root / "drawing.wasm")
    assert (root / "drawing.wasm").read_bytes() == (root / "postcard.wasm").read_bytes()
    assert b"still drawing" in call("web", postcard, "--replay", demo, "-o", preserved, status=1).stderr
    assert preserved.read_text() == "keep"
    games = {name: lessons / (name + ".rv") for name in ("kingfisher", "bells", "flutter", "garden", "ferry")}
    games.update(glow=source, cove=media / "firefly_cove.rv", music=ROOT / "tests/programs/lantern/lantern_music.rv")
    games["actions"] = ROOT / "tests/programs/lantern/controls.rv"
    games["contacts"] = ROOT / "tests/programs/lantern/contacts.rv"
    games["focus"] = ROOT / "tests/programs/lantern/focus.rv"
    games["rose"] = lessons / "rose.rv"
    games["mail"] = media / "air_mail.rv"
    games["carp"] = lessons / "sky_carp.rv"
    games["night"] = lessons / "night_line.rv"
    games["aurora"] = lessons / "aurora_post.rv"
    games["tea"] = lessons / "tea.rv"
    games["loop"] = lessons / "loop_lab.rv"
    games["pocket"] = lessons / "pocket_pixels.rv"
    games["sunskip"] = media / "sunskip.rv"
    games["pearlight"] = media / "pearlight.rv"
    games["stars"] = lessons / "stars.rv"
    games["stack"] = media / "stack.rv"
    games["pass"] = media / "night_pass.rv"
    games["honey"] = media / "honey.rv"
    games["jelly"] = media / "jelly.rv"
    games["terrarium"] = media / "terrarium.rv"
    games["captures"] = ROOT / "tests/programs/lantern/lantern_captures.rv"
    games["peaks"] = media / "peaks.rv"
    games["parade"] = media / "parade.rv"
    games["lily"] = media / "lily.rv"
    games["lens"] = media / "lens.rv"
    games["entry"] = ROOT / "tests/programs/language/entry.rv"
    for name, file in games.items():
        page(name, project if name == "glow" else file, replay=demo if name == "cove" else None,
             controls=None if name == "terrarium" else controls)
    call("web", project, "-o", root / "raw.wasm")
    assert (root / "raw.wasm").read_bytes() == (root / "glow.wasm").read_bytes()
    assert set(project.iterdir()) == set(starter)
    assert all(path.read_bytes() == before for path, before in starter.items())

    extra = root / "extra.rv"
    extra.write_text('''
use std color;
use std math;
use std option;
use std result;
use std text;
use std raster;
use std sdl;
use std bytes;
use std csv;
use std encoding;
use std grid as tiles;
use std history as edits;
use std music;
use std seq;
const SEA = "sea";
const WIDTH: int = HEIGHT * 2;
eq struct Item<T>(text name, T value);
enum Filter<T> { All, Select(Item<T>) }
fn pick_max<T, K: ord>(list<T> items, fn(T) -> K key) -> option<T> {
    seq.max_by(items, key)
}
fn ink() -> result<int> {
    let notes = music.parse(music.transpose("C4+E4 ~ | . Bb3", 7i64)?)?;
    if music.keys_at(notes, 1) != some([67, 71]) || music.beats(notes) != some(4) {
        return err("score");
    }
    let chart = tiles.generate(3, 2, |x, y| x + 3 * y)?;
    let sea = tiles.map_indexed(chart, |x, y, n| n < 4)?;
    let some(filled) = tiles.flood_fill(sea, 1, 0, false) else { return err("missing tile"); };
    for let true in filled.cells { return err("grid fill"); }
    if tiles.rotated(chart, 1)?.cells != [3, 0, 4, 1, 5, 2] { return err("grid rotation"); }
    if csv.align_tabs(hex"4109310a42420932", 1, 1)? != b"A  1\\nBB 2" ||
       encoding.decode_utf16(hex"3dd842de", true, 4) != some("🙂") ||
       encoding.decode_utf16(hex"d83dde42", false, 3) != none() {
        return err("web tab stops and UTF-16");
    }
    let badge = encoding.uint_be(0x80ff00, 3)?;
    if badge != hex"80ff00" || encoding.read_uint_le(badge, 0, 2) != some(0xff80) ||
       encoding.read_uint_be(badge, 0x100000000, 3) != none() {
        return err("web binary fields");
    }
    let data = hex"ff008000fe";
    let some(part) = bytes.split_once(data, hex"00") else { return err("no marker"); };
    if part.first != hex"ff" || part.second != hex"8000fe" ||
       bytes.rfind(data, hex"00") != some(3) || bytes.strip_prefix(data, hex"ff") != some(hex"008000fe") {
        return err("web binary search");
    }
    let day = sdl.date(2024i64, 2, 29)?;
    let leap = sdl.day_info(day)?;
    if leap.weekday != 4 || leap.day_of_year != 59 || leap.days_in_month != 29 ||
       sdl.timestamp(day)? != 1709164800000000000i64 ||
       sdl.timestamp(sdl.utc(-1i64))? != -1i64 ||
       sdl.from_filetime(sdl.to_filetime(-123456789i64)) != -123456700i64 ||
       sdl.ticks_ns(0xfffffffffffffffe, 1, 1000000000)? != 3 ||
       sdl.ticks_ms(0, 48000, 48000)? != 1000 {
        return err("SDL time in WebAssembly");
    }
    let mut row = hex"00ff";
    let before = row;
    row[0] += 1;
    let some(old) = byte_replace(row, 1, 128) else { return err("byte replace"); };
    if before != hex"00ff" || old != 255 || bytes.len(row) != 2 ||
       encoding.hex_int(row[1]) != "80" || encoding.hex(row) != "0180" ||
       encoding.unhex(encoding.hex_upper(row))? != row ||
       encoding.decode64(encoding.base64(row))? != row {
        return err("web byte edits or encodings");
    }
    let colors = set_from(seq.map(["Sky", "SKY", "sea"], text.lower));
    if set_values(colors) != ["sea", "sky"] { return err("color names"); }
    let names = set_values(colors);
    let fallback = option.unwrap_or_else(list_get(names, 2), || names[1]);
    let chosen = option.unwrap_or_else(list_first(names), || names[2]);
    let count = result.map_err(parse_int("2"), |why| f"count {why}")?;
    let labels = seq.try_map_indexed(["2", "3"], |i, label| {
        return ok(parse_int(label)? + i);
    })?;
    if labels != [2, 4] { return err("checked rows"); }
    if pick_max(labels, |x| x) != some(4) { return err("generic callback"); }
    let selected: Filter<list<int>> = Filter::Select(Item("Sky", labels));
    let Filter::Select(Item::{value: levels, ..}) = selected else { return err("empty"); };
    if levels != labels { return err("nested generic payload"); }
    let track: edits.Timeline<list<int>> = edits.start(labels, 2);
    let revised = edits.edit(track, |items| seq.map(items, |n| n + 1));
    if edits.undo(revised).current != labels || edits.redo(edits.undo(revised)).current != [3, 5] {
        return err("undo a web edit");
    }
    let ordered = seq.merge_by(labels, [2, 3], |n| n);
    if ordered != seq.merge([2, 2], [3, 4]) || seq.partition_point(ordered, |n| n <= 2) != 2 ||
       seq.binary_search(ordered, 2) != some(0) || seq.lower_bound(ordered, 2) != 0 ||
       seq.upper_bound(ordered, 2) != 2 { return err("ordered search"); }
    let slots = seq.map(labels, |_| -> option<text> { return none(); });
    if list_len(slots) != 2 { return err("typed slots"); }
    if seq.step_by(labels, ~0)? != [2] || seq.cycle_at([2, 4, 7], ~0) != some(2) ||
       seq.rotated([1, 2, 3], -9223372036854775808i64) != [2, 3, 1] ||
       seq.interleave(labels, [3]) != seq.intersperse(labels, 3) {
        return err("pattern order on 32-bit targets");
    }
    if fallback != "sky" || chosen != SEA || count != list_len(names) || WIDTH != count {
        return err("selection");
    }
    let some("sea") = list_first(set_values(colors)) else { return err("color order"); };
    let receiver = sdl.pixel_spec("nv12", "bt709")?;
    let joined = sdl.pack_rows(hex"1011ffff1213ffff8081", 2, 2, 4, receiver)?;
    let patch = sdl.rect(1.0, 0.0, 1, 1);
    if sdl.pixel_pitch(2, receiver)? != 2 || joined != hex"101112138081" ||
       sdl.update_pixels(joined, 2, 2, receiver, patch, hex"20abcd", 0)? != hex"10201213abcd" {
        return err("SDL padded video update");
    }
    let art = image_from_pixels(1, 1, [color.packed_rgba(color.parse("#52cecc")?)])?;
    let bmp = raster.encode(art, "bmp")?;
    if bmp[14] != 124 || bmp[138..] != hex"ccce52ff" ||
       image_bytes(raster.decode_as(bmp, "bmp")?) != image_bytes(art) {
        return err("RustV-SDL BMP in WebAssembly");
    }
    let png = raster.encode(art, "png")?;
    let big = sdl.resize(raster.decode(png)?, 2, 2, text.trim_end("nearest "))?;
    let panel = sdl.nine_slice(big, 4, 4, 1, 1, 0, 0)?;
    if image_pixel(panel, 3, 3) != image_pixel(big, 1, 1) { return err("nine-slice"); }
    let spec = sdl.index_spec(1, "msb")?;
    let palette = [0, 0x52ceccff];
    let packed = sdl.encode_indexed(big, spec, palette)?;
    if packed != hex"c0c0" ||
       image_bytes(sdl.indexed_image(packed, 2, 2, spec, palette)?) != image_bytes(big) {
        return err("indexed sprite");
    }
    if math.from_int(image_width(big)) != 2.0 { return err("width"); }
    let start = sdl.surface(2, 2, 0x000000ff)?;
    let p = sdl.point(1.0, 1.0);
    let blue = sdl.draw_lines(start, [sdl.point(-8.0, 1.0), p], 0x0000ccff, "none")?;
    let green = sdl.draw_points(blue, [p], 0x00ce00ff, "add")?;
    let card = sdl.fill_rects(green, [sdl.rect(1.0, 1.0, 2, 1)], 0x520000ff, "add")?;
    if image_pixel(card, 1, 1) != image_pixel(big, 1, 1) { return err("blended pixel"); }
    return ok(image_pixel(card, 1, 1) / 256);
}
''')
    custom = root / "main.rv"
    custom.write_text('''
use lantern as ui;
use std sdl;
const HEIGHT = 1;
fn check_conversion() -> result<unit> {
    let mic = sdl.audio_spec("u8", 1, 22050)?;
    let device = sdl.audio_spec("f32le", 2, 44100)?;
    let stream: sdl.AudioStream = sdl.audio_stream(mic, device)?;
    let track = sdl.writer();
    sdl.write_bytes(track, sdl.push_audio(stream, hex"004080")?)?;
    sdl.write_bytes(track, sdl.push_audio(stream, hex"c0ff808080")?)?;
    sdl.write_bytes(track, sdl.finish_audio(stream)?)?;
    if sdl.crc32(0, sdl.contents(track)) != 0x82b227d5 {
        return err("audio stream changed across targets");
    }
    let stereo = sdl.audio_spec("u8", 2, 32000)?;
    if sdl.remap_audio(b"abcd", stereo, [1i64, -1i64])? != hex"62806480" {
        return err("stereo routing");
    }
    return ok(());
}
fn show(ui.Frame page, ui.Input event, int mark) -> result<option<int>> {
    if ui.pressed(event, "E") { return err("callback error"); }
    if ui.pressed(event, "Escape") { return ok(none()); }
    ui.clear(page, mark);
    let mut light = ui.burst(ui.Vec2(10.0, 12.0), 0x33ff99, 251);
    light.speed = 0.0;
    light.gravity = 0.0;
    ui.draw_burst(page, light, 0.3)?;
    if ui.pixel(page, 10, 12) != some(0x33ff99ff) { return err("web burst"); }
    ui.clear(page, mark);
    let mask = sdl.index_spec(1, "lsb")?;
    let dot = ui.indexed_sprite(hex"02", 2, 1, mask, [0, 0xff2244ff])?;
    ui.blit(page, dot, 45.0, 21.0, 2, 1)?;
    ui.text(page, 2.0, 2.0, 1, "Go", 0xffffff)?;
    return ok(some(mark));
}
fn main() -> result<unit> {
    print(path_text(args()[0])?);
    if f"{1.25:.1} {0xcafe:06X} {3:02}" != "1.2 00CAFE 03" { return err("label"); }
    check_conversion()?;
    let state: sdl.Stream = sdl.writer();
    sdl.write_int(state, "i16le", -2i64)?;
    sdl.write_uint(state, "u64be", 0xabcdef1234567890)?;
    if sdl.tell(state) != 10 || sdl.contents(state) != hex"feffabcdef1234567890" ||
       sdl.seek(state, -8i64, "end")? != 2 || sdl.read_uint(state, "u64be")? != 0xabcdef1234567890 {
        return err("binary state");
    }
    let input = sdl.memory(sdl.contents(state), "read")?;
    if sdl.read_int(input, "i16le")? != -2i64 || sdl.read_exact(input, 2)? != hex"abcd" {
        return err("binary input");
    }
    let mut screen = ui.window("Sky </script> 雨", 48, 24);
    let tile = ui.decode_sprite(hex"424d52000000000000004600000028000000050000000200000001000400020000000c0000000000000000000000040000000000000038220c6344c3ff63cfe52063543dfa6305120000000501232fee0001")?;
    let bounds = ui.sprite_size(tile);
    if bounds.x != 5.0 || bounds.y != 2.0 { return err("compressed sprite size"); }
    if let ok(other) = ui.decode_sprite(b"BM") { return err("truncated sprite"); }
    return ui.run(screen, ink()?, show);
}
''')
    page("saves", ROOT / "tests/programs/storage/storage_game.rv")
    if options.browser and options.compare_playground:
        call("web", "--playground", ROOT / "tests/programs/storage/storage_game.rv", "-o", root / "saves-playground.html")
    page("custom", custom, extra, args=(controls, "", "日本語"))
    call("web", extra, custom, "-o", root / "combined.wasm")
    assert (root / "combined.wasm").read_bytes() == (root / "custom.wasm").read_bytes()
    subprocess.run(["node", ROOT / "tests/browser/web_target.cjs", root, demo], cwd=root, timeout=180, check=True)
    if options.compare_playground:
        subprocess.run(["node", ROOT / "tests/browser/music.cjs", root], cwd=root, timeout=240, check=True)

    checks = json.loads((root / "checks.json").read_text())
    games.update(drawings)
    games["custom"] = custom
    for name, frames in checks.items():
        binary = root / (name + ".app")
        files = [games[name]] + ([extra] if name == "custom" else [])
        call("build", *files, "-o", binary)
        for record in frames:
            png = root / "frame.png"
            png.unlink(missing_ok=True)
            run = {**env, "RUSTV_LANTERN_PREVIEW_FRAME": str(record["frame"]),
                   "RUSTV_LANTERN_PREVIEW_FILE": str(png)}
            if record.get("tape"):
                run["RUSTV_LANTERN_REPLAY"] = record["tape"]
            result = subprocess.run([binary, controls] if name == "custom" else [binary],
                                    cwd=root, capture_output=True, env=run, timeout=30)
            assert result.returncode == 0 and not result.stderr, result
            assert result.stdout.decode() == record["stdout"], (record, result)
            if name == "loop" and record["frame"] == 82:
                assert (root / "loop-2-5-6.wav").read_bytes() == (root / "expected.wav").read_bytes()
            if name == "postcard":
                assert (root / "out.bin").read_bytes() == bytes.fromhex("00ff807f")
            pixels = rgba(png.read_bytes(), record["width"], record["height"])
            assert pixels == (root / record["file"]).read_bytes(), (name, record["frame"])
    print(f"Compiled Lantern Web passed {sum(map(len, checks.values()))} native frame comparisons"
          + (" with an empty PATH" if bundled else ""), flush=True)
    if options.browser:
        subprocess.run(["node", ROOT / "tests/browser/web_browser.cjs", root], check=True, timeout=240)
        subprocess.run(["node", ROOT / "tests/browser/pocket_player.cjs", root], check=True, timeout=180)
        subprocess.run(["node", ROOT / "tests/browser/storage_player.cjs", root], check=True, timeout=180)
