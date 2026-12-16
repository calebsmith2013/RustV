"""Compare browser output and lowered modules against the matched native compiler."""
import base64
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile
from lantern_pixels import rgba

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SITE = BUILD / "site"
DRIVER = Path(os.getenv("RUSTV_DOCS_SDK", BUILD)) / "rustv1"
ENGINE = Path(os.getenv("RUSTV_LANTERN_SDK", BUILD / "lantern-local")) / "rustv1"


def assignment(name):
    text = (SITE / f"compiled/{name}.js").read_text()
    return json.loads(text.split(" = ", 1)[1].strip().removesuffix(";"))


# Verify original RGBA through the editor's compressed and fallback PNGs.
# 64 × 255 includes exactly 65,535 bytes once row filters are added.
png_test = (SITE / "project.js").read_text() + """
(async () => {
    const results = [];
    for (const stream of [globalThis.CompressionStream, undefined]) {
        globalThis.CompressionStream = stream;
        for (const [width, height] of [[3, 2], [127, 255], [512, 288], [64, 255]]) {
            const data = Uint8Array.from({length: 4 * width * height}, (_, i) => i * 33 ^ i >> 5 ^ i >> 3);
            const png = await lanternPng({width, height, data});
            results.push([width, height, Buffer.from(await png.arrayBuffer()).toString('base64')]);
        }
    }
    process.stdout.write(JSON.stringify(results));
})();
"""
drawings = json.loads(subprocess.check_output(["node", "-e", png_test], timeout=20))
assert len(drawings) == 8
for width, height, data in drawings:
    actual = rgba(base64.b64decode(data), width, height)
    assert actual == bytes((i * 33 ^ i >> 5 ^ i >> 3) & 255 for i in range(len(actual)))

manual = assignment("manual")
assert set(manual["modules"]) == set(subprocess.check_output([DRIVER, "--modules"], text=True).splitlines())
assert len(manual["api"]) == len({e["name"] for e in manual["api"]})
api = {item["name"]: item for item in manual["api"]}
assert set(manual["apiFields"]) <= set(manual["apiTypes"])
assert manual["apiFields"]["lantern.Input"]["elapsed"] == "f32"
for key in ["focused", "focus_lost", "focus_gained"]:
    assert manual["apiFields"]["lantern.Input"][key] == "bool"
assert manual["apiFields"]["lantern.Burst"]["origin"] == "lantern.Vec2"
assert manual["apiFields"]["lantern.Emitter"]["scatter"] == "lantern.Vec2"
assert manual["apiFields"]["lantern.Particle"]["phase"] == "f32"
assert manual["apiFields"]["lantern.Window"]["text_input"] == "bool"
assert manual["apiFields"]["collections.Deque"]["left"] == "list<T>"
assert api["collections.dequeue"]["returns"] == "option<collections.Job<T>>"
assert api["collections.stack_pop_many"]["returns"] == "option<(list<T>, collections.Stack<T>)>"
assert manual["apiFields"]["collections.MultiMap"]["groups"] == "map<K, list<V>>"
assert api["http.form_body"]["types"] == ["http.Call", "list<(text, text)>"]
assert api["http.open"]["returns"] == "result<http.Stream>"
assert api["http.read_chunk"]["returns"] == "result<option<bytes>>"
assert manual["apiFields"]["http.Stream"]["length"] == "option<int>"
assert api["fs.update_text"]["types"] == ["path", "int", "fn(option<text>) -> result<text>"]
assert manual["apiFields"]["fs.TempDir"]["path"] == "path"
assert manual["apiFields"]["fs.CopyReport"]["bytes"] == "int"
assert api["test.table"]["types"] == ["list<(text, T)>", "fn(T) -> result<unit>"]
assert api["test.check"]["returns"] == "result<option<test.Counterexample<T>>>"
assert manual["apiFields"]["test.Counterexample"]["value"] == "T"
assert api["task.try_map"]["types"] == ["list<T>", "int", "fn(T) -> result<U>"]
assert api["task.retry"]["types"][-1] == "mut fn(int) -> result<T>"
assert api["task.try_gather"]["types"] == ["task.Group<result<T>>"]
assert api["stats.linear_fit"]["returns"] == "result<stats.Line>"
assert api["stats.quantiles"]["returns"] == "result<list<f64>>"
assert manual["apiFields"]["stats.Line"]["r_squared"] == "option<f64>"
assert api["matrix.solve"]["returns"] == "result<list<f64>>"
assert api["matrix.lu"]["returns"] == "result<option<matrix.LU>>"
assert manual["apiFields"]["matrix.Matrix"]["data"] == "list<f64>"
assert api["unicode.word_spans"]["returns"] == "list<(int, int)>"
assert api["unicode.iter_graphemes"]["returns"] == "unicode.Graphemes"
assert api["csv.decode"]["returns"] == "result<list<T>>"
assert api["csv.write_record"]["types"] == ["csv.Output", "T"]
assert api["csv.columns"]["returns"] == "list<text>"
assert api["iter.map"]["types"] == ["iter.Iter<T>", "iter.Mapper<T, U>"]
assert api["iter.next"]["returns"] == "option<(T, iter.Iter<T>)>"
assert manual["apiFields"]["iter.Iter"]["next"] == "fn() -> option<(T, iter.Iter<T>)>"
assert api["graph.path"]["returns"] == "option<list<K>>"
assert api["graph.directed"]["types"] == ["list<(K, K)>"]
assert manual["apiFields"]["graph.Routes"]["distances"] == "map<K, int>"
assert manual["apiFields"]["history.Timeline"]["past"] == "list<T>"
assert manual["apiFields"]["grid.Grid"]["cells"] == "list<T>"
assert api["grid.map_indexed"]["returns"] == "result<grid.Grid<U>>"
assert api["grid.get"]["types"] == ["grid.Grid<T>", "int", "int"]
assert api["grid.regions"]["returns"] == "list<list<grid.Cell>>"
assert api["grid.neighbor_counts"]["returns"] == "result<grid.Grid<int>>"
assert api["grid.zip_with"]["returns"] == "result<grid.Grid<V>>"
assert api["grid.find"]["types"][-1] == "fn(T) -> bool"
assert api["grid.positions"]["returns"] == "list<grid.Cell>"
assert api["grid.rows"]["returns"] == "result<list<list<T>>>"
assert api["grid.overlay"]["types"] == ["grid.Grid<T>", "i64", "i64", "grid.Grid<T>", "fn(T) -> bool"]
assert api["grid.routes_for"]["returns"] == "option<grid.Routes>"
assert api["grid.path"]["returns"] == "option<list<grid.Cell>>"
assert api["lantern.routes_for"]["types"] == ["grid.Grid<T>", "lantern.GridPoint", "fn(T) -> bool"]
assert api["lantern.tile_path"]["returns"] == "option<list<lantern.Vec2>>"
assert api["music.parse"]["returns"] == "result<list<music.Step>>"
assert manual["apiFields"]["music.Step"]["keys"] == "list<int>"
assert manual["apiFields"]["pcm.Bin"] == {"real": "f64", "imaginary": "f64"}
assert api["pcm.fft"]["returns"] == "result<list<pcm.Bin>>"
assert api["raster.overlay"]["types"] == ["image", "image", "i64", "i64"]
assert api["storage.load"]["returns"] == "result<option<text>>"
assert api["system.notify"]["types"] == ["text", "text"]
assert api["lantern.draw_grid"]["types"][-1] == "fn(lantern.Frame, lantern.Tile<T>) -> result<unit>"
assert api["lantern.pick_tile"]["returns"] == "option<lantern.Tile<T>>"
assert api["lantern.grid_sprite"]["types"] == ["grid.Grid<int>"]
assert api["lantern.pixel_grid"]["returns"] == "result<grid.Grid<int>>"
assert api["lantern.grid_image"]["returns"] == "result<image>"
assert api["lantern.palette_sprite"]["types"] == ["grid.Grid<int>", "list<int>"]
assert manual["apiFields"]["lantern.Tile"]["value"] == "T"
assert manual["apiFields"]["lantern.TileMap"] == {
    "layout": "lantern.TileGrid", "board": "grid.Grid<int>", "tiles": "list<lantern.Sprite>"}
