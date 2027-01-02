"use strict";
const path = require("node:path");
const fs = require("node:fs");
const assert = require("node:assert/strict");
const build = path.join(__dirname, "../../build");
const {execute, createRunner, CanvasFrame} = require(path.join(build, "worker.cjs"));
const bytes = fs.readFileSync(path.join(build, "rustv-frontend.wasm"));
const binary = new WebAssembly.Module(bytes);
assert.deepEqual(WebAssembly.Module.imports(binary), []);
assert.equal(execute({binary: bytes, source: 'fn main() { print("ok"); }', args: [], stdin: ""}).stdout, "ok\n");

const run = (source, args = [], stdin = "") => execute({binary, source, args, stdin});
{
    // The shared scanner calls a mutable consumer for each source token.
    const scan = run(`use std source;
fn main() -> result<unit> {
    let tokens = source.tokenize("let x = 42; // 雪\\n x")?;
    let last = tokens[5];
    print(int_text(list_len(tokens)));
    print(last.word);
    print(int_text(last.start));
    print(int_text(last.line));
    print(int_text(last.column));
    ok(())
}`);
    assert.equal(scan.stdout, "6\nx\n20\n2\n2\n", scan.error || scan.stderr);
}
{
    // Exercise the same RustV channel reader on the Wasm worker and the SDK.
    const pixels = run(`use std encoding;
use std raster;
fn main() -> result<unit> {
    let sheet = image_from_pixels(2, 2, [0x01020304, 0x112233ff, 0x80ff0000, 0xfedcba98])?;
    let tile = raster.crop(sheet, 1, 0, 1, 2)?;
    print(encoding.hex(image_bytes(tile)));
    let again = image_rgba(2, 2, image_bytes(sheet))?;
    print(int_text(image_pixel(again, 0, 0)));
    print(int_text(image_pixel(again, 1, 1)));
    return ok(());
}`);
    assert.equal(pixels.stdout, "112233fffedcba98\n16909060\n4275878552\n", pixels.error || pixels.stderr);
}
{
    const sharpen = run(`use std encoding;
use std raster;
fn main() -> result<unit> {
    let cross = hex"0000000105030502000000030000000401036905000000060000000700000b0800000009";
    print(encoding.hex(raster.replicate_rgba(cross, 3, 3, 1, 0.5)?));
    if !is_err(raster.replicate_rgba(cross, 3, 3, 1, -0.1)) {
        return err("invalid strength accepted");
    }
    ok(())
}`);
    assert.equal(sharpen.status, 0, sharpen.error || sharpen.stderr);
    assert.equal(sharpen.stdout, "000000010503050200000003000000040108ff05000000060000000700000b0800000009\n");
}
{
    // Exercise the build-time entry point with the same parser and binary
    // that package Arduino and UEFI. Limits count UTF-8 bytes, not characters.
    const parser = fs.readFileSync(path.join(build, "../playground/parser.js"), "utf8");
    const compile = require("node:vm").runInThisContext("(() => {\n" + parser + "\nreturn frontend; })()");
    const body = "//雪\nfn extra() -> int { 42 }";
    const sized = n => body + " ".repeat(n - Buffer.byteLength(body));
    const result = compile(binary, sized(131072), [], true);
    assert.equal(result.tokens.find(t => t.word === "extra").line, 2);
    assert.throws(() => compile(binary, sized(131072) + " ", [], true), /128 KiB/);
    assert.throws(() => compile(binary, body, [["bad.rv", new Uint8Array()]], true), /project files/);
    assert.throws(() => compile(binary, sized(32769)), /32 KiB/);
    assert.match(execute({binary, source: sized(32769), assets: [], library: true, args: [], stdin: ""}).error, /32 KiB/);
    const main = "fn main() {}";
    assert.equal(run(main.padEnd(32768)).error, undefined);
}
{
    const cast = run(`use std math;
        fn main() -> result<unit> {
            let a = bit_cast::<f32>(0x7f800001u32);
            let b = bit_cast::<f64>(0xfff0000000000001);
            if bit_cast::<u32>(a) != 0x7f800001u32 || bit_cast::<int>(b) != 0xfff0000000000001 ||
               math.bits(a) != 0x7f800001 || math.bits64(b) != 0xfff0000000000001 ||
               math.bits(math.from_bits(0x7f800123)) != 0x7f800123 ||
               math.bits64(math.from_bits64(0x7ff0000000000003)) != 0x7ff0000000000003 {
                return err("NaN payload");
            }
            if a == a || a <= a || a >= a || b == b || f32_text(a) != "NaN" ||
               !math.is_nan(a + 1.0) || math.saturating_int(a) != 0 {
                return err("NaN arithmetic");
            }
            if bit_cast::<int>(-0.0f64) != 1<<63 || bit_cast::<u32>(-0.0) != 0x80000000u32 ||
               bit_cast::<i8>(255u8) != -1i8 || bit_cast::<i16>(0x8000u16) != -32768i16 ||
               bit_cast::<int>(-1i64) != 0xffffffffffffffff {
                return err("sign");
            }
            print("bit casts");
            ok(())
        }`);
    assert.equal(cast.stdout, "bit casts\n", JSON.stringify(cast));
    for (const [expr, issue] of [["bit_cast::<int>(0.0)", "equal widths"],
             ["bit_cast::<bool>(0u8)", "concrete integer or float"],
             ["bit_cast::<int>(false)", "known width"]]) {
        const bad = run("fn main() { let x = " + expr + "; }");
        assert.ok(JSON.stringify(bad).includes(issue), JSON.stringify(bad));
    }
}
{
    const checked = run(`use std tracing;
        fn main() -> result<unit> {
            let rules = tracing.filter("off,api=info")?;
            let fields = map<text, text>();
            let root = tracing.span(1, none(), "api", "INFO", "load", 3, fields)?;
            if let some(opening) = tracing.open(rules, root) { print(opening); }
            let changed = tracing.record(root, "key", "a\\n雪\\0");
            if let some(ending) = tracing.close(rules, changed, 7)? { print(ending); }
            if tracing.enabled(rules, "other", "warn") { return err("filter"); }
            return ok(());
        }`);
    assert.equal(checked.status, 0, checked.error || checked.stderr);
    const lines = checked.stdout.trim().split("\n").map(s => JSON.parse(s));
    assert.equal(lines.length, 2);
    assert.deepEqual(lines[0].fields, {});
    assert.equal(lines[1].fields.key, "a\n雪\0");
    assert.equal(lines[1].duration, 4);
}
{
    const checked = run(`use std url;
        fn main() -> result<unit> {
            let net = option_ok_or(url.network("2001:db8::3/126"), "network")?;
            let sub = option_ok_or(url.network("2001:db8::2/127"), "subnet")?;
            let v4 = option_ok_or(url.network("192.0.2.5/24"), "IPv4")?;
            if net.prefix != 126 || net.address.text != "2001:db8::3" ||
               net.first.text != "2001:db8::" || net.last.octets[15] != 3 ||
               !url.contains_ip(net, sub.first) || url.contains_ip(v4, net.last) ||
               !url.contains_network(net, sub) || url.contains_network(sub, net) ||
               is_some(url.network("192.0.2.1/33")) { return err("membership"); }
            print(v4.first.text);
            print(v4.last.text);
            return ok(());
        }`);
    assert.equal(checked.status, 0, checked.error || checked.stderr);
    assert.equal(checked.stdout, "192.0.2.0\n192.0.2.255\n");
}
{
    const checked = run(`use std encoding;
        use std uuid;
        fn main() -> result<unit> {
            let space = uuid.namespace("Dns")?;
            if uuid.hyphenated(uuid.v3(space, b"example.com")) != "9073926b-929f-31c2-abc9-fad77ae3e8eb" ||
                uuid.simple(uuid.v5(space, b"example.com")) != "cfbff0d193755685968c48ce8b15ae17" {
                return err("UUID name mismatch");
            }
            let epoch = uuid.parse("{13814000-1dd2-11b2-8000-010203040506}")?;
            if uuid.unix_ms(epoch) != some(0) { return err("UUID time mismatch"); }
            let data = encoding.unhex("Ab00FF")?;
            if encoding.sha1(b"abc") != "a9993e364706816aba3e25717850c26c9cd0d89d" {
                return err("SHA-1 digest mismatch");
            }
            if encoding.sha256(b"abc") != "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" {
                return err("SHA-256 digest mismatch");
            }
            print(encoding.hex(data));
            print(encoding.hex_upper(data));
            print(encoding.hex_int(~0));
            print(encoding.base64(data));
            print(encoding.hex(encoding.decode64("qwD/")?));
            if is_ok(encoding.decode64("AB==")) { return err("invalid padding bits accepted"); }
            if is_ok(encoding.unhex("é")) { return err("invalid digit accepted"); }
            ok(())
        }`);
    assert.equal(checked.stdout, "ab00ff\nAB00FF\nffffffffffffffff\nqwD/\nab00ff\n", checked.error || checked.stderr);
}
{
    const checked = run(fs.readFileSync(path.join(__dirname, "../programs/text/byte_search.rv"), "utf8"));
    assert.equal(checked.status, 0, checked.error || checked.stderr);
}
{
    const checked = run(fs.readFileSync(path.join(__dirname, "../programs/formats/compression_buffers.rv"), "utf8"));
    assert.equal(checked.status, 0, checked.error || checked.stderr);
    const raw = run('use std compression; fn main() { let value = compression.inflate(hex"0300",131073); print(f"{is_err(value)}"); }');
    assert.equal(raw.stdout, "true\n", raw.error || raw.stderr);
    const large = run('use std compression; fn main() { let value = compression.unsnappy(hex"00",131073); print(f"{is_err(value)}"); }');
    assert.equal(large.stdout, "true\n", large.error || large.stderr);
}
{
    const checked = run(fs.readFileSync(path.join(__dirname, "../programs/formats/csv_tabs.rv"), "utf8"));
    assert.equal(checked.status, 0, checked.error || checked.stderr);
    const tooMany = run(`use std csv;
        use std text;
        use std encoding;
        fn main() -> result<unit> {
            let input = "x" + text.repeat(",x", 16384);
            let mut format = csv.dialect();
            format.headers = false;
            let err(a) = csv.parse(input) else { return err("text limit"); };
            let err(b) = csv.decode_rows(encoding.bytes(input), format) else { return err("byte limit"); };
            if a != b { return err(b); }
            print(a);
            ok(())
        }`);
    assert.equal(tooMany.stdout, "CSV input exceeds the playground limit\n", tooMany.error || tooMany.stderr);
    const wide = run(`use std csv;
        use std text;
        use std encoding;
        fn main() -> result<unit> {
            let input = text.repeat("a", 60000) + "\\t1\\n" + text.repeat("\\t2\\n", 1000);
            let err(message) = csv.align_tabs(encoding.bytes(input), 0, 1) else { return err("limit"); };
            print(message);
            ok(())
        }`);
    assert.equal(wide.stdout, "table exceeds the playground limit\n", wide.error || wide.stderr);
}
{
    const checked = run(fs.readFileSync(path.join(__dirname, "../programs/formats/toml_queries.rv"), "utf8"));
    assert.equal(checked.status, 0, checked.error || checked.stderr);
    const patch = run(`use std toml;
        use std json;
        use std text;
        fn main() -> result<unit> {
            let value = json.value(text.repeat("a",40000))?;
            let err(message) = toml.edit_table("",list<text>(),"a",["x","y","z","q"],
                [value,value,value,value],true) else { return err("unbounded patch"); };
            print(message);
            ok(())
        }`);
    assert.equal(patch.stdout, "TOML patch values exceed the playground limit\n", patch.error || patch.stderr);
    const limits = run(`use std toml;
        fn main() -> result<unit> {
            let root = toml.query(".")?;
            if is_ok(toml.index(root, 4294967296)) || is_ok(toml.query("a[4294967296]")) {
                return err("index too large for a browser document");
            }
            let last = toml.query("a[4294967295]")?;
            ok(())
        }`);
    assert.equal(limits.status, 0, limits.error || limits.stderr);
}
{
    const checked = run(fs.readFileSync(path.join(__dirname, "../programs/text/interpolation.rv"), "utf8"));
    assert.equal(checked.stdout, "mark 2\nmark 3\n{雪} 8/9 4 6\n", checked.error || checked.stderr);
}
assert.equal(run('fn main() { let x = ("ok",); print(x.0); }').stdout, "ok\n");
{
    const source = fs.readFileSync(path.join(__dirname, "../programs/collections/sequence_tools.rv"), "utf8");
    const checked = createRunner()({source, binary, args: [], stdin: ""});
    assert.equal(checked.stdout, "Sequences passed\n", checked.error || checked.stderr);
}
require("./game_storage.cjs")(options => {
    const session = createRunner();
    const source = fs.readFileSync(path.join(__dirname, "../programs/storage/storage_game.rv"), "utf8");
    const first = session({binary, source, args: [], stdin: "", ...options});
    assert.ok(first.game, first.error);
    return {first, step: (devices, saves) => session({type: "step", devices, saves})};
});
require("./pearlight.cjs")(options => {
    const session = createRunner();
    const source = fs.readFileSync(path.join(__dirname, "../../examples/lantern/pearlight.rv"), "utf8");
    const first = session({binary, source, stdin: "", ...options});
    return {first, step: devices => session({type: "step", devices})};
});
{
    const session = createRunner();
    const source = 'use lantern as a; fn main() -> result<unit> { a.sketch("Silent", 8, 8, |_, _| ok(())) }';
    assert.ok(session({binary, source, args: [], stdin: ""}).game);
    const preview = {type: "melody", binary, voice: "pluck", pattern: "C4+E4 ~ | . G3", bpm: 480};
    const clip = session(preview);
    assert.equal(clip.rate, 44100, clip.error);
    assert.ok(clip.samples instanceof Float32Array);
    assert.equal(clip.samples.length, 44100);
    assert.ok(clip.samples.some(n => n > 0));
    assert.ok(clip.samples.slice(22050, 33074).every(n => n === 0), "silent third beat");
    const wav = session({...preview, wav: true});
    const exported = run('use lantern; fn main() -> result<unit> { ' +
        'let cue = lantern.melody("pluck", "C4+E4 ~ | . G3", 480)?; ' +
        'write_bytes("cue.wav", lantern.sound_wav(cue)?); ok(()) }');
    assert.ok(exported.file, exported.error || exported.stderr);
    assert.deepEqual(wav.samples, exported.file.data, wav.error);
    assert.match(session({...preview, pattern: "A4 G9"}).error, /Beat 2/);
    assert.match(session({...preview, bpm: 29}).error, /30 to 480/);
    assert.ok(session({type: "step", devices: {}}).game, "preview left the paused project intact");
}
{
    const scalars = run(`use std text as t;
        fn main() -> int {
            let mut cells = ["A", ""];
            let points: t.Codepoints = t.iter_codepoints("雪🙂");
            for i, value in points { text_push_codepoint(cells[i], value); }
            for ch in t.codepoints(cells[1]) { text_push_codepoint(cells[0], ch); }
            if text_push_codepoint(cells[1], 0xd800) ||
               text_push_codepoint(cells[1], 0x100000041) { return 1; }
            print(cells[0]);
            print(cells[1]);
            return 0;
        }`);
    assert.equal(scalars.status, 0, scalars.error || scalars.stderr);
    assert.equal(scalars.stdout, "A雪🙂\n🙂\n");
    const edits = run(fs.readFileSync(path.join(__dirname, "../programs/text/text_edit.rv"), "utf8"));
    assert.equal(edits.stdout, "text edits\n", edits.error || edits.stderr);
    const values = run(fs.readFileSync(path.join(__dirname, "../programs/language/block_values.rv"), "utf8"));
    assert.equal(values.stdout, "total 6\n", values.error || values.stderr);
    const records = run(fs.readFileSync(path.join(__dirname, "../programs/language/qualified_updates.rv"), "utf8"));
    assert.equal(records.status, 0, records.error || records.stderr);
    assert.equal(records.stdout, "y\nx\nmove\nbase\n");
    const windowSource = 'use lantern as art; fn main() { let mut w = art.window("✨", 2, 3);\n    ';
    for (const line of ["let i = w.heigth;", "w.heigth = 100;", "let art.Window::{heigth: n, ..} = w;",
        "let r = art.Rect2(0.0, 1.0, 2.0, 3.0); let next = art.Rect2::{heigth: 1.0, ..r};",
        "let mut queue = [w]; queue[0].heigth = 100;"]) {
        const source = windowSource + line + "\n}";
        const col = 5 + line.indexOf("heigth");
        assert.equal(run(source).error,
            "main.rv:2:" + col + ": unknown field heigth\n  = did you mean `height`?");
        assert.equal(run(source.replace("heigth", "height")).status, 0, line);
    }
    assert.match(run(windowSource + "let a = art.Window::{height: 1, ..w}; }").error,
        /with .*window.* and assign its public fields/);
    assert.doesNotMatch(run(windowSource + "let i = w.mouse_x; }").error, /did you mean/);
    const renamed = 'struct Star(int height, text name);\nfn main() { let s = Star::{name: "✨", heigth: 2}; }';
    assert.equal(run(renamed).error, "main.rv:2:39: unknown field heigth in Star\n  = did you mean `height`?");
    assert.equal(run(renamed.replace("heigth", "height")).status, 0);
    assert.doesNotMatch(run(renamed.replace('name: "✨"', 'height: 1')).error, /did you mean/);
    const sparks = run(fs.readFileSync(path.join(__dirname, "../programs/lantern/burst.rv"), "utf8"));
    assert.equal(sparks.status, 0, sparks.error || sparks.stderr);
    const sorted = run(fs.readFileSync(path.join(__dirname, "../programs/collections/ordered_search.rv"), "utf8"));
    assert.equal(sorted.status, 0, sorted.error || sorted.stderr);
    assert.equal(sorted.stdout, "a\nb\nc\nd\n8\n4\n6\n5\n");
    for (const body of [
        'let rows = seq.group_by(values, |n| n); if map_get(rows, 7) == some(values) { print("ok"); }',
        'let counts = seq.count_by(values, |n| n); if map_get(counts, 7) == some(16384) { print("ok"); }',
        'if seq.unique(values) == [7] { print("ok"); }',
    ]) {
        const full = run("use std seq; fn main() { let values = [7; 16384]; " + body + " }");
        assert.equal(full.stdout, "ok\n", full.error || full.stderr);
    }
    const oversized = run(`use std seq;
        fn main() {
            let values = seq.generate(16385, |i| { print("unexpected callback"); i });
            if let err(reason) = values { print(reason); }
        }`);
    assert.equal(oversized.stdout, "seq.generate cannot allocate the requested list\n");
    assert.match(run("host fn reserve(int n) -> int; fn main() {}").error, /host fn requires an embedded module/);
    assert.match(run("use std seq; fn main() { seq.reserve(1); }").error, /unknown sequence operation/);
    assert.match(run('fn total(int n) -> int {\n    n + 1;\n}\nfn main() { total(3); }').error,
        /2:10: remove this semicolon to return the value/);
    assert.match(run("use std seq; fn main() { seq.map([1], |n| -> int { n + 1; }); }").error,
        /remove this semicolon/);
    for (const file of ["../programs/text/byte_runs.rv", "../programs/text/byte_segments.rv", "../programs/text/text_segments.rv", "../programs/text/byte_search.rv", "../programs/math/integer_fields.rv", "../programs/text/utf8_ranges.rv", "../programs/media/color_core.rv", "../programs/lantern/sparks.rv"]) {
        const program = run(fs.readFileSync(path.join(__dirname, file), "utf8"));
        assert.equal(program.status, 0, program.error || program.stderr || file);
    }
    const casing = run('use std text; fn main() -> result<unit> {' +
        ' if text.lower("꟝ΑΣ.́") != "ɷας.́" || text.upper("ɷ") != "꟝" ||' +
        ' !text.is_alphanumeric(0xa7dd) || text.is_alphanumeric(~0) ||' +
        ' text.identifier_words("HTTPServer_İΣ") != ["http", "server", "i̇σ"] {' +
        ' return err("case tables"); }' +
        ' let mut output = ""; for c in text.iter_uppercase("ﬃɷ") { text_push_codepoint(output, c); }' +
        ' for c in text.iter_lowercase("ΟΣİ") { text_push_codepoint(output, c); }' +
        ' if output != "FFI꟝οσi̇" { return err("case views"); } ok(()) }');
    assert.equal(casing.status, 0, casing.error || casing.stderr);
    const conversions = run('use std text; fn main() -> result<unit> {' +
        ' if text.parse_u64("+18446744073709551615") != some(~0) ||' +
        ' text.parse_u64("18446744073709551616") != none() ||' +
        ' text.parse_radix("ffffffffffffffff", 16) != some(~0) ||' +
        ' text.radix(~0, 16, 0, true)? != "FFFFFFFFFFFFFFFF" ||' +
        ' text.rfind("🌱aaa", "aa") != some(5) || text.char_offset("🌱", ~0) != none() ||' +
        ' !text.is_whitespace(0x85) || text.is_whitespace(0xfeff) {' +
        ' return err("text conversions"); } ok(()) }');
    assert.equal(conversions.status, 0, conversions.error || conversions.stderr);
    for (const call of ['lines(text.repeat("a\\n", 16385))', 'codepoints(text.repeat("🌱", 16385))']) {
        assert.match(run('use std text; fn main() { let large = text.' + call + '; }').error,
            /collection is too large for the playground/);
    }
    // Stopping early must not allocate a list of every line or overlapping window.
    const views = run('use std bytes; use std encoding; use std text; fn main() -> int {' +
        ' let data = encoding.bytes(text.repeat("x", 32768));' +
        ' let view: bytes.Windows = bytes.windows(data, 16384);' +
        ' for row in view { if bytes.len(row) != 16384 { return 1; } break; }' +
        ' let large = text.repeat("a\\n", 17000);' +
        ' for item in text.lines(large) { print(item); break; }' +
        ' for part in bytes.first_lines(encoding.bytes(large), ~0) { print(encoding.hex(part)); break; }' +
        ' return 0; }');
    assert.equal(views.status, 0, views.error || views.stderr);
    assert.equal(views.stdout, "a\n610a\n"); // bytes.first_lines keeps the newline.
    const filled = run('use std bytes; fn main() {' +
        ' let blank = bytes.zeroed(5); let mut field = blank; field[3] = 0xe2;' +
        ' print(int_text(bytes.utf8_prefix(field))); print(int_text(bytes.utf8_prefix(blank))); }');
    assert.equal(filled.stdout, "3\n5\n", filled.error || filled.stderr);
    assert.match(run("use std bytes; fn main() { bytes.zeroed(~0); }").error, /too large/);
    const span = run('use std bytes; fn main() -> result<unit> {' +
        ' let data = hex"ff41e282acff"; print(bytes.utf8_range(data,1,5)?);' +
        ' if let err(issue) = bytes.utf8_range(data,1,4) { print(issue); }' +
        ' if let err(issue) = bytes.utf8_range(data,0,~0) { print(issue); } ok(()) }');
    assert.equal(span.stdout, "A€\nincomplete utf-8 byte sequence from index 1\nUTF-8 range out of bounds\n",
        span.error || span.stderr);
    for (const [expression, expected] of [
        ['chunks(b"", 0)', /non-zero/],
        ['windows(b"abc", 0)', /non-zero/],
        ['contains_window(b"a", 0, b"")', /non-zero/],
        ['index(b"abc", ~0)', /byte index out of bounds/],
        ['index_range(b"a", 0, none(), true)', /byte range out of bounds/],
    ]) assert.match(run("use std bytes; fn main() { bytes." + expression + "; }").error, expected);
    for (const [width, count] of [[2048, 1024], [1, 16385]]) {
        const tooMany = "use std text; fn main() { text.char_windows(text.repeat(\"x\", 32768), " +
            width + ", " + count + "); }";
        assert.match(run(tooMany).error, /text.char_windows exceeds the playground limit/);
    }
}
{
    const outcomes = run(fs.readFileSync(path.join(__dirname, "../programs/language/outcomes.rv"), "utf8"));
    assert.equal(outcomes.status, 0, outcomes.error || outcomes.stderr);
    assert.equal(outcomes.stdout, "fallback\noutcomes\n");
    assert.match(run("fn main() { is_none(ok(4)); }").error, /expected option/);
    assert.match(run("fn main() { is_err(some(false)); }").error, /expected result/);
}
{
    const ordered = run(`use std math;
        fn main() {
            if math.total_less(math.from_bits(0x80000000), 0.0) &&
               !math.total_less(2.0, 2.0) && math.total_less64(-3.0f64, -1.0f64) &&
               math.total_less64(1.0f64, math.from_bits64(0x7ff8000000000000)) &&
               math.total_less(math.from_bits(0xffc00000), -1.0) &&
               math.total_less(math.from_bits(0xff800002), math.from_bits(0xff800001)) &&
               math.total_less(math.from_bits(0x7f800001), math.from_bits(0x7fc00001)) &&
               math.total_less64(math.from_bits64(0xfff8000000000001), -1.0f64) &&
               math.total_less64(math.from_bits64(0x7ff0000000000001), math.from_bits64(0x7ff0000000000002)) &&
               math.half_bits(math.from_bits(0xffc12345)) == 0xfe00 &&
               math.bfloat_bits(math.from_bits(0xff800001)) == 0xffc0 &&
               math.bits(math.from_half_bits(0xfc01)) == 0xff802000 &&
               math.bits(math.from_bfloat_bits(0xff89)) == 0xff890000 {
                print("ordered");
            }
        }`);
    assert.equal(ordered.stdout, "ordered\n", ordered.error || ordered.stderr);
    const roots = run(`use std math;
        fn main() {
            if math.isqrt(0) == 0 && math.isqrt(1) == 1 &&
               math.isqrt(15) == 3 && math.isqrt(16) == 4 &&
               math.isqrt(~0) == 0xffffffff && math.hypot_int(640, 480) == some(800) &&
               math.hypot_int(~0, 1) == some(~0) && math.hypot_int(~0, ~0) == none() &&
               math.mul_div(~0, ~0, ~0) == some(~0) && math.mul_div(~0, ~0, 1) == none() &&
               math.mul_div(1, 0, 1) == some(0) && math.mul_div(1, 0, 0) == none() &&
               math.floor_multiple_i64(-1i64, 2i64) == some(-2i64) &&
               math.floor_multiple_i64(-9223372036854775808i64, 3i64) == none() {
                print("roots");
            }
        }`);
    assert.equal(roots.stdout, "roots\n", roots.error || roots.stderr);
    const pairs = run(`use std math;
        fn main() -> result<unit> {
            let (s, c) = math.sin_cos(math.from_bits(0x3e4f8c3c));
            let (a, b) = math.sin_cos64(-1e200f64);
            let (zero, one) = math.sin_cos(-0.0);
            let (x, y) = math.sin_cos64(math.from_bits64(0x7ff0000000000000));
            if math.bits(s) != 0x3e4e2133 || math.bits(c) != 0x3f7ac279 ||
               math.bits(zero) != 0x80000000 || one != 1.0 ||
               a != math.sin64(-1e200f64) || b != math.cos64(-1e200f64) ||
               !math.is_nan64(x) || !math.is_nan64(y) ||
               math.bits(math.exp(math.from_bits(0x3f4b40d1))) != 0x400d939c {
                return err("single-precision or paired values changed");
            }
            print("pairs");
            ok(())
        }`);
    assert.equal(pairs.stdout, "pairs\n", pairs.error || pairs.stderr);
    const short = run(`use std math;
        fn main() {
            if math.half_bits(-0.0) == 0x8000 && math.bits(math.from_half_bits(0x18000)) == 0x80000000 &&
               math.half_bits(math.from_bits(0x33000000)) == 0 && math.half_bits(math.from_bits(0x33000001)) == 1 &&
               math.half_bits(math.from_bits(0x387fe000)) == 0x400 && math.half_bits(65520.0) == 0x7c00 &&
               math.from_half_bits(0x7bff) == 65504.0 && math.from_half_bits(1) == math.from_bits(0x33800000) &&
               math.bfloat_bits(math.from_bits(0x3f808000)) == 0x3f80 &&
               math.bfloat_bits(math.from_bits(0x3f818000)) == 0x3f82 &&
               math.from_bfloat_bits(0x1c000) == -2.0 { print("short"); }
        }`);
    assert.equal(short.stdout, "short\n", short.error || short.stderr);
    const signed = run(`use std math;
        fn main() {
            let low = -9223372036854775808i64;
            if math.div_euclid_i64(-7i64, -3i64) == some(3i64) &&
               math.rem_euclid_i64(-7i64, -3i64) == some(2i64) &&
               math.rem_euclid_i64(-1i64, low) == some(9223372036854775807i64) &&
               math.div_euclid_i64(low, -1i64) == none() && math.rem_euclid_i64(low, -1i64) == none() &&
               math.div_euclid_i64(low, 0i64) == none() && math.floor_multiple_i64(low, 60i64) == none() &&
               math.floor_multiple_i64(low, 8i64) == some(low) && math.floor_multiple_i64(7i64, -1i64) == none() &&
               math.floor_multiple_i64(-1i64, 60i64) == some(-60i64) { print("euclidean"); }
        }`);
    assert.equal(signed.stdout, "euclidean\n", signed.error || signed.stderr);
    const precision = run(`use std math;
        fn main() {
            let tiny = 1e-20f64;
            let nan = math.sqrt64(-1f64);
            if math.exp_m1_64(math.ln_1p64(tiny)) == tiny &&
               math.hypot(3.0, -4.0) == 5.0 && math.hypot64(-3f64, 4f64) == 5f64 &&
               math.acos(-1.0) == math.pi() && math.asin64(1f64) == math.pi64()/2f64 &&
               math.atan2_64(-0f64, -0f64) == -math.pi64() && math.atan2(1.0, 0.0) == math.asin(1.0) &&
               math.is_nan64(math.acos64(-2f64)) &&
               math.pow(-3.0, 3.0) == -27.0 && math.pow64(2f64, -1074f64) == math.from_bits64(1) &&
               math.bits64(math.sin64(-0f64)) == 0x8000000000000000 &&
               math.cos(0.0) == 1.0 && math.tan(0.0) == 0.0 && math.sin(0.0) == 0.0 &&
               math.sin64(1e100f64) < -0.38f64 && math.cos64(1e20f64) > 0.76f64 &&
               math.tan64(math.pi64()/2f64) > 1e16f64 &&
               math.exp(0.0) == 1.0 && math.bits64(math.exp64(-745f64)) == 1 &&
               math.finite64(math.sinh64(710f64)) && math.is_infinite64(math.exp64(710f64)) &&
               math.bits64(math.sqrt64(2f64)) == 0x3ff6a09e667f3bcd &&
               math.log2_64(math.from_bits64(1)) == -1074f64 && math.ln64(1f64) == 0f64 &&
               math.log10_64(1000f64) == 3f64 && math.is_nan64(math.ln_1p64(-2f64)) &&
               math.exp_m1(math.ln_1p(1e-9)) == 1e-9 &&
               math.saturating_int64(nan) == 0 && math.saturating_int64(1e30f64) == ~0 &&
               math.saturating_int64(-2f64) == 0 && math.saturating_int64(12.75f64) == 12 &&
               math.min64(5f64, nan) == 5f64 && math.max64(nan, 6f64) == 6f64 &&
               math.bits64(math.clamp64(-0f64, 0f64, 2f64)) == 0x8000000000000000 &&
               math.clamp64(-2f64, 0f64, 1f64) == 0f64 && math.clamp64(2f64, 0f64, 1f64) == 1f64 &&
               math.is_nan64(math.clamp64(nan, 0f64, 1f64)) &&
               math.bits(clamp(-0.0, 0.0, 2.0)) == 0x80000000 &&
               math.bits64(math.abs64(-0f64)) == 0 && math.exp64(0f64) == 1f64 &&
               math.ln(1.0) == 0.0 && math.log2(8.0) == 3.0 && math.log10(100.0) == 2.0 {
                print("precision");
            }
        }`);
    assert.equal(precision.stdout, "precision\n", precision.error || precision.stderr);
    assert.match(run("use std math; fn main() { math.clamp64(1f64, 3f64, 0f64); }").error,
                 /invalid clamp bounds/);
}
{
    for (const file of ["../programs/runtime/world_clock.rv", "../programs/lantern/rhythm.rv", "../programs/lantern/terrain.rv", "../programs/text/editing.rv", "../programs/math/geo.rv", "../programs/lantern/projected.rv"]) {
        const result = run(fs.readFileSync(path.join(__dirname, file), "utf8"));
        assert.equal(result.status, 0, result.error || result.stderr);
    }
}
{
    const callbacks = run(fs.readFileSync(path.join(__dirname, "../programs/language/callback_parameters.rv"), "utf8"));
    assert.equal(callbacks.status, 0, callbacks.error || callbacks.stderr);
    const resample = run(fs.readFileSync(path.join(__dirname, "../programs/media/resample.rv"), "utf8"));
    assert.equal(resample.status, 0, resample.error || resample.stderr);
    const wrong = run("fn accept(fn(int) -> bool f) -> bool { return f(1); } fn main() { accept(|n| n); }");
    assert.match(wrong.error, /expected bool/);
    const generic = run(fs.readFileSync(path.join(__dirname, "../programs/types/generic_functions.rv"), "utf8"));
    assert.equal(generic.stdout, "Rose & Bronze\n", generic.error || generic.stderr);
    assert.equal(generic.status, 0, generic.error || generic.stderr);
    const data = run(fs.readFileSync(path.join(__dirname, "../programs/types/generic_records.rv"), "utf8"));
    assert.equal(data.status, 0, data.error || data.stderr);
    assert.equal(data.stdout, "ember 15\n");
    const changes = run(fs.readFileSync(path.join(__dirname, "../programs/collections/history.rv"), "utf8"));
    assert.equal(changes.status, 0, changes.error || changes.stderr);
    assert.equal(changes.stdout, "two 16\n");
    for (const [name, stdout] of [
        ["../programs/collections/collections", "Em, Ari, Mai, Teo\n"],
        ["../programs/media/spectrum", "440 Hz, 3 windows\n"],
        ["../programs/media/filters", "RGBA filters and overlays\n"],
        ["../programs/storage/storage", "storage checks passed\n"],
        ["../programs/collections/grid", "6 cells, 3 islands\n"],
        ["../programs/media/music", "G4+B4 ~ | . ~ F4\n"],
        ["../programs/language/filter_loops", "once\n2 Pip / 4 Rae\n"],
        ["../programs/language/list_patterns", "7 8\nonce\nguard 1\nguard 2\npairs\n"],
        ["../programs/language/list_spread", "one 0\npair 1\none 3\npair 4\none 6\n"],
        ["../programs/language/let_chains", "read 1\nread 2\nread 3\nread end\nlit\nbool\nor\nread 5\nready\n"],
    ]) {
        const result = run(fs.readFileSync(path.join(__dirname, name + ".rv"), "utf8"));
        assert.equal(result.status, 0, result.error || result.stderr);
        assert.equal(result.stdout, stdout);
    }
    for (const [source, message] of [
        ["[1, ..]", /expected a list expression after/],
        ["[..[1]; 2]", /repeated list needs one value/],
        ["[1, ..2]", /expected list, received int/],
        ['[..[some(1)], none(), ..[some("x")]]', /expected int, received text/],
        ["[..[0; 16384], 1]", /collection is too large/],
    ]) assert.match(run("fn main() { let row = " + source + "; }").error, message, source);
    const wrappers = "struct Duo<T>(T a, T b); enum Slot<T> { Empty, Full(T) } ";
    for (const body of [
        'let d = Duo(2, "one");',
        'let d: Duo<int> = Duo("one", "two");',
        'let mut d = Duo(some(1), none()); d.b = some("one");',
        'let mut d: Slot<int> = Slot::Empty; d = Slot::Full("one");',
        'let slots: list<Slot<int>> = [Slot::Empty, Slot::Full("one")];',
        'let d = Duo(Slot::Full(1), Slot::Full("one"));'
    ]) assert.match(run(wrappers + "fn main() {" + body + "}").error, /expected int, received text/, body);
    assert.match(run(wrappers + "fn main() { let d: Duo<int,text> = Duo(1,2); }").error,
        /Duo expects 1 type argument/);
    assert.match(run("struct Rank<T: ord>(T key); fn main() { Rank(0.5); }").error, /totally ordered/);
}
{
    // The preview follows drawing, including writes to an earlier frame.
    // A read, failed operation or new helper frame should not replace it.
    const preview = run(`
        use lantern;
        fn main() -> result<unit> {
            let page = lantern.frame(2, 1)?;
            let tile = lantern.frame(1, 1)?;
            lantern.clear(page, 0x112233);
            lantern.clear(tile, 0x334455);
            lantern.set(page, 1.0, 0.0, 0xabcdef)?;
            let scratch = lantern.frame(3, 1)?;
            let image = lantern.snapshot(tile)?;
            if let ok(_) = lantern.set(tile, 99999.0, 0.0, 0) { return err("coordinate"); }
            return ok(());
        }`);
    assert.equal(preview.status, 0, preview.error || preview.stderr);
    assert.deepEqual([preview.frame.width, preview.frame.height], [2, 1]);
    assert.deepEqual([...preview.frame.data], [17, 34, 51, 255, 171, 205, 239, 255]);
    const second = run('use lantern; fn main() -> result<unit> { let a = lantern.frame(3, 1)?; ' +
        'let b = lantern.frame(4, 2)?; lantern.clear(b, 0); return ok(()); }');
    assert.equal(second.frame?.width, 4, second.error || second.stderr);
}
{
    // Repainting a tile should never exhaust the image handle table. A
    // frozen background can also span the full width of a landscape frame.
    const cached = run(`
        use lantern as art;
        fn main() -> result<unit> {
            let p = art.frame(1, 1)?;
            for i in 0..4100 { let tile = art.freeze(p)?; }
            let page = art.frame(640, 1)?;
            art.clear(page, 0x87cdea);
            let bg = art.freeze(page)?;
            art.clear(page, 0);
            return art.stamp(page, bg, 0.0, 0.0, 1);
        }`);
    assert.equal(cached.status, 0, cached.error || cached.stderr);
    assert.equal(cached.frame.width, 640);
    assert.deepEqual([...cached.frame.data.slice(-4)], [135, 205, 234, 255]);
}
{
    const reply = run('fn main() { write_bytes("first", b"a"); write_bytes("next", hex"0080ff"); }');
    assert.deepEqual(reply.file, {name: "next", data: Uint8Array.of(0, 128, 255)}, reply.error);
    assert.equal(run('fn main() { write_bytes("empty", b""); }').file.data.length, 0);
    const checked = run('use std io; fn main() -> result<unit> { io.save_file(path("desk/draft.bin"),hex"00ff") }');
    assert.deepEqual(checked.file, {name: "draft.bin", data: Uint8Array.of(0, 255)}, checked.error);
    const fallback = run('use std io; fn main() -> result<unit> { io.save_file(path("desk/.."),b"") }');
    assert.deepEqual(fallback.file, {name: "rustv-output.bin", data: new Uint8Array()}, fallback.error);
    assert.equal(run("fn main() {}").file, undefined);
    const session = createRunner();
    const source = `
use lantern;
fn redraw(lantern.Frame screen, lantern.Input event, bytes buf) -> result<option<bytes>> {
    lantern.clear(screen, 0x110022);
    if event.frame != 1 { write_bytes("frame.bin", buf); }
    return ok(some(buf));
}
fn main() -> result<unit> {
    return lantern.run(lantern.window("Test", 2, 2), hex"ff00", redraw);
}`;
    const initial = session({binary, source, args: [], stdin: ""});
    assert.deepEqual(initial.file?.data, Uint8Array.of(255, 0), initial.error);
    structuredClone(initial.file, {transfer: [initial.file.data.buffer]});
    assert.equal(session({type: "step", devices: {}}).file, undefined);
    const next = session({type: "step", devices: {}});
    assert.deepEqual(next.file?.data, Uint8Array.of(255, 0), next.error);
}
{
    // Compare solid spans and subsequent blends with individual pixels.
    // Include clipped rectangles, complete rows and widths around the cutoff.
    const actual = new CanvasFrame(41, 23), expected = new CanvasFrame(41, 23);
    let seed = 11;
    const pick = n => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) % n;
    for (let i = 0; i < 512; i++) {
        const x = pick(70) - 14, y = pick(42) - 10;
        const w = [7, 8, 9, pick(80)][i % 4], h = pick(32);
        const color = pick(0x1000000), alpha = i % 3 ? 255 : pick(256);
        actual.rect(x, y, w, h, color, alpha);
        for (let j = y; j < y + h; j++) {
            for (let k = x; k < x + w; k++) expected.paint(k, j, color, alpha);
        }
        assert.deepEqual(actual.data, expected.data, "rectangle " + i);
    }
}
{
    const source = 'fn main() { print(embed_text("art/name",),); if embed_bytes("icon.png",) != hex"00ff" { print("bad"); } }';
    const assets = [["art/name", Buffer.from("開く")], ["icon.png", Buffer.from([0, 255])]];
    const session = createRunner();
    const reply = session({binary, source, args: [], stdin: "", assets});
    assert.equal(reply.stdout, "開く\n", reply.error);
    assert.match(reply.rust, /include_bytes!\("icon\.png"\)/);
    assert.match(session({binary, source, args: [], stdin: ""}).error, /attach "art\/name"/);
    assert.match(run('fn main() { print(embed_text("../outside")); }').error, /relative asset path/);
    assert.match(run('fn main() { let f = "file"; print(embed_text(f)); }').error, /literal asset path/);
    const invalid = items => session({binary, source, args: [], stdin: "", assets: items}).error;
    assert.match(invalid([["art/name", Buffer.from([255])]]), /UTF-8/);
    assert.match(invalid([...assets, assets[0]]), /unique/);
    assert.match(invalid([["x", Buffer.alloc(131073)]]), /128 KiB/);
}