assert api["lantern.tile_map"]["types"] == [
    "lantern.Vec2", "int", "int", "list<lantern.Sprite>", "list<list<int>>"]
assert api["lantern.pick_map"]["returns"] == "option<lantern.Tile<int>>"
assert api["lantern.draw_map"]["types"] == ["lantern.Frame", "lantern.TileMap"]
assert api["history.try_edit"]["returns"] == "result<history.Timeline<T>, E>"
assert api["history.try_edit"]["types"][1] == "fn(T) -> result<T, E>"
assert api["list_first"]["returns"] == "option<T>"
assert api["set"]["returns"] == "set<T>" and api["set_from"]["types"] == ["list<T>"]
assert api["set_insert"]["returns"] == "bool" and api["set_clear"]["returns"] == "unit"
assert api["seq.map"]["types"] == ["list<T>", "fn(T) -> U"]
assert api["seq.try_fold"]["types"] == ["list<T>", "A", "fn(A, T) -> result<A, E>"]
assert api["seq.group_by"]["returns"] == "map<K, list<T>>"
assert all(e["browser"] for name, e in api.items() if name.startswith(("set_", "seq.", "tween.")))
# The interpreter supports a subset of the native option and result operations.
for module, expected in {
    "option": "and_then collect filter flatten is_none_or is_some_and map ok_or_else "
              "or_else transpose unwrap_or_else unzip zip zip_with",
    "result": "and_then collect err flatten is_err_and is_ok_and map map_err ok or_else "
              "partition transpose unwrap_or_else zip zip_with",
}.items():
    available = {name for name, item in api.items() if item["module"] == module and item["browser"]}
    assert available == {f"{module}.{name}" for name in expected.split()}, (module, available)
assert not api["option.try_map"]["browser"] and not api["result.using"]["browser"]
assert api["option.unwrap_or_else"]["types"] == ["option<T>", "fn() -> T"]
assert api["result.map_err"]["types"] == ["result<T, E>", "fn(E) -> F"]
assert api["result.map_err"]["returns"] == "result<T, F>"
assert api["seq.chunks"]["returns"] == "result<list<list<T>>>"
assert api["seq.map_indexed"]["types"] == ["list<T>", "fn(int, T) -> U"]
assert api["seq.try_filter_map_indexed"]["types"] == ["list<T>", "fn(int, T) -> result<option<U>, E>"]
assert api["seq.try_for_each"]["returns"] == "result<unit, E>"
assert api["seq.try_find_map"]["returns"] == "result<option<U>, E>"
assert api["seq.generate"]["types"] == ["int", "fn(int) -> T"]
assert api["seq.reduce"]["returns"] == "option<T>"
assert api["seq.cycle_at"]["returns"] == "option<T>"
assert api["seq.rotated"]["types"] == ["list<T>", "i64"]
assert api["seq.step_by"]["returns"] == "result<list<T>>"
assert api["seq.intersperse"]["types"] == ["list<T>", "T"]
assert api["seq.interleave"]["types"] == ["list<T>", "list<T>"]
assert api["seq.partition_point"]["types"] == ["list<T>", "fn(T) -> bool"]
assert api["seq.merge_by"]["types"] == ["list<T>", "list<T>", "fn(T) -> K"]
assert api["seq.binary_search"]["returns"] == "option<int>"
assert api["clamp"]["returns"] == "f32" and api["to_i64"]["returns"] == "option<i64>"
word_args = ["native.View", "int", "native.Buffer", "int", "C"]
assert api["native.map_words"]["types"] == [*word_args, "fn(int, C) -> R"]
assert not api["native.map_words"]["browser"] and api["native.map_words"]["returns"] == "bool"
assert api["native.combine_words"]["types"] == [*word_args, "fn(int, int, C) -> R"]
assert not api["native.combine_words"]["browser"] and api["native.combine_words"]["returns"] == "bool"
assert api["write_bytes"]["browser"] and api["write_bytes"]["types"] == ["text", "bytes"]
assert api["embed_bytes"]["browser"] and api["embed_text"]["returns"] == "text"
assert "examples/embedded/glide.c" in manual["sources"]
assert api["cli.parse"]["returns"] == "result<cli.Matches, cli.Diagnostic>"
assert api["hash.read"]["types"] == ["hash.Blake3", "io.Reader"]
assert api["hash.update"]["browser"] and not api["hash.read"]["browser"]
assert api["qr.read"]["returns"] == "result<list<text>>"
assert api["color.gradient"]["returns"] == "result<color.Gradient>"
assert api["color.mix"]["browser"] and not api["color.distinct"]["browser"]
assert api["text.fixed"]["browser"] and api["text.parse_f64"]["returns"] == "option<f64>"
assert api["text.parse_f32"]["returns"] == "option<f32>"
for name in ("text.parse_f32", "text.escape_html", "math.integer", "math.fixed64",
             "math.truncate_u64", "url.ip"):
    assert api[name]["browser"], name
assert manual["apiFields"]["url.Ip"] == {"text": "text", "version": "int", "octets": "bytes"}
assert api["fs.read_range_stamped"]["returns"] == "result<bytes>"
assert api["fs.find_stamped"]["returns"] == "result<option<int>>"
assert not api["fs.sha256_stamped"]["browser"]
for name in ("gzip.compress", "gzip.decompress", "host_metrics.memory", "host_metrics.cpu",
             "directory_reader.open", "directory_reader.next", "directory_reader.read_regular",
             "directory_reader.open_if_present", "directory_reader.next_paths",
             "host_metrics.topology", "file_metadata.inspect", "pressure_metrics.system", "pressure_metrics.current_group",
             "windows_metrics.performance",
             "local_http.listen", "local_http.next", "local_http.shutdown", "sqlite.read_snapshot"):
    item = api[name]
    assert bool(item.get("awaitRust")) == (item["module"] != "host_metrics")
    assert item["statement"] == "use sdk " + item["module"] + ";"
    assert not item["browser"] and item["platform"] == "sdk"
assert api["directory_reader.open"]["returns"] == "result<directory_reader.Reader>"
assert api["directory_reader.open_if_present"]["returns"] == "result<option<directory_reader.Reader>>"
assert api["directory_reader.next_paths"]["returns"] == "result<directory_reader.Paths>"
assert manual["apiFields"]["directory_reader.Paths"] == {
    "paths": "list<path>", "skipped": "int", "finished": "bool",
}
assert api["directory_reader.next"]["types"] == ["directory_reader.Reader", "int"]
assert api["directory_reader.next"]["returns"] == "result<directory_reader.Batch>"
assert api["directory_reader.read_regular"]["returns"] == "result<directory_reader.Sample>"
assert manual["apiFields"]["directory_reader.Batch"] == {
    "entries": "list<directory_reader.Entry>", "skipped": "int", "finished": "bool",
}
assert manual["apiFields"]["directory_reader.Entry"] == {
    "path": "path", "kind": "text", "size": "int", "age_seconds": "option<int>",
}
assert manual["apiFields"]["directory_reader.Sample"] == {"data": "bytes", "age_seconds": "option<int>"}
assert api["file_metadata.inspect"]["returns"] == "result<option<file_metadata.Entry>>"
assert api["file_metadata.inspect"]["types"] == ["path"]
assert manual["apiFields"]["file_metadata.Entry"] == {
    "kind": "text", "size": "int", "modified_at": "option<text>", "age_seconds": "option<int>",
}
assert api["clock_metrics.linux_discipline"]["returns"] == "option<clock_metrics.Discipline>"
assert api["clock_metrics.linux_discipline"]["statement"] == "use sdk clock_metrics;"
assert not api["clock_metrics.linux_discipline"].get("awaitRust")
assert not api["clock_metrics.linux_discipline"]["browser"]
assert manual["apiFields"]["clock_metrics.Discipline"] == {
    "state": "int", "status_flags": "int", "synchronized": "bool",
}
assert api["volume_metrics.local"]["awaitRust"]
assert api["volume_metrics.local"]["statement"] == "use sdk volume_metrics;"
assert api["volume_metrics.local"]["returns"] == "result<volume_metrics.Listing>"
assert manual["apiFields"]["volume_metrics.Listing"] == {
    "volumes": "list<volume_metrics.Volume>", "filtered": "bool",
}
assert manual["apiFields"]["volume_metrics.Volume"] == {"root": "path", "filesystem": "option<text>"}
assert api["pressure_metrics.system"]["returns"] == "pressure_metrics.Pressure"
assert api["pressure_metrics.current_group"]["returns"] == "option<pressure_metrics.Group>"
assert manual["apiFields"]["pressure_metrics.Pressure"] == {
    key: "option<text>" for key in ("cpu", "memory", "io")
}
assert manual["apiFields"]["pressure_metrics.Group"]["pressure"] == "pressure_metrics.Pressure"
assert manual["apiFields"]["pressure_metrics.Group"]["non_root"] == "bool"
assert api["windows_metrics.performance"]["returns"] == "option<windows_metrics.Performance>"
assert manual["apiFields"]["windows_metrics.Performance"] == {
    key: "option<f64>" for key in ("cpu_percent", "queue_length", "available_mb",
                                  "pages_per_second", "reads_per_second", "writes_per_second",
                                  "seconds_per_transfer")
}
assert manual["apiFields"]["host_metrics.Memory"]["swap_available"] == "option<int>"
assert manual["apiFields"]["host_metrics.Topology"] == {
    "model": "option<text>", "physical_cores": "option<int>", "logical_processors": "option<int>",
}
assert manual["apiFields"]["sqlite.Snapshot"]["rows"] == "list<json.Value>"
for name in ("change", "create", "apply"):
    item = api["sqlite_store." + name]
    assert item["platform"] == "sdk" and item["statement"] == "use sdk sqlite_store;"
    assert bool(item.get("awaitRust")) == (name != "change")
assert manual["apiFields"]["sqlite_store.Receipt"]["last_insert_ids"] == "list<json.Value>"
assert api["toml.get_json"]["returns"] == "result<option<text>>"
assert api["lantern.action"]["types"] == ["lantern.Input", "list<text>"]
assert api["lantern.action"]["returns"] == "result<lantern.Button>"
assert manual["apiFields"]["lantern.MoveBindings"]["right"] == "list<text>"
assert api["lantern.trigger"]["types"] == ["lantern.Input", "text", "bool", "f32", "f32"]
assert api["lantern.bound_movement"]["returns"] == "result<lantern.Vec2>"
assert api["lantern.metronome"]["returns"] == "result<lantern.BeatClock>"
assert api["lantern.advance_beats"]["types"] == ["lantern.BeatClock", "f32"]
assert api["lantern.change_scene"]["types"] == ["lantern.Scene", "text", "f32"]
assert api["lantern.move_rect"]["returns"] == "result<lantern.Motion2>"
assert manual["apiFields"]["lantern.Motion2"]["grounded"] == "bool"
assert api["lantern.axis"]["types"] == ["lantern.Button", "lantern.Button"]
assert api["lantern.Button"]["types"] == ["bool", "bool", "bool"]
assert api["lantern.first_pressed"]["returns"] == "option<text>"
for name in ["Button", "action", "axis", "control_kind", "action_prompt", "first_pressed"]:
    assert api["lantern." + name]["browser"], name
assert api["lantern.snapshot"]["returns"] == "result<image>"
assert api["lantern.snapshot"]["browser"] and api["lantern.run"]["browser"]
assert api["lantern.sketch"]["types"][-1] == "mut fn(lantern.Frame, lantern.Input) -> result<unit>"
assert api["lantern.run"]["types"][-1] == "mut fn(lantern.Frame, lantern.Input, S) -> result<option<S>>"
assert api["lantern.pixel_art"]["types"] == ["list<text>", "list<int>"]
assert api["lantern.pattern"]["types"] == ["int", "int", "fn(int, int) -> int"]
assert api["lantern.pattern"]["returns"] == "result<image>" and api["lantern.pattern"]["browser"]
assert api["lantern.shade"]["types"] == ["image", "fn(int, int, int) -> int"]
assert api["lantern.shade"]["returns"] == "result<image>" and api["lantern.shade"]["browser"]
assert manual["apiFields"]["lantern.Light"]["center"] == "lantern.Vec2"
assert api["lantern.illuminate"]["types"] == ["lantern.Frame", "int", "list<lantern.Light>"]
for effect in ("illuminate", "glow", "grade"):
    assert api["lantern." + effect]["browser"]