{
    // Consecutive appends can share backing storage only until a read.
    const r = run(`
        struct Log(list<int> values);
        fn main() {
            let mut items = list<int>();
            for i in 0..10000 { push(items, i); }
            let saved = Log(items);
            push(items, 10);
            let copy = items;
            list_extend(items, [1, 2, 3]);
            items = saved.values;
            push(items, 12);
            let mut small = [1, 2];
            push(small, 3);
            for n in small { push(small, n + 3); }
            list_extend(small, small);
            print(int_text(list_len(saved.values)));
            print(int_text(list_len(copy)));
            print(int_text(copy[10000]));
            print(int_text(items[10000]));
            print(int_text(list_len(small)));
            print(int_text(small[11]));
        }
    `);
    assert.equal(r.stdout, "10000\n10001\n10\n12\n12\n6\n", r.error);
}
{
    // Byte ranges live beside the request header and expire at the next
    // request. The first SDK call must also work with a zero-length buffer.
    const wasm = new WebAssembly.Instance(binary).exports;
    function request(args, input = []) {
        const header = Buffer.from(JSON.stringify(args));
        const ptr = wasm.sdk_request(header.length);
        new Uint8Array(wasm.memory.buffer, ptr, header.length).set(header);
        if (input.length) {
            const start = wasm.sdk_octets(input.length);
            new Uint8Array(wasm.memory.buffer, start, input.length).set(input);
        }
        const size = wasm.sdk_run();
        return JSON.parse(new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), size)));
    }
    // Check both directions of the worker envelope, including exact integer
    // digits, escaped keys, malformed UTF-8 and recovery after a failed write.
    assert.deepEqual(request(["json.decode", '{"a":18446744073709551615,"\\u0061":0.03125}']), {
        Ok: {fields: [["a", {integer: "18446744073709551615"}],
                      ["a", {real: 0.03125, digits: "0.03125"}, true]]}
    });
    assert.deepEqual(request(["text.upper", "åβ"]), {Ok: "ÅΒ"});
    assert.match(request(["text.upper"]).Err, /expected text/);
    for (const bytes of [Buffer.from("[\"text.upper\"]x"), Buffer.from([91, 34, 255, 34, 93])]) {
        const ptr = wasm.sdk_request(bytes.length);
        new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
        const size = wasm.sdk_run();
        const out = new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), size);
        assert.ok(JSON.parse(new TextDecoder().decode(out)).Err);
    }
    const limit = 3 * 1024 * 1024;
    assert.equal(wasm.sdk_request(limit + 1), 0);
    // CSV doubles each quote and JSON escapes both. The input still fits.
    const quotes = '"'.repeat(limit / 4);
    assert.deepEqual(request(["csv.row", [quotes]]), {Err: "SDK result exceeds playground memory limit"});
    assert.deepEqual(request(["csv.row", ["a", 'b"c']]), {Ok: 'a,"b""c"'});
    for (const n of [8190, 8191, 8192, 8193, 16383, 16384]) {
        const head = "A".repeat(n);
        const payload = head + "🌲\u0000\n\"\\é";
        assert.deepEqual(request(["text.upper", payload]), {Ok: head + "🌲\u0000\n\"\\É"});
        const row = [payload, "", "雪"];
        assert.deepEqual(request(["csv.parse", request(["csv.row", row]).Ok]), {Ok: [row]});
    }
    // Two escaped outer quotes, four bytes per original quote and
    // nine bytes for the response envelope, including its string quotes.
    const n = Math.floor((limit - 13) / 4);
    const suffix = "a".repeat(limit - 13 - 4 * n);
    const boundary = '"'.repeat(n) + suffix;
    assert.equal(request(["csv.row", [boundary]]).Ok, '"'.repeat(2 * n + 1) + suffix + '"');
    assert.deepEqual(request(["csv.row", [boundary + "x"]]), {Err: "SDK result exceeds playground memory limit"});
    assert.deepEqual(request(["csv.dialect"]), {Ok: {
        p_delimiter: 44, p_headers: true, p_flexible: false, p_quote: 34,
        p_quoting: true, p_double_quote: true, p_escape: null, p_quote_style: "necessary",
        p_record_end: null, p_crlf: false,
    }});

    const dialect = request(["csv.dialect"]).Ok;
    for (const [name, value, problem] of [
        ["p_headers", null, "expected bool, found null"],
        ["p_quote", {}, "expected int, found object"],
        ["p_escape", false, "expected int, found bool"],
        ["p_delimiter", -1, "expected int, found integer"],
        ["p_record_end", 1.5, "expected int, found float"],
        ["p_quote_style", [], "expected text, found list"],
    ]) {
        assert.deepEqual(request(["csv.encode_rows", [], {...dialect, [name]: value}]),
            {Err: "$: " + problem});
    }
    const custom = {...dialect, p_delimiter: 9, p_headers: false};
    delete custom.p_escape;
    delete custom.p_record_end;
    assert.deepEqual(request(["csv.encode_rows", [], custom]), {Ok: ""});

    function readReplay(tape) {
        const data = Buffer.from(JSON.stringify(tape));
        const offset = wasm.sdk_request(data.length);
        new Uint8Array(wasm.memory.buffer, offset, data.length).set(data);
        const size = wasm.replay_decode(32, 16);
        return JSON.parse(Buffer.from(wasm.memory.buffer, wasm.sdk_response(), size));
    }
    const contact = {id: 4294967295, kind: "pen", x: 0, y: 0, pressure: 1, tiltY: -90, eraser: true};
    const step = {ticks: 2, dt: 0, keys: ["F6"], text: '雪"🌳', clicked: true, clickedAt: [2, 3],
        focused: false, contacts: [contact], pad: {axes: [-1, 0, 1, 0, 0.125], buttons: ["South"]}};
    const sparse = {...step, x: 0, right: false, released: [], contacts: [{...contact, kind: {pen: null}}]};
    assert.deepEqual(readReplay({version: 1, frames: [sparse, {}]}),
        {Ok: [{version: 1, frames: [step, {}]}, 3]});
    assert.deepEqual(readReplay([1, 32, 16, [[], [35999]]]),
        {Ok: [{version: 1, width: 32, height: 16, frames: [{}, {ticks: 35999}]}, 36000]});
    assert.match(readReplay({version: 1, frames: [{pad: {axes: [0, "bad"]}}]}).Err,
        /\$\.frames\[0\]\.pad\.axes\[1\]: expected f32, found text/);
    assert.match(readReplay({version: 1, frames: [{ticks: 36000}, {}]}).Err, /36000 ticks/);

    // Frame lengths, handle numbers and payload sizes have distinct roles.
    const vector = request(["json.parse", '[null,"é",18446744073709551615]']).Ok;
    const elements = request(["json.array", vector]).Ok;
    assert.equal(elements.length, 3);
    assert.deepEqual(request(["json.is_null", elements[0]]), {Ok: true});
    assert.deepEqual(request(["json.text", elements[1]]), {Ok: "é"});
    assert.deepEqual(request(["json.int", elements[2]]), {Ok: "18446744073709551615"});
    assert.deepEqual(request(["json.text", elements[0]]), {Ok: null});
    const hist = request(["bytes.histogram", [0, 3]], [0, 0, 255]).Ok;
    assert.equal(hist.length, 256);
    assert.deepEqual([hist[0], hist[1], hist[255]], [2, 0, 1]);
    assert.deepEqual(request(["csv.parse", 'a,"b""c"\n1,2']), {Ok: [["a", 'b"c'], ["1", "2"]]});
    assert.equal(wasm.sdk_octets(262145), 0);
    assert.equal(request(["sdl.crc32", "0", [0, 0]]).Ok, 0);
    assert.equal(request(["sdl.crc32", "0", [0, 9]], Buffer.from("123456789")).Ok, 0xcbf43926);
    assert.match(request(["sdl.crc32", "0", [0, 1]]).Err, /byte range/);
    for (const r of [[4, 3], [-1, 0], [1], [0, 4294967296], {}, null]) {
        assert.match(request(["sdl.crc32", "0", r], [1, 2, 3, 4]).Err, /byte range|128 KiB/);
    }
    const rgb = ["rgb24", "srgb"];
    function update(input) {
        const answer = request(["sdl.update_pixels", [0, 6], "2", "1", rgb,
            ["1", "0", "1", "1"], [6, 9], "0"], input);
        assert.equal(answer.Ok, 6, answer.Err);
        const ptr = wasm.sdk_octets(answer.Ok);
        return new Uint8Array(wasm.memory.buffer, ptr, answer.Ok).slice();
    }
    const stored = update([5, 4, 3, 2, 1, 0, 9, 8, 7]);
    assert.deepEqual([...update([8, 9, 0, 1, 2, 3, 5, 4, 3])], [8, 9, 0, 5, 4, 3]);
    assert.deepEqual([...stored], [5, 4, 3, 9, 8, 7]);
    // The editor must reject expanded PCM before advancing the stream.
    const source = ["u8", "1", "8000"];
    const surround = ["f32le", "8", "192000"];
    const audio = request(["sdl.audio_stream", source, surround]).Ok;
    const pcm = [0, 128, 255];
    assert.equal(request(["sdl.push_audio", audio, [0, 3]], pcm).Ok, 0);
    assert.match(request(["sdl.push_audio", audio, [0, 4096]], Buffer.alloc(4096)).Err, /131072 bytes/);
    const finish = request(["sdl.finish_audio", audio]);
    assert.equal(finish.Ok, 72 * 32, finish.Err);
    const samples = Buffer.from(new Uint8Array(wasm.memory.buffer, wasm.sdk_octets(finish.Ok), finish.Ok));
    assert.equal(request(["sdl.convert_audio", [0, 3], source, surround], pcm).Ok, finish.Ok);
    assert.deepEqual(samples, Buffer.from(new Uint8Array(wasm.memory.buffer, wasm.sdk_octets(finish.Ok), finish.Ok)));
    assert.equal(request(["sdl.finish_audio", audio]).Ok, 0);
    const expand = request(["sdl.audio_stream", source, ["s16be", "2", "8000"]]).Ok;
    assert.equal(request(["sdl.push_audio", expand, [0, 32768]], Buffer.alloc(32768)).Ok, 131072);
    assert.match(request(["sdl.push_audio", expand, [0, 32769]], Buffer.alloc(32769)).Err, /131072 bytes/);
    // The editor caps a single stream at the byte transfer limit, including
    // data built one integer at a time. A failed growth preserves position.
    const file = request(["sdl.writer"]).Ok;
    const full = Buffer.alloc(131072, 0x5a);
    assert.equal(request(["sdl.write_bytes", file, [0, full.length]], full).Ok, full.length);
    assert.match(request(["sdl.write_uint", file, "u8", "2"]).Err, /131072 bytes/);
    assert.equal(request(["sdl.tell", file]).Ok, full.length);
    assert.equal(request(["sdl.seek", file, "-2", "end"]).Ok, full.length - 2);
    assert.equal(request(["sdl.read_uint", file, "u16be"]).Ok, "23130");
    assert.match(request(["sdl.tell", 50000]).Err, /unknown SDK handle/);
    for (let n = 1; n < 192; n++) {
        const next = request(["sdl.memory", [0, full.length], "read"], full);
        assert.equal(next.Ok, file + n, next.Err);
    }
    assert.match(request(["sdl.memory", [0, 1], "grow"], [1]).Err, /24 MiB/);
    assert.equal(request(["sdl.stream_size", file]).Ok, full.length);
    const object = '{"x":0,"\\u0078": [ 1e+02, -0, "茶", [ ] ] }';
    const pieces = request(["json.raw_field", object, "x"]).Ok;
    assert.equal(pieces, '[ 1e+02, -0, "茶", [ ] ]');
    assert.deepEqual(request(["json.raw_array", pieces]).Ok, ["1e+02", "-0", '"茶"', "[ ]"]);
    assert.match(request(["json.raw_field", '{"x":1,"bad":]', "x"]).Err, /expected value/);
    assert.match(request(["json.raw_array", "[" + "0,".repeat(16384) + "0]"]).Err,
        /too many raw JSON elements/);
    assert.match(request(["json.raw_array", " ".repeat(131072) + "[]"]).Err, /text limit/);
    const view = request(["json.parse", '{"~2":null,"a/b":[123,"🍵"]}']).Ok;
    assert.equal(request(["json.pointer", view, "/~2"]).Ok, null);
    const emptyValue = request(["json.pointer", view, "/~02"]).Ok;
    assert.equal(request(["json.is_null", emptyValue]).Ok, true);
    const tea = request(["json.pointer", view, "/a~1b/1"]).Ok;
    assert.equal(request(["json.text", tea]).Ok, "🍵");
    assert.equal(request(["json.int", request(["json.pointer", view, "/a~1b/0"]).Ok]).Ok, "123");
    const changed = request(["json.with_field", view, "a/b", tea]).Ok;
    assert.equal(request(["json.encode", changed]).Ok, '{"a/b":"🍵","~2":null}');
    assert.equal(request(["json.encode", view]).Ok, '{"a/b":[123,"🍵"],"~2":null}');
    assert.match(request(["json.parse_bytes", [0, 6]], [34, 92, 110, 226, 128, 34]).Err, /column 4/);
    assert.match(request(["json.parse", "1e309"]).Err, /number out of range/);
    assert.match(request(["json.parse", "[" + "0,".repeat(16384) + "0]"]).Err, /too many JSON/);
    // A typed read keeps the source digits and repeated fields until the
    // interpreter knows the destination. A tree stores only its f64 value.
    const spelling = "1.000000059604644775390626";
    const entries = request(["json.decode", '{"n":1,"\\u006e":' + spelling + '}']).Ok.fields;
    assert.equal(entries.length, 2);
    assert.deepEqual(entries[0], ["n", {integer: "1"}]);
    assert.equal(entries[1][0], "n");
    assert.equal(entries[1][1].digits, spelling);
    assert.equal(entries[1][2], true, "escaped key spelling");
    assert.deepEqual(request(["json.decode", '{"雪":1}']).Ok.fields, [["雪", {integer: "1"}]]);
    const converted = request(["json.from_value", request(["json.parse", spelling]).Ok]).Ok;
    assert.equal(converted.real, entries[1][1].real);
    assert.equal(converted.digits, undefined);
    for (const sample of ["1.7212272122448523e+24", "1e-23", "-1e-324"]) {
        const parsed = request(["json.decode", sample]).Ok;
        assert.equal(parsed.real, Number(sample));
        const saved = request(["json.encode", request(["json.parse", sample]).Ok]).Ok;
        assert.equal(Number(saved), Number(sample));
    }
    for (const invalid of ["[0,]", '{"x":}', "1 2", "1e309"]) {
        assert.match(request(["json.decode", invalid]).Err, /line 1 column/);
    }
    assert.equal(request(["json.decode", " ".repeat(131071) + "1"]).Ok.integer, "1");
    assert.match(request(["json.decode", " ".repeat(131072) + "1"]).Err, /text limit/);
    assert.equal(request(["json.decode", "[" + "0,".repeat(16383) + "0]"]).Ok.length, 16384);
    assert.match(request(["json.decode", "[[" + "0,".repeat(16383) + "0]]"]).Err, /too many JSON/);
    const nested = "[".repeat(127) + "0" + "]".repeat(127);
    assert.ok(request(["json.decode", nested]).Ok);
    assert.match(request(["json.decode", "[" + nested + "]"]).Err, /recursion limit/);
    const bare = request(["json.parse", "{}"]).Ok;
    const firstField = request(["json.with_field", bare, "x", request(["json.parse",
        JSON.stringify("a".repeat(65536))]).Ok]).Ok;
    assert.match(request(["json.with_field", firstField, "y", firstField]).Err, /text limit/);
    let pair = bare;
    for (let i = 0; i < 13; ++i) {
        const left = request(["json.with_field", bare, "a", pair]).Ok;
        pair = request(["json.with_field", left, "b", pair]).Ok;
        assert.ok(Number.isInteger(pair));
    }
    const oneMore = request(["json.with_field", bare, "a", pair]).Ok;
    assert.match(request(["json.with_field", oneMore, "b", pair]).Err, /too many JSON/);
    const tree = request(["json.parse", '{"z":"🍵\\n","a":[1e20,-0,{},[]]}']).Ok;
    assert.equal(request(["json.encode", tree]).Ok, '{"a":[1e+20,-0.0,{},[]],"z":"🍵\\n"}');
    assert.equal(request(["json.encode_pretty", tree]).Ok,
        '{\n  "a": [\n    1e+20,\n    -0.0,\n    {},\n    []\n  ],\n  "z": "🍵\\n"\n}');
    const pattern = request(["regex.compile", "(?P<name>.+)"]).Ok;
    const replace = (text, rule) => request(["regex.replace", pattern, text, rule, "0", false]);
    assert.equal(replace("雪", "$$:$name:$1").Ok, "$:雪:雪");
    const block = "🌱".repeat(512);
    assert.equal(replace(block, "$1".repeat(64)).Ok, block.repeat(64));
    assert.match(replace(block, "$1".repeat(65)).Err, /regex output exceeds/);
    const first = request(["regex.compile", "a"]).Ok;
    const tail = request(["regex.replace", first, "ax", "b".repeat(131072), "1", true]);
    assert.match(tail.Err, /regex output exceeds/);
    const choice = request(["regex.compile", "(?i)(?<token>[a-z&&[^q]]+)|\\p{Greek}+"]).Ok;
    assert.deepEqual(request(["regex.find_all", choice, "qKqββ"]).Ok, [["K", 1, 4], ["ββ", 5, 9]]);
    assert.deepEqual(request(["regex.captures", choice, "ββ"]).Ok, ["ββ", null]);
    assert.match(request(["regex.compile", "a{4294967295}"]).Err, /too large/);
    assert.match(request(["regex.find_all", first, "a".repeat(16385)]).Err, /too many regex matches/);
    const raw = request(["regex.compile_bytes", "(?-u)(?<id>\\xff)", false, false, false]).Ok;
    const payload = [0, 255, 255, 36, 36, 36, 49];
    assert.equal(request(["regex.replace_bytes", raw, [0, 3], [3, 7], "1", false], payload).Ok, "0024ffff");
    const over = new Uint8Array(65539).fill(255);
    assert.match(request(["regex.replace_bytes", raw, [0, 2], [2, over.length], "0", true], over).Err,
        /regex output exceeds/);
}
{
    // A sprite retains exactly one copy of its source, with no persistent
    // image handles. Exercise more edits than the global image handle limit.
    const result = run(`
        use lantern as art;
        fn main() -> result<unit> {
            let mut pixels = hex"010203ff1743efff";
            let mark = art.rgba_sprite(2, 1, pixels)?;
            pixels[0] = 99;
            for i in 0..4100 {
                let other = art.rgba_sprite(2, 1, pixels)?;
            }
            let err(a) = art.rgba_sprite(1, 1, pixels) else { return err("trailing pixels"); };
            let err(b) = art.rgba_sprite(3, 1, pixels) else { return err("short row"); };
            let err(c) = art.rgba_sprite(4294967298, 1, pixels) else { return err("truncated dimension"); };
            let page = art.frame(2, 1)?;
            return art.blit(page, mark, 0.0, 0.0, 2, 1);
        }
    `);
    assert.equal(result.status, 0, result.error || result.stderr);
    assert.deepEqual([...result.frame.data], [1, 2, 3, 255, 23, 67, 239, 255]);
}
{
    // The worker's pixel bridge uses zero as a valid image ID. Test the
    // binary calls directly, including stale views after memory growth.
    const wasm = new WebAssembly.Instance(binary).exports;
    const upload = (w, h, pixels) => {
        const ptr = wasm.sdk_request(pixels.length);
        new Uint8Array(wasm.memory.buffer, ptr, pixels.length).set(pixels);
        return wasm.image_upload(w, h);
    };
    const checkError = (size, message) => {
        assert.ok(size < 0);
        const bytes = new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), -size);
        assert.match(JSON.parse(new TextDecoder().decode(bytes)), message);
    };
    const pair = Uint8Array.of(11, 12, 13, 0, 40, 8, 0, 199);
    checkError(upload(1, 1, pair), /four bytes/);
    checkError(upload(0, 1, []), /dimensions/);
    checkError(upload(513, 1, []), /dimensions/);
    checkError(wasm.image_download(0), /unknown SDK handle/);
    const sprite = (w, h, bits, order, colors, data) => {
        const ptr = wasm.sdk_request(data.length);
        new Uint8Array(wasm.memory.buffer, ptr, data.length).set(data);
        return wasm.sprite_indexed(w, h, bits, order, colors);
    };
    checkError(sprite(0, 1, 1, 0, 2, pair), /dimensions/);
    checkError(sprite(1, 1, 1, 2, 2, pair), /order/);
    checkError(sprite(1, 1, 5, 0, 2, pair), /bits/);
    checkError(sprite(1, 1, 1, 0, 257, pair), /palette/);
    checkError(sprite(2, 1, 1, 0, 2, pair), /expected 1 byte/);
    checkError(sprite(2, 1, 2, 0, 2, [...pair, 0x30]), /missing palette/);
    for (const order of [0, 1]) {
        assert.equal(sprite(2, 1, 1, order, 2, [...pair, order ? 2 : 64]), 8);
        assert.deepEqual(new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), 8), pair);
    }
    assert.equal(upload(2, 1, pair), 0);
    const full = Uint8Array.from({length: 512 * 512 * 4}, (_, i) => (i * 47 + (i >>> 8)) & 255);
    assert.equal(upload(512, 512, full), 1);
    for (const [id, dims, expected] of [[1, 512 << 16 | 512, full], [0, 2 << 16 | 1, pair]]) {
        assert.equal(wasm.image_download(id), dims);
        const out = new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), expected.length);
        assert.deepEqual(out, expected);
    }
    for (let i = 2; i < 4096; i++) assert.equal(upload(2, 1, pair), i);
    checkError(upload(2, 1, pair), /object limit/);
    assert.equal(sprite(2, 1, 1, 0, 2, [...pair, 64]), 8);
    const decode = data => {
        const ptr = wasm.sdk_request(data.length);
        new Uint8Array(wasm.memory.buffer, ptr, data.length).set(data);
        return wasm.sprite_decode();
    };
    checkError(decode(Buffer.from("BM")), /Incomplete BMP/);
    const bmp = Buffer.from("424d52000000000000004600000028000000050000000200000001000400020000000c0000000000000000000000040000000000000038220c6344c3ff63cfe52063543dfa6305120000000501232fee0001", "hex");
    assert.equal(decode(bmp), 5 << 16 | 2);
    assert.equal(Buffer.from(wasm.memory.buffer, wasm.sdk_response(), 40).toString("hex"),
        "0c2238ffffc344ff20e5cffffa3d54ff20e5cfffffc344ff20e5cfffffc344ff20e5cfffffc344ff");
    bmp.writeUInt32LE(513, 18);
    checkError(decode(bmp), /dimensions/);
    assert.equal(wasm.image_download(0), 2 << 16 | 1);
}
{
    // The preview follows drawing, including writes to an earlier frame.
    // A read, failed operation or new helper frame should not replace it.
    const preview = run(`
        use lantern;
        fn main() -> result<unit> {
            let page = lantern.frame(2, 1)?;
            let tile = lantern.frame(1, 1)?;
            lantern.clear(page, 0x112233);
            lantern.clear(tile, 0x334455);
            lantern.set(page, 1.0, 0.0, 0xabcdef)?;
            let scratch = lantern.frame(3, 1)?;
            let image = lantern.snapshot(tile)?;
            if let ok(_) = lantern.set(tile, 99999.0, 0.0, 0) { return err("coordinate"); }
            return ok(());
        }`);
    assert.equal(preview.status, 0, preview.error || preview.stderr);
    assert.deepEqual([preview.frame.width, preview.frame.height], [2, 1]);
    assert.deepEqual([...preview.frame.data], [17, 34, 51, 255, 171, 205, 239, 255]);
    const second = run('use lantern; fn main() -> result<unit> { let a = lantern.frame(3, 1)?; ' +
        'let b = lantern.frame(4, 2)?; lantern.clear(b, 0); return ok(()); }');
    assert.equal(second.frame?.width, 4, second.error || second.stderr);
}
{
    const r = run(`
        use lantern;
        use std sdl;
        fn main() -> result<unit> {
            let data = hex"e2dd4000e1d557b4";
            if let ok(bad) = image_rgba(4294967298, 1, data) { return err("width wrapped"); }
            if let ok(bad) = image_rgba(1, 1, data) { return err("trailing bytes"); }
            let picture = image_rgba(2, 1, data)?;
            let kept = image_bytes(picture);
            let wide = lantern.frame(1024, 2)?;
            lantern.clear(wide, 0x265781);
            if let ok(bad) = lantern.snapshot(wide) { return err("oversized snapshot"); }
            let strip = lantern.freeze(wide)?;
            let turned = lantern.rotate_sprite(strip, 90.0, "nearest")?;
            let size = lantern.sprite_size(turned);
            if size.x != 2.0 || size.y != 1024.0 { return err("rotation size"); }
            lantern.clear(wide, 0);
            let page = lantern.frame(4, 2)?;
            lantern.draw_tinted(page, strip, sdl.rect(0.0, 0.0, 2, 2), 0xffffffff, "none")?;
            lantern.draw_quad(page, strip, lantern.Vec2(2.0, 0.0), lantern.Vec2(4.0, 0.0),
                              lantern.Vec2(4.0, 2.0), lantern.Vec2(2.0, 2.0))?;
            let painted = lantern.snapshot(page)?;
            if image_bytes(painted) != image_bytes(sdl.surface(4, 2, 0x265781ff)?) { return err("sprite changed"); }
            if kept != data || image_bytes(picture) != data { return err("transfer shared memory"); }
            return ok(());
        }
    `);
    assert.equal(r.status, 0, r.error || r.stderr);
}
const failures = [
    ["const FIRST = 3; const LAST = FRIST;", "did you mean `FIRST`?"],
    ["const LIVES = 3; fn main() { LIVES -= 1; }", "cannot modify constant LIVES"],
    ["const A = B; const B = A;", "cyclic definition"],
    ["const X = ~0 + 1;", "int overflow"],
    ["use std option; fn main() { option.or_else(some(3), |x| some(x)); }", "inline callback must take 0 arguments"],
    ["use std result; fn main() { result.map(ok(3), || 0); }", "inline callback must take 1 argument"],
    ["use std option; fn main() { option.flatten(some(1)); }", "expected option"],
    ["use std result; fn main() { result.and_then(ok(1), |n| n); }", "expected result"],
    ["use std option; fn main() { option.or_else(none(), || 1); }", "expected option"],
    ["use std result; fn main() { result.is_err_and(err(3), |e| e); }", "expected bool"],
    ["use std seq; fn main() { seq.map([1], |x, y| x); }", "inline callback must take 1 argument"],
    ["use std seq; fn main() { seq.map([1], |x| -> int x); }", "inline callback with a return type needs a block"],
    ['use std seq; fn main() { seq.map([1], |x| -> int { return "bad"; }); }', "expected int"],
    ["use std seq; fn main() { seq.map([1], |x| -> int { return list_get([], x)?; }); }", "expected int"],
    ["use std seq; fn main() { let mut a = [2]; seq.map(a, |n| list_pop(a)); }", "immutable binding a"],
    ["use std seq; fn main() { seq.map([1], |x| x); print(x); }", "unknown value x"],
    ["fn main() { if true && let some(x) = some(1) {} else { print(x); } }", "unknown value x"],
    ["fn main() { if let some(n) = some(1) && n > 0 || n < 10 {} }", "put || in parentheses"],
    ["use std seq; fn main() { seq.filter([1], |x| x); }", "expected bool"],
    ['fn main() { print("one",,); }', "expected an expression before ,"],
    ['fn main() { let x = (3,,); }', "expected an expression before ,"],
    ['fn main() { let n = some(1,,); }', "expected ), got ,"],
    ['fn main() { let s = f"{[1, 2]}"; }', "interpolation requires"],
    ['fn main() { let s = f"{true:.2}"; }', "precision needs f32 or f64"],
    ['fn main() { let s = f"{0.0:X}"; }', "formats need int or i64"],
    ['fn main() { let s = f"{7:4096}"; }', "width must be between"],
    ['fn main() { let s = f"{7:4$}"; }', "invalid interpolation format"],
    ['fn main() { let s = f"☀ {unknown}"; }', "unknown value unknown"],
    ['fn main() { let s = f"{text_join(["☀:", "}"], missing)}"; }', "unknown value missing"],
    ['fn main() { let s = f"{text_join(["\\j"], ", ")}"; }', "invalid escape"],
    ['fn main() { let s = f"{}"; }', "expected an expression"],
    ['fn main() { let s = f"{1+}"; }', "before the end of the interpolation field"],
    ['use std text as m; use std math as m; fn main() {}', "duplicate or reserved module alias"],
    ['use lantern as gfx; fn main() { gfx.sketch(1); }', "lantern.sketch expects"],
    ['use lantern; fn draw(lantern.Frame p, lantern.Input e) -> int { return 7; } fn main() -> result<unit> { return lantern.sketch("x", 10, 10, draw); }', "expected fn draw"],
    ['fn main() { let mut xs = [0]; list_swap(xs, 1, 1); }', "list index out of bounds"],
    ['fn main() { let mut xs = [0]; list_split_off(xs, ~0); }', "list index out of bounds"],
    ['fn main() { let mut xs = [[0; 2]; 2]; xs[0][2] += 1; }', "list index out of bounds"],
    ['fn main() { let xs = [true; 2]; xs[0] = false; }', "immutable"],
    ['fn main() { let xs = [true; 16385]; }', "collection is too large"],
    ['fn main() { let xs = [true; 1.0]; }', "expected int"],
    ['fn main() { let s = set_from([1.0]); }', "totally ordered"],
    ['fn main() { let s = set<option<f64>>(); }', "totally ordered"],
    ['fn main() { let m = map<list<f32>, text>(); }', "totally ordered"],
    ['fn main() { let m: set<f32> = set_from(list<f32>()); }', "totally ordered"],
    ['fn main() { let mut xs = [1.0]; list_sort(xs); }', "totally ordered"],
    ['use std seq; fn main() { let n = seq.map(list<int>(), text_join); }', "must take 1 argument"],
    ['use std seq; fn main() { if false { seq.map([1], add); } } fn add(int n, int x) -> int { return n+x; }',
        "callback add must take 1 argument"],
    ['fn main() { match Job::Done { Job::Done {} } } enum Job { Done, Pending(int) }',
        "match needs an unconditional arm for Job::Pending"],
    ['fn main() { match some(Flag::On) { some(Flag::On) {} none() {} } } enum Flag { On, Off }',
        "match needs an unconditional arm for Flag::Off"],
    ['struct Row(int hits); fn main() { let r = Row(2); if false { let a = Row::{hit: 1, ..r}; } }',
        "unknown field hit in Row"],
    ['struct Row(int hits); fn main() { let r = none(); if let some(Row::{hit}) = r {} }',
        "unknown field hit in Row"],
    ['use std seq; fn main() { let n = seq.any([1], int_text); }', "expected bool"],
    ['use std seq; fn main() { let n = seq.find_map([1], int_text); }', "expected option"],
    ['use std seq; fn main() { let n = seq.chunks([1], true); }', "expected int"],
    ['use std seq; fn main() { seq.reduce([3, 1], |a, b| a < b); }', "expected int"],
    ['use std seq; fn main() { seq.rotated([3, 1], 1); }', "expected i64"],
    ['use std seq; fn main() { seq.intersperse([1], "bad"); }', "expected int"],
    ['use std seq; fn main() { seq.lower_bound([1], "bad"); }', "expected int"],
    ['use std seq; fn main() { seq.binary_search([1.0], 1.0); }', "totally ordered"],
    ['use std seq; fn main() { seq.partition_point([1], |n| n); }', "expected bool"],
    ['use std seq; fn main() { seq.merge([1], ["a"]); }', "expected int"],
    ['use std seq; fn main() { seq.merge_by([1], [2], |_| 1.0); }', "totally ordered"],
    ['fn pick<T>(T a, T b) -> T { return a; } fn main() { pick(1, "oops"); }', "expected int"],
    ['fn pick<T>(T a, T b) -> T { return a; } fn main() { pick([some(1)], [some("oops")]); }', "expected int"],
    ['fn bad<T>(T a) -> T { return true; } fn main() { bad(1); }', "expected int"],
    ['fn bad<T>(T a) { let b: T = true; } fn main() { bad(1); }', "expected int"],
    ['fn read<T>(T a, fn() -> T f) -> T { return f(); } fn main() { read(1, || true); }', "expected int"],
    ['fn ord_value<T: ord>(T a) -> T { return a; } fn main() { ord_value(1.0); }', "expected a totally ordered type"],
    // A cached list check must bind each new generic type, including bounds.
    ['fn check<T: ord>(list<T> a) {} fn main() { let a: list<f32> = [1.0, 2.0]; check(a); }', "totally ordered"],
    ['fn check(list<int> a) {} fn main() { let a: list<text> = ["a", "b"]; check(a); }', "expected int"],
    ['fn check<T>(list<T> a, T b) {} fn main() { let a: list<int> = [1, 2]; check(a, "b"); }', "expected int"],
    ['fn check(list<option<int>> a) {} fn main() { let a: list<option<text>> = [none(), some("a")]; check(a); }', "expected int"],
    ['use std grid; fn main() { let b = grid.Grid(8, 8, [true; 64]); grid.flood_fill(b, 0, 0, 1); }', "expected bool"],
    ['use std grid; fn main() { let b = grid.Grid(1, 1, [0]); grid.zip_with(b, b, |x| x); }', "must take 2 arguments"],
    ['use std grid; fn main() { let b = grid.Grid(8, 8, [true; 64]); grid.neighbor_counts(b, 1); }', "expected bool"],
    ['use std grid; fn main() { let b = grid.Grid(8, 8, [1; 64]); grid.routes_to(b, grid.Cell(0, 0)); }', "expected bool"],
    ['use std grid; fn main() { let b = grid.Grid(8, 8, [1; 64]); grid.routes_for(b, grid.Cell(0, 0), |x| x); }', "expected bool"],
    ['use lantern as a; use std grid; fn main() { a.routes_for(grid.Grid(1, 1, [1]), a.GridPoint(0, 0), |x, y| true); }', "must take 1 argument"],
    ['use lantern as a; fn tint(image art) { a.shade(art, |x, y| x + y); } fn main() {}', "must take 3 arguments"],
    ['use lantern; fn paint(image art) { lantern.shade(art); } fn main() {}', "an image and a fragment callback"],
    ['struct X(int a); fn test<T: eq>(T a) -> bool { return a == a; } fn main() { test(X(2)); }', "needs an eq or copy"],
    ['use std seq; fn main() { seq.interleave([1], ["bad"]); }', "expected int"],
    ['use std seq; fn main() { seq.windows([1; 6000], 3000); }', "execution limit"],
    ['use std seq; fn main() { seq.generate(5, |a, b| a); }', "must take 1 argument"],
    ['use std seq; fn main() { let n = seq.map_indexed([1], int_text); }', "must take 2 arguments"],
    ['use std seq; fn main() { seq.try_map_indexed([1], |i| i); }', "must take 2 arguments"],
    ['use std seq; fn main() { seq.try_filter([2], |n| n); }', "expected result"],
    ['use std seq; fn main() { seq.try_find([2], |n| ok(n)); }', "expected bool"],
    ['use std seq; fn main() { seq.try_find_map([2], |n| ok(n)); }', "expected option"],
    ['use std seq; fn main() { seq.try_for_each([2], |n| ok(n)); }', "expected unit"],
    ['use std seq; fn main() { let n = seq.map([1], missing); }', "named function"],
    ['use std seq; fn many(int i) -> list<int> { let mut r = [i]; for j in 0..13 { list_extend(r, r); } return r; } fn main() { let n = seq.flat_map([1,2,3], many); }', "too large"],
    ['fn main() { let mut a = list<int>(); for i in 0..16385 { push(a, i); } }', "collection is too large"],
    ['fn main() { let mut a = list<int>(); push(a, "oops"); }', "expected int"],
    ['fn main() { let mut a = list<int>(); push(a, 5); list_extend(a, ["oops"]); }', "expected int"],
    ['fn main() { let mut a = list<list<int>>(); push(a, [2]); push(a, ["oops"]); }', "expected int"],
    ['fn main() { let x = 0; x += 1; }', "cannot modify immutable binding x"],
    ['fn main() { let x = missing; }', "unknown value missing"],
    ['fn main() { while true {} }', "execution limit"],
    ['fn main() { print(int_text(5 / 0)); }', "division by zero"],
    ['fn main() { print(int_text(0 - 1)); }', "integer overflow"],
    ['fn main() { print(int_text(18446744073709551615 + 1)); }', "integer overflow"],
    ['fn main() { let data = ["ok"]; print(data[2]); }', "index out of bounds"],
    ['fn main() { let data = "雪"; print(data[1..]); }', "UTF-8 boundary"],
    ['fn main() { let text = "雪"; print(text[1..1]); }', "UTF-8 boundary"],
    ['fn main() { main(); }', "call depth"],
    ['use std text; fn main() { print(text.repeat("A", 65536)); }', "output limit"],
    ['use std text; fn main() { print(text.repeat("a", 18446744073709551615)); }', "too large"],
    ['fn main() { print(3); }', "expected text"],
    ['fn main() { let n = "level " + 5; }', "expected text"],
    ['fn main() { let mut n = "level"; n += 5; }', "expected text"],
    ['fn main() { let n = true + false; }', "`+` expects two text values"],
    ['fn main() { let mut n = true; n += false; }', "`+=` expects two text values"],
    ['fn main() { let mut n = "ab"; for i in 0..17 { n += n; } }', "too large"],
    ['fn main() { let mask = true | false; }', "expected int"],
    ['fn main() { let mask = ~1.0; }', "expected int"],
    ['fn main() { let n = 9223372036854775807i64 + 1i64; }', "i64 overflow"],
    ['fn main() { let n = -9223372036854775808i64 % -1i64; }', "i64 overflow"],
    ['fn main() { let n = 1i64 + 1; }', "expected i64"],
    ['fn main() { let n = -1i64 << 1i64; }', "expected int"],
    ['use std csv; fn main() { csv.row([1]); }', "expected text"],
    ['use std csv; fn main() { csv.encode_rows([["x"]], csv.dialect()); }', "expected bytes"],
    ['use std docopt; fn main() { docopt.parse("Usage: x", [1], false, none()); }', "expected text"],
    ['use std sdl; fn main() { sdl.tell(b"file"); }', "expected sdl.Stream"],
    ['use std sdl; fn main() { sdl.finish_audio(sdl.writer()); }', "expected sdl.AudioStream"],
    ['use std sdl; fn main() -> result<unit> { let a = sdl.audio_spec("u8", 1, 8000)?; sdl.remap_audio(b"x", a, [0]); return ok(()); }', "expected i64"],
    ['use std sdl; fn main() { sdl.seek(sdl.writer(), 1, "start"); }', "expected i64"],
    ['use std stats; fn main() { stats.median([1, 2]); }', "expected f64"],
    ['use lantern; fn main() -> result<unit> { let p = lantern.frame(3, 2)?; let s = lantern.sprite(lantern.snapshot(p)?); return lantern.draw_mesh(p, s, [1, 2, 3], [0, 1, 2]); }', "expected sdl.Vertex"],
    ['use std sdl; fn main() -> result<unit> { let p = image_from_pixels(1, 1, [0])?; let v = sdl.vertex(0.0, 0.0, 0.0, 0.0, 0); let x = sdl.geometry(p, p, [v, v, v], ["0"])?; return ok(()); }', "expected int"],
    ['use std sdl; fn main() -> result<unit> { let p = sdl.surface(2, 2, 0)?; let x = sdl.draw_lines(p, [sdl.rect(0.0, 0.0, 1, 1)], 0, "blend")?; return ok(()); }', "expected sdl.Point"],
    ['use std sdl; fn main() -> result<unit> { let p = sdl.surface(2, 2, 0)?; let x = sdl.fill_rects(p, [sdl.point(0.0, 0.0)], 0, "blend")?; return ok(()); }', "expected sdl.Rect"],
    ['use std sdl; fn main() -> result<unit> { let p = sdl.surface(2, 2, 0)?; let x = sdl.blit(p, p, sdl.point(0.0, 0.0), 0, "none")?; return ok(()); }', "expected sdl.Rect"],
    ['use lantern; use std sdl; fn main() -> result<unit> { let p = lantern.frame(2, 2)?; let s = lantern.sprite(lantern.snapshot(p)?); let r = sdl.rect(0.0, 0.0, 1, 1); return lantern.draw_region(p, s, r, r, 0.0, "add"); }', "expected int"],
    ['use std sdl; fn main() -> result<unit> { let s = sdl.audio_spec("u8", 1, 44100)?; sdl.pixel_bytes(1, 1, s); return ok(()); }', "expected sdl.PixelSpec"],
    ['use std sdl; fn main() -> result<unit> { let mut s = sdl.pixel_spec("rgb24", "srgb")?; s.space = 3; sdl.decode_pixels(b"abc", 1, 1, s); return ok(()); }', "expected text"],
    ['use lantern; fn main() { lantern.decode_sprite("a.bmp"); }', "expected bytes"],
    ['use std sdl; fn main() -> result<unit> { let s = sdl.pixel_spec("rgb24", "srgb")?; sdl.index_bytes(1, 1, s); return ok(()); }', "expected sdl.IndexSpec"],
    ['use std sdl; fn main() -> result<unit> { let s = sdl.audio_spec("u8", 1, 44100)?; sdl.pixel_pitch(1, s); return ok(()); }', "expected sdl.PixelSpec"],
    ['use std sdl; fn main() -> result<unit> { let s = sdl.pixel_spec("rgb24", "srgb")?; sdl.pack_rows("abc", 1, 1, 3, s); return ok(()); }', "expected bytes"],
    ['use std sdl; fn main() -> result<unit> { let s = sdl.pixel_spec("rgb24", "srgb")?; sdl.update_pixels(b"abc", 1, 1, s, sdl.point(0.0, 0.0), b"abc", 0); return ok(()); }', "expected sdl.Rect"],
    ['use std sdl; fn main() -> result<unit> { let mut s = sdl.index_spec(1, "lsb")?; s.bits = "2"; sdl.index_bytes(1, 1, s); return ok(()); }', "expected int"],
    ['fn main() { let b = b"A"; b[0] = 0; }', "immutable binding"],
    ['fn main() { let mut b = b""; b[0] = 0; }', "byte index out of bounds"],
    ['fn main() { let mut b = hex"ff"; b[0] += 1; }', "byte value outside 0..=255"],
    ['fn main() { let mut b = b"x"; b[0] = true; }', "expected int"],
    ['fn main() { let mut b = b"x"; b[0..1] = b"y"; }', "cannot assign to a slice"],
    ['use std fs; fn main() { fs.exists(path("hello")); }', "native SDK"],
    ['use rust sample; fn main() {}', "native installation"],
    ['fn main() { spawn print("hi"); }', "scheduler"],
    ['fn main() { constructor(); }', "unknown function constructor"],
    ['fn main() { pritn(7); }', "did you mean `print`?"],
    ['fn glow() {} fn main() { golw(); }', "did you mean `glow`?"],
    ['use lantern as art; fn main() { art.circel(1); }', "did you mean `art.circle`?"],
    ['use lantern; fn main() { lantern.stmap(1); }', "did you mean `lantern.stamp`?"],
    ['use std random as rng; fn main() { rng.int(); }', "rng.int is unavailable in the playground. Use the native SDK."],
    ['fn main() { let players = 2; print(player); }', "did you mean `players`?"],
    ['fn main() { let n = math.sin(0.0); }', "add `use std math;`"],
    ['fn main() { lantern.star(7); }', "add `use lantern;`"],
    ['fn main() { let answer: bool = 1; }', "expected bool"],
    ['use std cli; fn main() { cli.command("tool", "", "", [1]); }', "expected cli.Argument"],
    ['use std cli; fn main() { cli.choices(cli.flag("a","",""), [path("hello")]); }', "expected text"],
    ['use std qr; fn main() { qr.level("bad"); }', "expected qr.Code"],
    ['use std color; fn main() { color.gradient([1], "rgb"); }', "expected color.Value"],
    ['use std color; fn main() { color.paint("x", some(1), none(), "off", false, false, false); }', "expected color.Value"],
    ['use std color; fn main() { color.random("rgb"); }', "native SDK"],
    ['use std hash; fn main() { hash.digest(b"test"); }', "expected hash.Blake3"],
    ['use std hash; fn main() { for i in 0..4100 { hash.blake3(); } }', "object limit"],
    ['use lantern; fn main() { lantern.pixel_art(["0"], ["red"]); }', "expected int"],
    ['use lantern; fn main() { lantern.pixel_art([0], [0]); }', "expected text"],
    ['use lantern; fn main() { lantern.animate(["x"], 1.0, 2.0); }', "expected lantern.Sprite"],
    [" ".repeat(32769), "32 KiB"],
];
for (const [source, expected] of failures) {
    const actual = run(source);
    assert.ok(actual.error?.includes(expected), [source.slice(0, 200), actual.error, expected].join(" "));
}