assert api["lantern.sheet"]["returns"] == "result<list<lantern.Sprite>>"
assert api["lantern.rotate_sprite"]["returns"] == "result<lantern.Sprite>"
assert api["lantern.draw_rotated"]["types"] == ["lantern.Frame", "lantern.Sprite", "lantern.Vec2", "f32", "text"]
assert api["sdl.memory"]["types"] == ["bytes", "text"]
assert api["sdl.memory"]["returns"] == "result<sdl.Stream>"
assert api["sdl.writer"]["returns"] == "sdl.Stream"
assert api["sdl.seek"]["types"] == ["sdl.Stream", "i64", "text"]
assert api["sdl.write_int"]["types"] == ["sdl.Stream", "text", "i64"]
assert api["sdl.write_uint"]["returns"] == "result<unit>"
assert api["sdl.read_int"]["returns"] == "result<i64>"
assert api["sdl.read_exact"]["returns"] == "result<bytes>"
assert api["sdl.contents"]["returns"] == "bytes"
assert api["sdl.rotate"]["types"] == ["image", "f32", "text"]
assert api["sdl.geometry"]["types"] == ["image", "image", "list<sdl.Vertex>", "list<int>"]
assert api["sdl.draw_lines"]["types"] == ["image", "list<sdl.Point>", "int", "text"]
assert api["sdl.draw_points"]["types"] == api["sdl.draw_lines"]["types"]
assert api["sdl.fill_rects"]["types"] == ["image", "list<sdl.Rect>", "int", "text"]
assert api["sdl.blit"]["types"] == ["image", "image", "sdl.Rect", "int", "text"]
assert api["sdl.blit_region"]["types"] == ["image", "image", "sdl.Rect", "sdl.Rect", "int", "text"]
assert api["lantern.draw_region"]["types"] == ["lantern.Frame", "lantern.Sprite", "sdl.Rect", "sdl.Rect", "int", "text"]
assert api["lantern.cell"]["returns"] == "result<sdl.Rect>"
assert api["lantern.bezier"]["returns"] == "result<lantern.Route>"
assert api["lantern.route"]["types"] == ["list<lantern.Vec2>"]
assert api["lantern.follow"]["types"] == ["lantern.Route", "f32"]
for name in ["bezier", "route", "follow", "draw_path"]:
    assert api["lantern." + name]["browser"]
assert api["sdl.point"]["returns"] == "sdl.Point" and api["sdl.rect"]["returns"] == "sdl.Rect"
assert api["lantern.draw_mesh"]["types"] == ["lantern.Frame", "lantern.Sprite", "list<sdl.Vertex>", "list<int>"]
assert api["lantern.vertex"]["returns"] == "sdl.Vertex"
for name in ["draw_mesh", "draw_quad", "vertex", "cell", "draw_cell", "draw_region", "draw_tinted"]:
    assert api["lantern." + name]["browser"]
for name in ["rotate_sprite", "draw_rotated"]:
    assert api["lantern." + name]["browser"]
assert api["lantern.animate"]["browser"] and api["image_from_pixels"]["browser"]
assert api["lantern.typeface"]["returns"] == "lantern.TextStyle"
assert api["lantern.pitch"]["returns"] == "result<f32>"
assert api["lantern.sound_info"]["returns"] == "lantern.SoundInfo"
assert api["lantern.waveform"]["returns"] == "result<list<f32>>"
assert api["lantern.sound_wav"]["returns"] == "result<bytes>"
assert api["lantern.sound_slice"]["types"] == ["lantern.Sound", "int", "int"]
assert api["lantern.play"]["returns"] == "result<lantern.Voice>"
assert api["lantern.pcm"]["types"] == ["bytes", "text", "int", "int"]
for name in ["text", "label", "measure", "measure_label", "pitch", "sound", "pcm",
             "sound_seconds", "sound_info", "sound_slice", "sound_wav", "waveform",
             "note", "melody", "play", "playing", "stop"]:
    assert api["lantern." + name]["browser"], name
assert api["sdl.roll"]["returns"] == "result<sdl.Roll>"
assert api["sdl.date"]["types"] == ["i64", "int", "int"]
assert api["sdl.utc"]["returns"] == "sdl.DateTime"
assert api["sdl.day_info"]["returns"] == "result<sdl.DayInfo>"
assert api["sdl.timestamp"]["returns"] == "result<i64>"
for name in ["date", "utc", "day_info", "timestamp", "to_filetime", "from_filetime", "ticks_ns", "ticks_ms"]:
    assert api["sdl." + name]["browser"]
assert api["sdl.gamepad_label"]["returns"] == "result<text>"
assert api["sdl.gamepad_value"]["types"] == ["text", "text", "i64"]
assert api["sdl.quantize"]["types"] == ["image", "list<int>"]
assert api["sdl.mix"]["returns"] == "result<bytes>"
assert api["sdl.pixel_spec"]["returns"] == "result<sdl.PixelSpec>"
assert api["sdl.pixel_pitch"]["types"] == ["int", "sdl.PixelSpec"]
assert api["sdl.pack_rows"]["types"] == ["bytes", "int", "int", "int", "sdl.PixelSpec"]
assert api["sdl.update_pixels"]["types"] == ["bytes", "int", "int", "sdl.PixelSpec", "sdl.Rect", "bytes", "int"]
assert api["sdl.convert_pixels"]["types"] == ["bytes", "int", "int", "sdl.PixelSpec", "sdl.PixelSpec"]
assert api["sdl.decode_pixels"]["returns"] == "result<image>"
assert api["sdl.index_spec"]["returns"] == "result<sdl.IndexSpec>"
assert api["sdl.pack_indices"]["types"] == ["bytes", "int", "int", "sdl.IndexSpec"]
assert api["sdl.unpack_indices"]["types"] == api["sdl.pack_indices"]["types"]
assert api["sdl.index_bytes"]["returns"] == "result<int>"
assert api["sdl.encode_indexed"]["types"] == ["image", "sdl.IndexSpec", "list<int>"]
assert api["sdl.indexed_image"]["returns"] == "result<image>"
assert api["lantern.rgba_sprite"]["types"] == ["int", "int", "bytes"]
assert api["lantern.rgba_sprite"]["returns"] == "result<lantern.Sprite>"
assert api["lantern.decode_sprite"]["types"] == ["bytes"]
assert api["lantern.decode_sprite"]["returns"] == "result<lantern.Sprite>"
assert api["lantern.indexed_sprite"]["types"] == ["bytes", "int", "int", "sdl.IndexSpec", "list<int>"]
assert api["lantern.indexed_sprite"]["returns"] == "result<lantern.Sprite>"
assert api["sdl.audio_spec"]["returns"] == "result<sdl.AudioSpec>"
assert api["sdl.load_wav"]["types"] == ["bytes"] and api["sdl.load_wav"]["returns"] == "result<sdl.Wave>"
assert api["sdl.save_wav"]["types"] == ["bytes", "sdl.AudioSpec"]
assert api["sdl.save_wav"]["returns"] == "result<bytes>"
assert api["sdl.convert_audio"]["types"] == ["bytes", "sdl.AudioSpec", "sdl.AudioSpec"]
assert api["sdl.audio_stream"]["returns"] == "result<sdl.AudioStream>"
assert api["sdl.push_audio"]["types"] == ["sdl.AudioStream", "bytes"]
assert api["sdl.finish_audio"]["types"] == ["sdl.AudioStream"]
assert api["sdl.remap_audio"]["types"] == ["bytes", "sdl.AudioSpec", "list<i64>"]
for name in ("push_audio", "finish_audio", "remap_audio"):
    assert api["sdl." + name]["browser"] and api["sdl." + name]["returns"] == "result<bytes>"