// A session owns the current game until termination, disposal, failure or
// loading the next program. Keep input and effects tied to one callback.
function testLivePrograms() {
    const captured = createRunner();
    const source = fs.readFileSync(path.join(__dirname, "../programs/lantern/lantern_captures.rv"), "utf8");
    require("./lantern_captures.cjs")(args => {
        const first = captured({binary, source, args, stdin: ""});
        return {first, step: devices => captured({type: "step", devices})};
    });
    require("./lantern_history.cjs")((name, args) => {
        const run = createRunner();
        const file = name === "pocket" ? "docs/tutorials/pocket_pixels.rv" : "examples/lantern/parade.rv";
        const source = fs.readFileSync(path.join(__dirname, "../..", file), "utf8");
        const first = run({binary, source, args, stdin: ""});
        assert.ok(first.game, first.error || first.stderr);
        return {step: devices => run({type: "step", devices})};
    });
    {
        const garden = createRunner();
        const source = fs.readFileSync(path.join(__dirname, "../../examples/lantern/terrarium.rv"), "utf8");
        const first = garden({binary, source, args: [], stdin: ""});
        require("./terrarium.cjs")({first, step: devices => garden({type: "step", devices})});
    }
    for (const flags of [[], ["--silent"]]) {
        const parade = fs.readFileSync(path.join(__dirname, "../../examples/lantern/parade.rv"), "utf8");
        const invalid = run(parade, [...flags, "80D8", "41A2"]);
        assert.equal(invalid.status, 1, invalid.error);
        assert.match(invalid.stderr, /Choose just one postcard code/);
    }
    const session = createRunner();
    const start = source => session({binary, source, args: [], stdin: ""});
    const step = devices => session({type: "step", devices});
    const generic = start(`
        use lantern;
        struct Seed(text name);
        fn draw<State>(lantern.Frame page, lantern.Input event, State value) -> result<option<State>> {
            if event.frame == 1 { print("two frames"); }
            lantern.clear(page, 0xff2077);
            return ok(some(value));
        }
        fn main() -> result<unit> {
            return lantern.run(lantern.window("Generic", 16, 12), Seed("rain"), draw);
        }`);
    assert.ok(generic.game, generic.error || generic.stderr);
    assert.equal(step({}).stdout, "two frames\n");
    // Hold the playhead still so the frame depends only on the melody.
    // A right shift by touch must undo a left shift from the keyboard.
    const garden = start(fs.readFileSync(path.join(__dirname, "../../docs/tutorials/garden.rv"), "utf8"));
    assert.equal(garden.stdout, "240\n", garden.error || garden.stderr);
    const pixels = devices => {
        const result = step(devices);
        assert.ok(result.game, result.error || result.stderr);
        return Buffer.from(result.frame.data);
    };
    const paused = pixels({keys: ["Space"]});
    const left = pixels({keys: ["Q"]});
    assert.ok(!paused.equals(left));
    assert.ok(paused.equals(pixels({leftPressed: true, x: 246, y: 163})));
    assert.ok(left.equals(pixels({leftPressed: true, x: 219, y: 163})));
    assert.ok(paused.equals(pixels({keys: ["E"]})));
    const game = (body, options = "w.audio = true;", initial = "0") => `
        use lantern;
        fn update(lantern.Frame page, lantern.Input event, int score) -> result<option<int>> {
            ${body}
            return ok(some(score + 1));
        }
        fn main() -> result<unit> {
            let mut w = lantern.window("Test", 16, 12);
            ${options}
            return lantern.run(w, ${initial}, update);
        }`;
    const bindings = "use lantern; struct Button(int custom); fn action() -> int { return 4; } " +
        game(`
            if action() != Button(4).custom { return err("application namespace"); }
            let boost = lantern.action(event, ["Space", "South", "Tap"])?;
            let stop = lantern.action(event, ["S", "MouseRight"])?;
            if boost.pressed { print("start"); }
            if boost.released { print("end"); }
            if lantern.axis(stop, boost) > 0.0 { print("forward"); }
            if let some(name) = lantern.first_pressed(event) { print(name); }
            if score == 0 {
                print(lantern.action_prompt(["Space", "South", "Tap"], "ps5")?);
                let err(bad) = lantern.action(event, ["Spcae"]) else { return err("bad key"); };
                let empty = list<text>();
                let err(blank) = lantern.action(event, empty) else { return err("empty"); };
            }
        `).replace("use lantern;", "");
    const prompt = "Space / Cross / Tap\n";
    assert.equal(start(bindings).stdout, prompt);
    const key = prompt + "start\nforward\nSpace\n";
    assert.equal(step({keys: ["Space"]}).stdout, key);
    const both = key + "forward\nSouth\n";
    assert.equal(step({keys: ["Space"], pad: {buttons: [true]}}).stdout, both);
    assert.equal(step({pad: {buttons: [true]}}).stdout, both + "forward\n");
    const noneHeld = both + "forward\nend\n";
    assert.equal(step({}).stdout, noneHeld);
    const quickTap = noneHeld + "start\nend\nTap\n";
    assert.equal(step({leftPressed: true, leftReleased: true}).stdout, quickTap);
    assert.equal(step({keys: ["Space", "S"], left: true}).stdout, quickTap + "start\nS\n");
    assert.match(start('fn main() { lantern.Button(false, false, false); }').error, /import|expected|lantern/);
    assert.match(start('use lantern; fn main() { sdl.gamepad_label("ps5", "South"); }').error,
        /import|expected|sdl/);
    const program = game(`
        if event.frame != score { return err("state"); }
        if event.frame == 0 { lantern.set_text_input(event, true)?; }
        if lantern.pressed(event, "A") { print("pressed"); }
        if lantern.released(event, "A") { print("released"); }
        if event.text != "" { print(event.text); }
        if event.left_pressed { print("down"); }
        if event.left_released { print("up"); }
        if event.clicked && event.mouse_x == 3.0 { print("click"); }
        if lantern.gamepad_pressed(event, "South") { print("button"); }
        if lantern.gamepad_released(event, "South") { print("disconnect"); }
        if lantern.gamepad_pressed(event, "LeftStickRight") { print("stick"); }
        if lantern.gamepad_pressed(event, "RightTrigger") { print("trigger"); }
        if lantern.movement(event).x == 1.0 { print("right"); }
        if event.gamepad {
            lantern.tone(event, 440.0, 0.25, 0.125)?;
            lantern.noise(event, 0.125, 0.25, 4294967299)?;
        }
        if lantern.pressed(event, "Escape") { return ok(none()); }
    `);
    const first = start(program);
    assert.equal(first.game?.number, 0, first.error);
    assert.equal(first.game.text, true);
    assert.deepEqual(first.effects, [{kind: "text", enabled: true}]);
    const pad = {buttons: [true], axes: [1, 0, 0, 0, -1, 0.8]};
    const a = step({pad, keys: ["A"], text: "雪", left: true});
    assert.equal(a.stdout, "pressed\n雪\ndown\nbutton\nstick\ntrigger\n");
    assert.equal(a.effects.length, 1);
    const burst = a.effects[0];
    assert.equal(burst.kind, "stereo");
    assert.equal(burst.segment, 735);
    assert.equal(burst.data.length, 2 * burst.segment);
    assert.ok(burst.data.every((value, i) => value === burst.data[i ^ 1]));
    // The first tone sample is zero. The noise seed wraps to 3.
    const sample = Math.fround((24675 / 32768 - 1) * 0.25 * Math.fround(0.7));
    assert.equal(burst.data[0], sample);
    assert.equal(step({pad, keys: ["A"], left: true}).stdout, a.stdout);
    const b = step({pad, clicked: true, x: 3});
    assert.equal(b.stdout, a.stdout + "released\nup\nclick\nright\n");
    assert.equal(step({}).stdout, b.stdout + "disconnect\n");
    const tap = step({pressed: ["A"], released: ["A"], leftPressed: true, leftReleased: true});
    assert.equal(tap.stdout, b.stdout + "disconnect\npressed\nreleased\ndown\nup\n");
    // Two updates have elapsed since the last button event. The
    // quarter-second burst spans fifteen 60 Hz updates, including its start.
    for (let update = 3; update < 15; update++) {
        const tail = step({}).effects;
        assert.equal(tail.length, 1);
        assert.equal(tail[0].segment, 735);
        assert.equal(tail[0].data.length, 1470);
        assert.ok(tail[0].data.some(value => value !== 0), `unexpected silence on update ${update}`);
    }
    assert.deepEqual(step({}).effects, []);
    const exit = step({keys: ["Escape"]});
    assert.equal(exit.game, undefined);
    assert.equal(exit.status, 0);
    assert.match(step({}).error, /stopped/);
    assert.equal(start(program).stdout, "");
    assert.equal(start('fn main() { print("reset"); }').stdout, "reset\n");
    assert.match(step({}).error, /stopped/);
    assert.equal(start(program).game.number, 0);
    session({type: "dispose"});
    assert.match(step({}).error, /stopped/);
    const failed = (source, message) => {
        const result = start(source);
        assert.equal(result.game, undefined, message);
        assert.match(result.error || result.stderr, message);
        assert.match(step({}).error, /stopped/);
    };
    const sketch = `use lantern as pen;
        fn draw(pen.Frame page, pen.Input event) -> result<unit> {
            print(f"{event.frame} {event.elapsed}");
            return pen.backdrop(page, 0x804020, 0xffeef0);
        }
        fn main() -> result<unit> { return pen.sketch("Postcard", 16, 12, draw); }`;
    const postcard = start(sketch);
    assert.equal(postcard.stdout, "0 0.0\n", postcard.error);
    assert.equal(postcard.game.title, "Postcard");
    const escaped = step({pressed: ["Escape"]});
    assert.equal(escaped.stdout, postcard.stdout);
    assert.deepEqual(escaped.frame, postcard.frame);
    assert.equal(escaped.game, undefined);
    const chooseSketch = sketch.replace(/return pen.sketch.*;/, `
        if false { err("no window") } else if true {
            match some("Postcard") {
                some(title) { pen.sketch(title, 16, 12, draw) }
                none() { ok(()) }
            }
        } else { ok(()) }`);
    const chosen = start(chooseSketch);
    assert.equal(chosen.game?.title, "Postcard", chosen.error);
    assert.deepEqual(chosen.frame, postcard.frame);
    failed(sketch.replace(/return (pen.sketch.*);/, 'let result = if true { let x = 1; $1 } else { ok(()) }; result'),
        /last expression in main/);
    const ticks = JSON.stringify({version: 1, frames: [{dt: 0.25}, {dt: 0.125}, {}]});
    assert.equal(session({binary, source: sketch, args: [], stdin: "", replay: ticks}).stdout, "0 0.0\n");
    assert.equal(step({}).stdout, "0 0.0\n1 0.25\n");
    assert.equal(step({}).stdout, "0 0.0\n1 0.25\n2 0.375\n");
    session({binary, source: sketch, args: [], stdin: "", record: true});
    assert.equal(step({dt: 0.25}).recorded.dt, 0.25);
    assert.equal(step({dt: 0.125}).recorded.dt, 0.125);
    assert.match(step({dt: 0.75}).stdout, /3 0.391666/);
    assert.equal(step({dt: 70}).recorded.dt, 60);
    assert.equal(step({dt: -2}).recorded.dt, 0);
    assert.equal(start(sketch).stdout, "0 0.0\n");
    failed(sketch.replace(/return pen.backdrop.*;/, 'return err("out of paint");'), /out of paint/);
    const brush = `use lantern as pen;
        fn main() -> result<unit> {
            let inks = [0x804020, 0xffeef0];
            return pen.sketch("Brush", 16, 12, |paper, e| pen.backdrop(paper, inks[e.frame % 2], inks[1]));
        }`;
    const painted = start(brush);
    assert.equal(painted.game?.title, "Brush", painted.error);
    assert.deepEqual(painted.frame, postcard.frame);
    assert.notDeepEqual(step({}).frame, painted.frame);
    assert.deepEqual(step({}).frame, painted.frame);
    failed(brush.replace(/pen.backdrop.*?\]\)/, "ok(42)"), /expected unit/);
    failed(brush.replace("|paper, e|", "|paper|"), /inline callback must take 2 arguments/);
    const countdown = `use lantern;
        fn main() -> result<unit> {
            let stop = 2;
            return lantern.run(lantern.window("Watch", 8, 8), 0,
                |_, _, n| if n < stop { ok(some(n + 1)) } else { ok(none()) });
        }`;
    assert.equal(start(countdown).game?.number, 0);
    assert.equal(step({}).game?.number, 1);
    assert.equal(step({}).game, undefined);
    failed(countdown.replace("some(n + 1)", 'some("bad")'), /expected int/);
    const chooseGame = countdown.replace(/return (lantern.run[^;]*);/, 'return if true { $1 } else { ok(()) };');
    assert.equal(start(chooseGame).game?.number, 0);
    assert.equal(step({}).game?.number, 1);
    assert.equal(step({}).game, undefined);
    failed(game('lantern.tone(event, 440.0, 0.2, 0.1)?;', ""), /window.audio/);
    const clip = 'let clip = lantern.note("sine", "D5", 0.02)?; ';
    failed(game(clip + "lantern.play(event, clip)?;", ""), /window.audio/);
    failed(game(clip + "for i in 0..33 { lantern.play(event, clip)?; }"), /32 simultaneous voices/);
    failed(game('lantern.melody("bell", "A3 B9", 120)?;'), /Beat 2/);
    failed(game('lantern.pcm(hex"0000c07f", "f32le", 1, 44100)?;'), /non-finite/);
    failed(game('lantern.sound(b"not a wave")?;'), /WAVE/);
    failed(game('lantern.measure_label("!", lantern.typeface("missing", 1))?;'), /unknown Lantern font/);
    // Two mono samples per clip, +0.5 then -0.5. Exercise every WAVE
    // encoding, channel duplication and loop boundaries without an audio device.
    function wave(bits, real, hex) {
        const data = Buffer.from(hex, "hex");
        const h = Buffer.alloc(44);
        h.write("RIFF");
        h.writeUInt32LE(36 + data.length, 4);
        h.write("WAVEfmt ", 8);
        h.writeUInt32LE(16, 16);
        h.writeUInt16LE(real ? 3 : 1, 20);
        h.writeUInt16LE(1, 22);
        h.writeUInt32LE(44100, 24);
        h.writeUInt32LE(44100 * bits / 8, 28);
        h.writeUInt16LE(bits / 8, 32);
        h.writeUInt16LE(bits, 34);
        h.write("data", 36);
        h.writeUInt32LE(data.length, 40);
        return 'let mut sample = lantern.sound(hex"' + h.toString("hex") + hex + '")?; ' +
            'sample.looping = true; lantern.play(event, sample)?;';
    }
    const edits = run(`
        use lantern;
        fn main() -> result<unit> {
            let base = lantern.note("bell", "A3", 1.0)?;
            for i in 0..4250 {
                let cut = lantern.sound_slice(base, i, i + 2)?;
            }
            let err(e) = lantern.sound_wav(base) else { return err("accepted a long WAV"); };
            let edge = lantern.sound_slice(base, 0, 32757)?;
            write_bytes("edge.wav", lantern.sound_wav(edge)?);
            return ok(());
        }`);
    assert.equal(edits.status, 0, edits.error || edits.stderr);
    assert.equal(edits.file.data.length, 131072);
    // A slice of a slice keeps its start and wraps at its own end.
    const nested = start(game(`
        let source = lantern.pcm(hex"000000100020004000c00060", "s16le", 1, 44100)?;
        let inner = lantern.sound_slice(source, 1, 5)?;
        let mut cut = lantern.sound_slice(inner, 2, 4)?;
        cut.looping = true;
        lantern.play(event, cut)?;`, "w.audio = true; w.volume = 1.0;"));
    assert.equal(nested.game?.number, 0, nested.error);
    const track = nested.effects.find(e => e.kind === "stereo").data;
    assert.ok(track.length > 16 && track.every((v, i) => v === (i % 4 < 2 ? 0.5 : -0.5)));
    for (const source of [wave(8, false, "c040"), wave(16, false, "004000c0"), wave(24, false, "0000400000c0"),
        wave(32, false, "00000040000000c0"), wave(32, true, "0000003f000000bf")]) {
        const result = start(game(source, "w.audio = true; w.volume = 1.0;"));
        assert.equal(result.game?.number, 0, result.error);
        const stereo = result.effects.find(e => e.kind === "stereo");
        assert.ok(stereo.data.length > 16);
        assert.ok(stereo.data.every((value, i) => value === (i % 4 < 2 ? 0.5 : -0.5)));
    }
    failed(game(wave(32, true, "0000c07f")), /non-finite/);
    failed(game("lantern.tone(event, 0.0, 1.0, 1.0)?;"), /frequency/);
    failed(game("lantern.noise(event, 3.0, 0.1, 7)?;"), /seconds/);
    failed(game("for i in 0..65 { lantern.tone(event, 400.0, 1.0, 1.0)?; }"), /64 effects/);
    failed(game("while true {}"), /execution limit/);
    failed(game("", "w.fps = 0;"), /fps/);
    failed(game("", "w.capture_mouse = true;"), /native/);
    failed(game("", "w.volume = 1.5;"), /volume/);
    failed(game("", "", "false"), /expected int/);
    failed(game("").replace("0, update", "0, main"), /callback main must take 3 arguments, got 0/);
    failed(game("").replace("lantern.Frame page", "int page"), /expected fn update/);
    failed(game("").replace("return lantern.run", "let answer = lantern.run"), /use return lantern.run/);
    assert.equal(start(`
        use lantern;
        fn step(lantern.Frame page, lantern.Input event, option<lantern.Input> old)
                -> result<option<option<lantern.Input>>> {
            if let some(previous) = old { lantern.set_text_input(previous, true)?; }
            return ok(some(some(event)));
        }
        fn main() -> result<unit> {
            return lantern.run(lantern.window("Input", 16, 16), none(), step);
        }
    `).game?.number, 0);
    assert.match(step({}).stderr, /finished frame/);
}
testLivePrograms();

for (const name of ["contacts", "controls", "focus"]) {
    require("./" + name + ".cjs")(options => {
        const session = createRunner();
        const source = fs.readFileSync(path.join(__dirname, "../programs/lantern", name + ".rv"), "utf8");
        const first = session({binary, source, args: [], stdin: "", ...options});
        return {first, step: devices => session({type: "step", devices})};
    });
}

function replayTests() {
    const session = createRunner();
    const source = fs.readFileSync(path.join(__dirname, "../programs/lantern/replay.rv"), "utf8");
    const tape = fs.readFileSync(path.join(__dirname, "../programs/lantern/replay.json"), "utf8");
    const play = replay => session({binary, source, replay, args: [], stdin: ""});
    // The tape contains a multibyte text event. One more space passes a
    // UTF-16 code-unit check while exceeding the wire budget by one byte.
    const limit = 2 * 1024 * 1024;
    const exact = tape + " ".repeat(limit - Buffer.byteLength(tape, "utf8"));
    assert.ok(exact.length < limit);
    for (const [bad, problem] of [
        ["{", /invalid Lantern replay/],
        [" ".repeat(limit + 1), /exceeds 2 MiB/],
        [exact + " ", /exceeds 2 MiB/],
        [tape.replace('"version": 1', '"version": "one"'), /invalid Lantern replay.*\$\.version/],
        [tape.replace('"version": 1', '"version": 1, "version": 1'), /\$\.version.*duplicate field/],
        [tape.replace('"ticks": 2', '"ticks": 2, "ticks": 1'), /frames\[0\]\.ticks.*duplicate field/],
        [tape.replace('"version": 1', '"version": 9'), /version/],
        [tape.replace('"width": 32', '"width": 10'), /dimensions/],
        [tape.replace("ticks", "tickz"), /unknown field/],
        [tape.replace('"ticks": 2', '"ticks": "two"'), /invalid Lantern replay.*frames\[0\]\.ticks/],
        [tape.replace('"ticks": 2', '"ticks": 0'), /ticks/],
        [tape.replace('"ticks": 2', '"ticks": 36000'), /36000/],
        [tape.replace('"W"', '"Foo"'), /unknown key/],
        [tape.replace('"W"', '"W", "W"'), /duplicate key/],
        [tape.replace('"Backspace"', '"Backspace", "Backspace"'), /duplicate key/],
        [tape.replace('"clicked": true', '"clicked": false'), /clickedAt/],
        [tape.replace("0.75", "1.75"), /axes/],
        [tape.replace("0.25", "-0.25"), /seconds/],
    ]) {
        assert.match(play(bad).error, problem);
    }
    const result = play(exact);
    assert.equal(result.game?.replay, 4, result.error || result.stderr);
    // Held device input is ignored throughout playback.
    for (let i = 1; i < 4; i++) {
        const reply = session({type: "step", devices: {keys: ["Escape"]}});
        assert.equal(reply.game?.number, i === 3 ? undefined : i);
        assert.equal(reply.stdout, i === 3 ? "recorded input\n" : "");
        assert.equal(reply.stderr, "");
    }
    const glow = fs.readFileSync(path.join(__dirname, "../../docs/tutorials/glow.rv"), "utf8");
    const record = session({binary, source: glow, args: [], stdin: "", record: true});
    const next = session({type: "step", devices: {keys: ["Right"], text: "ignored", dt: 0.05}});
    assert.equal(next.recorded.text, undefined);
    assert.deepEqual(next.recorded.keys, ["Right"]);
    const replay = JSON.stringify({version: 1, frames: [record.recorded, next.recorded]});
    session({binary, source: glow, args: [], stdin: "", replay});
    assert.deepEqual(session({type: "step"}).frame, next.frame);
}
replayTests();