assert all(item["browser"] for item in api.values() if item["module"] == "sdl")
assert api["engine.transform_point"]["types"] == ["engine.Mat4", "lantern.Vec3"]
assert api["engine.rgb"]["returns"] == "engine.Color"
assert api["engine.mix"]["types"] == ["engine.Color", "engine.Color", "f32"]
assert api["engine.project"]["returns"] == "option<engine.Projected>"
assert api["engine.orthographic"]["returns"] == "option<engine.Mat4>"
assert api["engine.visible_instance"]["types"] == ["engine.Frustum", "engine.Aabb", "engine.Mat4"]
assert api["engine.label"]["types"] == ["engine.Canvas", "i64", "i64", "i64", "text", "engine.Color"]
assert api["engine.measure"]["returns"] == "engine.TextSize"
assert not api["engine.transform_point"]["browser"] and api["lantern.cross"]["browser"]
for name, item in api.items():
    assert len(item["types"]) == len(item["args"]) and item["returns"], name
    assert all("::" not in value for value in [*item["types"], item["returns"]]), item
for module in manual["modules"]:
    assert any(e["module"] == module for e in manual["api"]), module
assert base64.b64decode(assignment("compiler")) == (BUILD / "rustv-frontend.wasm").read_bytes()
assert assignment("worker") == (BUILD / "worker.cjs").read_text()
player = assignment("player")
assert player.count("@@PROGRAM@@") == player.count("@@OPTIONS@@") == 1
assert "lantern_engine" not in player and "lantern-web-src" not in player
assert "connect-src 'none'" in player and "RustV · Playground" in player
assert all("private" not in key.split("/") for key in manual["sources"])
with zipfile.ZipFile(BUILD / "rustv-docs.zip") as archive:
    assert archive.testzip() is None and "index.html" in archive.namelist()
    manifest = json.loads(archive.read("compiled/playground.json"))
    assert manifest["version"] == (ROOT / "VERSION").read_text().strip()
    assert manifest["calls"] == sorted(name for name, item in api.items() if "." in name and item["browser"])
    assert {"editing.Motion", "lantern.DayPhase"} <= set(manifest["enums"])
    assert manifest["nativeCore"] == sorted(name for name, item in api.items() if "." not in name and not item["browser"])
    assert not api["lantern.line_layout"]["browser"]
    notices = archive.read("compiled/third-party.txt")
    assert b"blake3 1.8.9" in notices and b"qrcode 0.14.1" in notices
    assert b"pastel 0.12.0" in notices
    assert b"RustV-SDL" in notices and (ROOT / "stdlib/sdl/LICENSE.txt").read_bytes() in notices
    assert (ROOT / "stdlib/sdl/LICENSE.rotate.txt").read_bytes() in notices
    assert (ROOT / "stdlib/sdl/LICENSE.yuv2rgb.txt").read_bytes() in notices
    assert b"Noto Sans Mono" in notices and b"SIL OPEN FONT LICENSE Version 1.1" in notices
    assert str(ROOT).encode() not in notices and b"lantern_engine" not in notices
    assert not any("lantern-engine" in part or part.endswith(".rlib") for part in archive.namelist())

cases = list(manual["lessons"])
midnight = next(item for item in cases if item["id"] == "midnight")
cases.append({"id": "end-of-february", "source": midnight["source"].replace("frames = 96000", "frames = 48000"),
              "output": midnight["goal"]})
reef = next(item for item in cases if item["id"] == "reef")
cases.append({"id": "reef-locked", "source": reef["source"].replace('"nv21"', '"nv12"'),
              "output": reef["goal"], "visual": True})

ferry = next(item for item in cases if item["id"] == "ferry")
bundle = next(topic for topic in manual["apiGuides"]["core"]["topics"] if "embed_bytes" in topic["calls"])
cases.append({"id": "api-embedded-files", "source": bundle["source"],
              "files": ferry["files"], "output": bundle["output"]})
# Exercise the exact programs printed in the guides, including the promised output.
guide_outputs = {
    "guide-save-slot": "52560300fd01f4\n-3\n500\n",
    "guide-wave-file": "pcm / u8\n3 frames\n",
    "guide-sound-trim": "64 columns\n11025 frames\n",
    "guide-rgba-pair": "",
    "guide-utc-filetime": "0\n116444736000000000\n999999999\n3\n",
    "guide-bmp": "424d\nfbc241ff17899900\n",
    "guide-padded": "6\nff000000ff000000ffffc344\n",
    "guide-video-order": "7\n",
    "guide-loom-checks": "clear\n",
    "guide-edit-element": "0102\n0105\n3\n",
    "guide-indexed-row": "1b40e480\n128\n",
    "guide-two-gems": "16\n",
    "guide-filter-cells": "3 nearby, 2 even, 4 total\n",
    "guide-sample": "readings=3\n",
    "guide-block-values": "Scores 4 and 15\n",
    "guide-move-vector": "Moved from 12 to 22 at height 8\n",
    "guide-tiles-wide": "Moss · 160 px · #182D40\n",
    "guide-escaped-text": "雪!\n",
    "guide-score-label": "Sky 4/8 · 50%\n",
    "guide-scoreboard": "Pip   | 0007 | 3.12s | #006BAC\n",
    "guide-callbacks": "Seat 1 scored 8\nSeat 2 scored 10\nTotal 18\n",
    "guide-callback-block": "Table 1 scored 12\nTable 4 scored 10\n",
    "guide-callback-types": "3 open seats\n",
    "guide-mutable-callbacks": "3, 7 after 4 calls\n",
    "guide-generic-functions": "Mai wins with 9\nLongest word is rainbow\nRain count 2\n",
    "guide-typed-patterns": "Quarry leads north\n",
    "guide-combine-bounds": "Score: 11\nTeam: Blue Birds\n",
    "guide-keep-a-match": "Opened with 3 across 3 games\nBonus for 3\nBonus for 5\n",
    "guide-generic-data": "Pip earned 8\nRae earned a comet\n",
    "guide-greeting": "STAR FERRY\n",
    "guide-signed": "4\n",
    "guide-set-iteration": "added\n0 air\n1 sea\n2 sky\nsea, sky\n",
    "guide-vacant": "Reserved for Mira\n",
    "guide-grid": "pine\n",
    "guide-record-base": "rain 3 2\n",
    "guide-loop-fields": "0 rain 3\n1 snow 1\n",
    "guide-for-let": "Seat 1 for Pip\nSeat 3 for Rae\n",
    "guide-list-spread": "C4 E4 G4 . | G4 E4 C4 ~\n",
    "guide-collect-beats": "1 3 5 7\n1=C4 3=E4 4=G4\nC5\n",
    "guide-list-patterns": "Ivy opens, 3 in the choir, Rey closes\nDuet by Ivy and Jo\nDuet by Kit and Mo\n",
    "guide-seat-choice": "Seat 4\nPlease choose a seat from 1 to 12\n",
    "guide-signed-domain": "negative\nzero\npositive\n",
    "guide-guard-retry": "7\n",
    "guide-players": "Players 2\nPlayers 4\nExpected a player count, got four\n",
    "guide-sequence-fold": "22\n",
    "guide-station-log": (
        "row 1 | lake | 2\nrow 4 | pine | 1\nrow 5 | lake | 1\nelapsed minutes | 4, 6, 11\n"
    ),
    "guide-count-argument": "many\n",
    "guide-greet": "Hello Sam\nHello Sam\n",
    "guide-read-csv": "Lima, PE\n",
    "guide-chime": "",
    "guide-wind-chimes": "",
    "guide-embedded-boat": "STAR FERRY\n28\n",
    "guide-sdl-sprite": "32\n",
    "guide-split-trigger": "Cross\n32767\n0\n",
    "guide-sdl-dice": "1\n5\n1\n",
    "guide-audio-blocks": "0\n2\n14\n",
    "guide-convert": "16\n",
    "guide-bearing": "30\n10\n8\n9\n",
    "guide-sdl-turn": "1\n3\n",
    "guide-turn-arrows": "25.0\n",
    "guide-tea-timer": "",
    "guide-touch-paint": "",
    "guide-paint-face": "255\n0\n",
    "guide-light-stamp": "128\n0\n",
    "guide-scan": "16\n255\n",
    "guide-two-rows": "255\n128\n",
    "guide-jewels": "",
    "guide-cable": "",
    "guide-pennant": "144\n",
    "guide-rocking-star": "",
    "guide-star-brush": "",
    "guide-claws": "",
    "guide-tap-counter": "",
    "guide-tile-paint": "",
    "guide-koi": "",
}
ids = {item["id"] for item in manual["guideExamples"]}
assert ids == guide_outputs.keys(), (ids - guide_outputs.keys(), guide_outputs.keys() - ids)
for item in manual["guideExamples"]:
    assert item.get("output", "") == guide_outputs[item["id"]], item["id"]
    cases.append({**item, "output": item.get("output", "")})