function jumpCourse(session, item, previews) {
    let reply = session({binary, source: item.source, args: [], stdin: "", replay: item.exampleReplay});
    assert.equal(reply.game?.replay, 1026, reply.error || reply.stderr);
    const sounds = [];
    for (let index = 0; index < 1026; index++) {
        if (index) reply = session({type: "step"});
        assert.equal(reply.status, 0, reply.error || reply.stderr);
        if (reply.effects.length) sounds.push(index);
        if ([72, 124, 608, 1025].includes(index)) {
            const {data, width, height} = reply.frame;
            previews.push({index, width, height, rgba: Buffer.from(data).toString("base64"),
                replay: item.exampleReplay, stdout: reply.stdout});
        }
    }
    // After the first jump the fish swims back across the same hoop.
    // No second point or note should be awarded on the way forward.
    const starts = [78, 107, 302, 331, 526, 555, 753, 782, 977, 1006];
    assert.deepEqual(sounds, starts.flatMap((start, i) =>
        Array.from({length: Math.min(i % 2 ? 22 : 6, 1026 - start)}, (_, n) => start + n)));
    assert.equal(reply.stdout, item.goal);
    assert.equal(reply.game, undefined);
}

function playExample(session, item, previews) {
    let reply = session({binary, source: item.source, args: [], stdin: "", replay: item.exampleReplay});
    const cues = [];
    assert.equal(reply.game?.replay, 268, reply.error || reply.stderr);
    for (let index = 0; index < 268; index++) {
        if (index) reply = session({type: "step", devices: {keys: ["Escape"]}});
        assert.equal(reply.status, 0, reply.error || reply.stderr);
        if (reply.effects.length) cues.push([index, reply.effects.length]);
        if ([8, 42, 171, 214, 267].includes(index)) {
            const {data, width, height} = reply.frame;
            previews.push({index, width, height, rgba: Buffer.from(data).toString("base64"),
                replay: item.exampleReplay, stdout: reply.stdout});
        }
    }
    // The three final notes share one stereo output.
    const starts = [8, 42, 83, 118, 171, 214];
    assert.deepEqual(cues, starts.flatMap(start =>
        Array.from({length: start === 214 ? 268 - start : 20}, (_, n) => [start + n, 1])));
    assert.equal(reply.game, undefined);
    assert.equal(reply.stdout, item.goal);
    // Play to the end again, then start over with Return.
    const longer = JSON.parse(item.exampleReplay);
    longer.frames.push({keys: ["Return"]});
    session({binary, source: item.source, args: [], stdin: "", replay: JSON.stringify(longer)});
    for (let n = 1; n <= 268; n++) reply = session({type: "step"});
    const {data, width, height} = reply.frame;
    const center = (13 * width + 15) * 4;
    assert.deepEqual(Array.from(data.subarray(center, center + 4)), [32, 31, 67, 255]);
    previews.push({index: 268, width, height, rgba: Buffer.from(data).toString("base64"),
        replay: JSON.stringify(longer), stdout: reply.stdout});
}

const results = JSON.parse(fs.readFileSync(0, "utf8")).map(item => {
    const assets = (item.files || []).map(([name, data]) =>
        [Buffer.from(name, "base64").toString(), Buffer.from(data, "base64")]);
    if (item.live) {
        const session = createRunner();
        const output = session({binary, source: item.source, assets, args: item.args || [], stdin: item.stdin || ""});
        const previews = [];
        let result = output;
        for (let index = 0; index <= 42; index++) {
            if (index) result = session({type: "step", devices: {}});
            assert.equal(result.game?.number, index, item.id + " " + (result.error || result.stderr));
            const {data, width, height} = result.frame;
            if ([0, 17, 42].includes(index)) {
                previews.push({index, width, height, rgba: Buffer.from(data).toString("base64")});
            }
            // Simulate the browser transfer list, including detachment.
            structuredClone(data, {transfer: [data.buffer]});
        }
        if (item.id === "loop") {
            require("./loop_lab.cjs")({first: output, step: devices => session({type: "step", devices})});
        }
        if (item.id === "aurora") {
            const play = createRunner();
            const first = play({binary, source: item.source, assets, args: ["--silent"], stdin: ""});
            require("./aurora.cjs")({first, step: devices => play({type: "step", devices})});
        }
        if (item.id === "cove") playExample(session, item, previews);
        if (item.id === "sunskip") jumpCourse(session, item, previews);
        const checkpoints = {
            pearlight: [16, 50, 75, 80, 103, 120, 213, 230, 430, 570],
            rose: [36, 52, 75, 93, 123, 160, 178],
            mail: [32, 47, 88, 109, 168, 209, 225],
            carp: [21, 34, 49, 66, 67, 115, 131],
            stack: [14, 20, 53, 81, 121, 139, 146],
            honey: [12, 28, 44, 64, 71, 97, 128, 142, 169],
            peaks: [15, 24, 33, 48, 58, 72, 96],
            parade: [10, 17, 27, 38, 55, 56, 63, 68, 78],
            jelly: [10, 19, 28, 46, 59, 79, 108, 117, 128, 164, 173],
            terrarium: [7, 16, 18, 24, 25, 35, 44, 53, 62, 78],
            lily: [16, 21, 24, 33, 44, 48, 74, 88, 115, 122],
            lens: [13, 16, 22, 29, 49, 57, 68, 96, 102, 122],
            night: [7, 13, 33, 42, 64, 102, 125, 131],
            tea: [18, 19, 35, 36, 49, 72, 73, 81, 103, 154],
            aurora: [7, 23, 32, 35, 43, 50, 58, 85, 95, 101, 111, 114],
            loop: [5, 13, 25, 30, 48, 55, 66, 69, 82],
            pocket: [16, 25, 32, 39, 45, 57],
        };
        if (Object.hasOwn(checkpoints, item.id)) {
            const replay = item.exampleReplay;
            let shot = session({binary, source: item.source, assets, args: [], stdin: "", replay});
            const count = shot.game?.replay;
            const selected = checkpoints[item.id];
            assert.ok(count > selected.at(-1), shot.error || shot.stderr);
            for (let index = 0; index < count; index++) {
                if (index) shot = session({type: "step"});
                assert.ok(shot.frame, shot.error || shot.stderr);
                if (item.id === "loop") assert.equal(!!shot.file, index === 82);
                if (index === count - 1 || selected.includes(index)) {
                    const {data, width, height} = shot.frame;
                    previews.push({index, width, height, stdout: shot.stdout, replay, rgba: Buffer.from(data).toString("base64")});
                }
            }
            assert.equal(shot.stdout, item.goal);
            assert.equal(shot.game, undefined);
            if (item.id === "pocket") {
                const pixel = index => {
                    const sample = previews.find(p => p.index === index);
                    return Buffer.from(sample.rgba, "base64").readUInt32BE((110 * sample.width + 100) * 4);
                };
                assert.deepEqual([0,16,25,32,39,45].map(pixel),
                    [0xff764bff,0xffefbdff,0xff764bff,0xffefbdff,0xff764bff,0x26cbbaff]);
                const icon = run("use lantern; use std sdl; fn main() -> result<unit> {" + shot.stdout +
                    "let page = lantern.frame(16,16)?; lantern.clear(page,0x112233);" +
                    "lantern.blit(page,icon,0.0,0.0,16,16)?; return ok(()); }");
                assert.ok(icon.frame, icon.error || icon.stderr);
                assert.deepEqual([...icon.frame.data.slice(0,8)], [17,34,51,255,21,54,74,255]);
            }
        }
        if (item.id === "kingfisher") {
            const frames = [{}, {keys: ["Space"]}, {left: true}, {pad: {buttons: ["South"]}}];
            const replay = JSON.stringify({version: 1, frames});
            const inks = [[255,235,180], [255,216,162], [255,241,197], [255,235,180]];
            for (let index = 0; index < frames.length; index++) {
                const reply = index ? session({type: "step"}) : session({binary, source: item.source, replay, args: [], stdin: ""});
                assert.ok(reply.frame, reply.error || reply.stderr);
                const {data, width, height} = reply.frame;
                const sample = (50 * width + 110) * 4;
                assert.deepEqual([...data.slice(sample, sample + 3)], inks[index]);
                if (index) previews.push({index, width, height, replay, rgba: Buffer.from(data).toString("base64")});
            }
        }
        return {...output, frame: undefined, previews};
    }
    const result = execute({binary, source: item.source, assets, args: item.args || [], stdin: item.stdin || ""});
    if (result.error) throw Error(item.id + " failed: " + result.error);
    if (result.frame) {
        const {width, height, data} = result.frame;
        result.previews = [{index: 0, width, height, rgba: Buffer.from(data).toString("base64")}];
        delete result.frame;
    }
    return result;
});
process.stdout.write(JSON.stringify(results));