# Each exercise should be solvable by making just the suggested edit.
for key, before, after in [
    ("guest", '["Fern"]', '["Fern", "Sol"]'),
    ("ordered-sets", '["pine", "lake", "pine"]', '["pine", "lake", "pine", "hill"]'),
    ("readings", "some(101)", "some(100)"),
    ("station-report", 'Reading("hill", none())', 'Reading("hill", some(70))'),
    ("podium", "|r| r.score", "|r| r.score + 2"),
]:
    lesson = next(item for item in manual["lessons"] if item["id"] == key)
    assert lesson["source"].count(before) == 1
    cases.append({"id": key + "-solution", "source": lesson["source"].replace(before, after),
                  "output": lesson["goal"]})

extra = [
    ("text-sum", (ROOT / "tests/text_sum.rv").read_text()),
    *((name, (ROOT / f"tests/{name}.rv").read_text())
      for name in ["aliases", "import_paths", "callbacks", "commas", "tween", "seeded", "interpolation", "grid", "indexed_writes", "literals", "nested_patterns", "seq", "sets", "ordered_keys", "updates",
                   "options", "outcomes", "sorting", "iteration", "rectangles", "camera", "text_edit", "utf8_ranges", "constants",
                   "generic_functions", "generic_records", "history", "collections", "music", "spectrum", "filters", "storage", "list_patterns", "list_spread", "comprehensions",
                   "let_chains", "filter_loops", "qualified_updates", "block_values", "rhythm",
                   "byte_search", "byte_runs", "byte_segments", "text_segments", "integer_fields", "ordered_search", "sparks",
                   "scene_motion", "animation", "platformer"]),
    ("portable-sdl", (ROOT / "tests/sdl.rv").read_text()),
    ("sdl-streams", (ROOT / "tests/sdl_streams.rv").read_text()),
    ("sdl-clock", (ROOT / "tests/sdl_time.rv").read_text()),
    ("indexed-writes", (ROOT / "tests/index_writes.rv").read_text()),
    ("empty-payloads", (ROOT / "tests/empty_payloads.rv").read_text()),
    ("pattern-order", (ROOT / "tests/lantern_pattern.rv").read_text()),
    ("signature-calls", (ROOT / "tests/signature_calls.rv").read_text()),
    ("conditional-values", r"""
fn main() -> result<unit> {
    let mut pending = map<text,int>();
    put(pending, "a", 8);
    let n = if true { ok(5) }
        else if let some(value) = map_take(pending, "a") { ok(value) }
        else { err("missing") }?;
    print(int_text(n));
    let value = "a";
    let m = if let some(value) = map_get(pending, "b") { value }
        else if let some(value) = map_take(pending, value) { value }
        else { 11 } + 1;
    print(int_text(m));
    print(value);
    return ok(());
}
"""),
    ("color-conversion", r"""
use std color;
use std text;
use std math;

fn main() -> result<unit> {
    let value = color.parse("#143F85")?;
    let mask = color.from_rgba(0x998877c0);
    if value != color.rgb(20, 63, 133) { return err("color identity"); }
    print(int_text(color.packed_rgba(mask)));
    for space in ["rgb", "rgb-float", "hsl", "hsv", "lab", "lch", "oklab", "oklch", "xyz", "lms"] {
        let c = color.components(value, space)?;
        print(color.hex(color.make(space, c.first, c.second, c.third, c.alpha)?));
    }
    print(color.format(color.grayscale(value), "hsl", true)?);
    print(color.format(color.simulate(value, "deuter")?, "lab", false)?);
    let base = color.from_rgb(0x736772);
    let decimal = option_ok_or(text.parse_f64("1.25e-1"), "fraction")?;
    print(text.fixed(decimal, 2)?);
    print(text.fixed(-0.0f64, 2)?);
    print(text.fixed(math.pow64(2.0f64, 5.0f64), 3)?);
    for item in [color.saturate(base, decimal), color.desaturate(base, decimal),
        color.lighten(base, decimal), color.darken(base, decimal), color.rotate(base, 128.0f64),
        color.complement(base), color.gray(0.45f64), color.composite(value, mask),
        color.mix(value, mask, decimal, "oklab")?] {
        print(color.hex(item));
    }
    print(text.fixed(color.luminance(value), 4)?);
    print(text.fixed(color.brightness(value), 4)?);
    print(text.fixed(color.distance(value, base, "CIEDE2000")?, 4)?);
    print(color.paint("swatch", some(value), none(), "24bit", true, false, true)?);
    print(int_text(color.ansi_index(value)));
    print(color.ansi(value, false));
    print(int_text(list_len(color.named())));
    for named in color.nearest(value, 3) {
        print(text_join([named.name, color.hex(named.value)], " "));
    }
    if let ok(ignored) = color.gradient([base], "hsl") { return err("short gradient"); }
    if let ok(ignored) = color.make("bad", 0.0f64, 0.0f64, 0.0f64, 1.0f64) { return err("space"); }
    if text.parse_f64("NaN") != none() { return err("NaN"); }
    return ok(());
}
"""),
    ("cli-aliases", r"""
use std cli;
fn main() -> result<unit> {
    let arg = cli.positional("color", "COLOR", "Color");
    let select = cli.hide_choices(cli.hide_default(cli.default_value(cli.choices(arg, ["red", "blue"]), "red")));
    let child = cli.command_alias(cli.command("color", "", "Choose", [select]), "colour");
    let spec = cli.alphabetical(cli.command("paint", "", "Colors", list<cli.Argument>()));
    let app = cli.subcommand(spec, cli.long_about(child, "Choose a paint color"));
    let ok(options) = cli.parse(app, [path("colour")]) else { return err("alias"); };
    let args = option_ok_or(cli.child(options, "color"), "child")?;
    print(option_ok_or(cli.get(args, "color"), "argument")?);
    let err(issue) = cli.parse(app, [path("color"), path("--help")]) else { return err("help"); };
    print(issue.message);
    return ok(());
}
"""),
    ("alternatives", (ROOT / "tests/alternatives.rv").read_text()),
    ("signed", (ROOT / "tests/signed.rv").read_text()),
    ("geometry", (ROOT / "tests/geometry.rv").read_text()),
    ("data", (ROOT / "tests/data.rv").read_text()),
    ("json-ordered", r"""
use std json;
json struct Row(text z, option<int> a, f32 ratio, f64 total);
json sparse struct Group(text title, list<Row> rows, option<text> note, option<int> n);
fn main() -> result<unit> {
    let rows = [Row("a\n🦀", none(), 0.2, 4.50f64), Row("b", some(~0), -1.0, 3.7f64)];
    let record = Group("group", rows, none(), some(0));
    print(json.encode_record(record)?);
    print(json.encode_record_pretty(record)?);
    print(json.encode_pretty(record)?);
    print(json.encode(json.value(record)?));
    return ok(());
}
"""),
    ("uuid-time", r"""
use std encoding;
use std uuid;
fn main() -> result<unit> {
    let value = uuid.namespace("DNS")?;
    print(uuid.variant(value));
    print(int_text(uuid.version(value)));
    print(option_unwrap_or(uuid.version_name(value), "unknown"));
    print(encoding.hex(option_ok_or(uuid.node(value), "missing node")?));
    let some(stamp) = uuid.timestamp(value) else { return err("missing time"); };
    print(int_text(stamp.seconds));
    print(int_text(stamp.nanos));
    print(int_text(option_unwrap_or(uuid.unix_ms(value), 0)));
    let old = uuid.v3(value, b"example.com");
    print(uuid.urn(uuid.from_bytes(uuid.bytes(old))?));
    print(uuid.braced(uuid.max()));
    print(uuid.simple(uuid.nil()));
    return ok(());
}
"""),
    ("cli-alias", r"""
use std cli;
fn main() -> result<unit> {
    let arg = cli.choices(cli.value("mode", "m", "NAME", "Mode"), ["red", "blue"]);
    let primary = cli.choice_alias(arg, "red", "r");
    let child = cli.command("paint", "", "Draw", [cli.ignore_case(primary)]);
    let spec = cli.subcommand(cli.command("test", "", "", list<cli.Argument>()), child);
    let ok(flags) = cli.parse(spec, [path("paint"), path("-mR")]) else { return err("parse"); };
    let values = option_ok_or(cli.child(flags, "paint"), "missing child")?;
    print(option_unwrap_or(cli.get(values, "mode"), "default"));
    let err(help) = cli.parse(spec, [path("paint"), path("--help")]) else { return err("help"); };
    print(help.message);
    return ok(());
}
"""),
    ("digests", r"""
use std encoding;
use std hash;
fn main() -> result<unit> {
    let value = encoding.bytes("café");
    let secret = encoding.decode64(encoding.base64(value))?;
    print(encoding.sha1(secret));
    print(encoding.sha256(secret));
    let base = hash.update(hash.derive_key("RustV testing 2026"), secret);
    let keyed = hash.keyed(hash.digest(base))?;
    print(encoding.hex(hash.output(hash.update(keyed, value), 60, 16)?));
    if hash.equal(secret, value) { print("same"); }
    if let err(problem) = hash.keyed(b"bad") { print(problem); }
    return ok(());
}
"""),
    ("captures-and-positions", r"""
use std regex;
fn main() -> result<unit> {
    let pattern = regex.compile("([0-9]+)(x)?")?;
    let line = "雪 22, 345x";
    let groups = option_ok_or(regex.captures(pattern, line), "not found")?;
    for word in groups { print(option_unwrap_or(word, "-")); }
    for found in regex.find_all(pattern, line) {
        print(text_join([found.text, int_text(found.start), int_text(found.end)], " "));
    }
    print(regex.escape("a.*"));
    return ok(());
}
"""),
    ("qr-transforms", r"""
use std qr;
use std raster;
use std encoding;
fn main() -> result<unit> {
    let code = qr.encode(hex"0041ff", "Q")?;
    let image1 = qr.image(code, 4, 5, false)?;
    let flipped = raster.flip(image1, true)?;
    let rotated = raster.rotate(raster.flip(flipped, true)?, 90)?;
    let invert = raster.invert(raster.invert(rotated)?)?;
    for format in ["png", "qoi", "bmp"] {
        let again = raster.decode_as(raster.encode(invert, format)?, format)?;
        print(int_text(image_height(again)));
        for item in qr.read_bytes(again)? { print(encoding.hex(item)); }
    }
    print(int_text(image_pixel(raster.crop(rotated, 0, 0, 2, 1)?, 1, 0)));
    return ok(());
}
"""),
    ("recursion", """
fn factorial(int n) -> int {
    if n == 0 { return 1; }
    return n * factorial(n - 1);
}
fn main() { print(int_text(factorial(10))); }
"""),
    ("enum", """
enum Work { Done, Step { int done, int left }, Error(text), }
fn show(Work job) -> text {
    match job {
        Work::Step::{done: count, left: _} { return int_text(count); }
        Work::Done { return "done"; }
        Work::Error(reason) { return reason; }
    }
}
fn main() { print(show(Work::Step::{left: 1, done: 3})); print(show(Work::Done)); }
"""),
    ("utf8", """
use std text;
fn main() {
    let s = "🦀 café";
    print(s[5..]);
    print(s[..4]);
    print(int_text(option_unwrap_or(text.find(s, "é"), 0)));
    for i, ch in s { print(text_join([int_text(i), ch], "=")); }
}
"""),
    ("snapshots", """
struct Pair(list<int> data);
fn main() {
    let mut p = Pair([1, 2, 3]);
    let snapshot = p;
    push(p.data, 5);
    let some(before) = list_replace(p.data, 0, 9) else { return; };
    print(int_text(before));
    while let some(n) = list_pop(p.data) { print(int_text(n)); }
    for n in snapshot.data { print(int_text(n)); }
}
"""),
    ("map", """
fn main() {
    let mut m = map<text,int>();
    put(m, "é", 2);
    put(m, "cat", 1);
    let old = m;
    for k, v in m { map_take(m, k); print(text_join([k, int_text(v)], "=")); }
    print(int_text(map_len(m)));
    print(int_text(map_len(old)));
}
"""),
    ("inclusive", """
fn main() {
    for n in 18446744073709551614..=18446744073709551615 { print(int_text(n)); }
    for n in 5..1 { print("unexpected"); }
    for n in 0..9 { if n == 3 { break; } if n == 1 { continue; } print(int_text(n)); }
}
"""),
    ("failure", 'fn main() -> result<int> { return err("expected failure"); }'),
    ("status-overflow", 'fn main() -> int { return 256; }'),
    ("lazy", """
fn side() -> bool { print("unexpected"); return true; }
fn main() { if true || side() { print("ok"); } if false && side() { print("wrong"); } }
"""),
    ("numeric", """
use std math;
use std text;
fn main() -> result<unit> {
    if math.checked_mul(~0, 2) == none() && math.checked_add(~0, 1) == none() &&
        math.checked_sub(1, 2) == none() && math.floor_int(1.125f64) == some(1) {
        print(text.radix(~0, 36, 10, true)?);
    }
    if math.pi() / 2.0 == math.atan2(1.0, 0.0) {
        print(f32_text(math.sin(0.0) + math.cos(0.0)));
    }
    if let err(reason) = text.radix(2, 99, 0, false) { print(reason); }
    return ok(());
}
"""),
    ("separators", """
fn main() {
    match 0xFF_FF { 65_535 { print("same"); } _ { print("different"); } }
    for n in 1_000..1_002 { print(int_text(n + 0b10_01 + 0o1_0)); }
    if 1_234.5_6f64 == 1234.56f64 { print(f32_text(0.0_1)); }
}
"""),
    ("bits", """
fn main() {
    let pairs: list<list<int>> = [[1, 3]];
    print(int_text(~0 >> 60));
    print(int_text(~0 << 63));
    print(int_text(1 << 18446744073709551615));
    print(int_text(0x80 | pairs[0][1] ^ 1 & 1 << 1 + 2));
    if 0x8f & 0x0f == 15 && 5 >> 65 == 2 { print("match"); }
}
"""),
    ("bytes", """
use std encoding;
fn main() {
    let data = hex"0041ff";
    print(encoding.hex(data[1..]));
    for index, byte in data { print(int_text(index + byte)); }
}
"""),
]
cases.extend({"id": label, "source": source} for label, source in extra)
for name in ["drawing", "shapes", "lantern_menu", "tiles", "sprites", "labels", "textured_mesh", "tinted", "paths", "burst", "lighting"]:
    cases.append({"id": name, "visual": True, "source": (ROOT / f"tests/{name}.rv").read_text()})
# One process renders every lesson, including the full input recordings.
# Reserve wall time for every launch as well as each replay. Each program
# still has its own instruction, frame and allocation budgets in the worker.
recorded = sum(frame.get("ticks", 1)
               for case in cases if case.get("exampleReplay")
               for frame in json.loads(case["exampleReplay"])["frames"])
worker = subprocess.run(["node", ROOT / "tests/docs_worker.cjs"], input=json.dumps(cases),
                        check=True, text=True, stdout=subprocess.PIPE, timeout=90 + len(cases) + recorded // 10)
outputs = json.loads(worker.stdout)
assert len(cases) == len(outputs)


matched = 0
with tempfile.TemporaryDirectory() as temp:
    work = Path(temp)
    for case, output in zip(cases, outputs):
        source, module, program = work / "main.rv", work / "program.rs", work / "program"
        text = case["source"]
        if "output" in case:
            assert output["stdout"] == case["output"] and output["status"] == 0, (case["id"], output)
        driver = DRIVER
        if case.get("visual"):
            assert output.get("previews"), case["id"]
        if case.get("visual") or any(api[call]["platform"] == "engine" for call in case.get("uses", [])):
            if not ENGINE.exists():
                print(f"Browser-only check for {case['id']}. Build compiler-lantern to compare native results.")
                continue
            driver = ENGINE
        source.write_text(text)
        browser_module = output["rust"]
        for name, data in case.get("files", []):
            relative = base64.b64decode(name).decode()
            asset = work / relative
            assert asset.resolve().is_relative_to(work)
            asset.parent.mkdir(parents=True, exist_ok=True)
            contents = base64.b64decode(data)
            asset.write_bytes(contents)
            # The browser names project files, while emit-module inlines their bytes.
            include = f'include_bytes!({json.dumps(relative, ensure_ascii=False)})'
            if include in browser_module:
                literal = 'b"' + ''.join(f'\\x{b:02x}' for b in contents) + '"'
                browser_module = browser_module.replace(include, literal)
        subprocess.run([driver, "emit-module", source, "-o", module], check=True)
        assert browser_module == module.read_text(), case["id"]
        subprocess.run([driver, "build", source, "-o", program], check=True, timeout=60)
        if case.get("visual"):
            # Run the published source unchanged for both games and stills.
            for shot in output["previews"]:
                image = work / "preview.png"
                env = dict(os.environ, RUSTV_LANTERN_PREVIEW_FRAME=str(shot["index"]),
                           RUSTV_LANTERN_PREVIEW_FILE=str(image), SDL_VIDEO_DRIVER="unavailable",
                           SDL_AUDIO_DRIVER="unavailable")
                env.pop("RUSTV_LANTERN_REPLAY", None)
                if "replay" in shot:
                    tape = work / "replay.json"
                    tape.write_text(shot["replay"])
                    env["RUSTV_LANTERN_REPLAY"] = str(tape)
                result = subprocess.run([program, *case.get("args", [])], env=env, cwd=work,
                                        input=case.get("stdin", "").encode(),
                                        capture_output=True, check=True, timeout=15)
                assert result.stdout == shot.get("stdout", output["stdout"]).encode() and not result.stderr, result
                try:
                    pixels = rgba(image.read_bytes(), shot["width"], shot["height"])
                except AssertionError as error:
                    raise AssertionError((case["id"], shot["index"], shot["width"], shot["height"])) from error
                expected = base64.b64decode(shot["rgba"])
                assert pixels == expected, (case["id"], shot["index"],
                                             sum(a != b for a, b in zip(pixels, expected, strict=True)))
                image.unlink()
            matched += 1
            continue
        run = subprocess.run([program, *case.get("args", [])], cwd=work, input=case.get("stdin", "").encode(),
                             env=dict(os.environ, RUSTV_STORAGE_DIR=str(work / "saves")),
                             capture_output=True, timeout=12)
        expected = output["stdout"].encode()
        assert run.stdout == expected and run.stderr.decode() == output["stderr"] and run.returncode == output["status"], (
            case["id"], run.stdout[:100], expected[:100], run.stderr[:100], run.returncode)
        matched += 1
print(f"Browser programs passed {len(outputs)} cases, including {matched} native comparisons")
