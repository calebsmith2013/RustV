# SPDX-License-Identifier: GPL-3.0-only
"""Array dimensions, static bounds and layout must agree in each compiler."""
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run as execute

SENSOR = ROOT / "examples/sensor_peaks.rv"
BAD = [
    (SENSOR.read_text(encoding="utf-8").replace(", -19i16", ""), "expected array length 3, found 2"),
    ('fn a() { let v: array<int, 2> = array[1]; }', 'expected array length 2, found 1'),
    ('fn a() { let v: array<int, 2> = array["a", "b"]; }', 'expected `int`, found `text`'),
    ('fn a() { let v = array<int, 2>[1]; }', 'expected 2 array elements'),
    ('fn a() { let v = array[1, "hi"]; }', 'expected `int`, found `text`'),
    ('fn a() { let v = array[1,2][2]; }', 'array index 2 is out of bounds'),
    ('const N=2; fn a() { let mut v = array[1,2]; v[N]=0; }', 'array index 2 is out of bounds'),
    ('fn a(int n) { let v = array[1; n]; }', 'constant int', 'n'),
    ('fn a() { let v = array[1; false]; }', 'constant int', 'false'),
    ('fn a(array<int, 1 / 0> v) {}', 'division by zero'),
    ('fn a(array<int, 2i8> v) {}', 'constant int'),
    ('fn a(array<int, 4294967296> v) {}', 'array length exceeds', '4294967296'),
    ('fn a() { let v = array[]; }', 'cannot infer a complete type'),
    ('struct Loop(array<Loop, 1> data);', 'recursive value has no finite size'),
    ('fn a() { let values = array[1]; let x = array_get(values, ""); }', 'expected `int`, found `text`'),
    ('fn f<T>(array<T,2> v)->T { v[0] } fn a() { let n = f(array[1,2,3]); }', 'expected array length 2, found 3'),
    ('fn a() { let x = array_len(42); }', 'expected `array<'),
    ('fn a() { let x = array_len::<int,int>(array[42]); }', 'constant int', 'int'),
    ('fn a() { array_get::<int, 2>(array[1], 0); }', 'expected array length 2, found 1'),
    ('fn a() { array_to_list::<_, (1/0)>(array[1]); }', 'division by zero'),
    ('fn a(int n) { array_len::<_, n>(array[1]); }', 'constant int', 'n'),
    ('fn a() { array_len::<int>(array[1]); }', 'element type and a constant length', '>'),
    ('fn a() { array_len::<int, 4294967296>(array[1]); }', 'array length exceeds', '4294967296'),
    ('fn a() { array_len::<int, >(array[1]); }', 'constant int', '>'),
    ('fn a() { let f: fn(array<int, 3>) -> int = array_len::<int, 2>; }', 'expected array length'),
    ('fn a(array<int, > xs) {}', 'constant int'),
    ('fn a() { let xs = array[1; 3 - 4]; }', 'overflow'),
    ('fn a() { let xs = array[1, 2; 3]; }', 'one value before'),
    ('fn a() { let xs: array<int, 2> = [1, 2]; }', 'found `list<int>`'),

]

with TemporaryDirectory(prefix="RustV array sizes ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/arrays.rv", "once\n22 255 xy\n")
    # Exercise the published example with negative readings and an exact tie.
    output = "freezer -14 above limit\nhumidity 45 within limit\n"
    program(work, SENSOR, output, fallible=False)
    guide = (ROOT / "docs/language.md").read_text(encoding="utf-8")
    assert f"rustv run examples/sensor_peaks.rv\n```\n\n```text\n{output}```" in guide
    file = work / "array.rv"
    file.write_text((ROOT / "tests/arrays.rv").read_text())
    for stage in STAGES:
        subprocess.run([stage, "fmt", file], check=True)
        subprocess.run([stage, "fmt", "--check", file], check=True)
        subprocess.run([stage, "check", "--fast", file], check=True)
    assert "(8 >> 2)> =" in file.read_text()
    file.write_text(r'''use std json;
json struct Frame(array<u8, 3> rgb);
fn main() -> result<unit> {
    let frame: Frame = json.decode("{\"rgb\":[0,1,255]}")?;
    let bad: result<array<int, 3>> = json.decode("[1,2]");
    if is_ok(bad) { return err("accepted a short array"); }
    print(json.encode_record(frame)?);
    let long: array<u16, 40> = array[0u16; 40];
    let again: array<u16, 40> = json.decode(json.encode_record(long)?)?;
    if again != long { return err("large array"); }
    ok(())
}
''')
    for stage in STAGES:
        assert execute(work, file, stage) == '{"rgb":[0,1,255]}\n'
    file.write_text('''fn array_len<T, U>(T left, U right) -> U { right }
fn main() { print(array_len::<int, text>(1, "local")); }
''')
    for stage in STAGES:
        assert execute(work, file, stage) == "local\n"
    for snippet, reason, *highlight in BAD:
        file.write_text(snippet)
        errors = []
        for stage in STAGES:
            run = subprocess.run([stage, "check", "--fast", "--lib", "--json", file],
                                 text=True, capture_output=True, timeout=30)
            assert run.returncode == 1, (snippet, run)
            errors.append(json.loads(run.stdout)["diagnostics"])
            issue = errors[-1][0]
            assert reason in issue["message"], (snippet, run)
            if highlight:
                loc = issue["location"]
                assert snippet[loc["start"]:loc["end"]] == highlight[0], (stage, snippet, loc)
        assert all(row == errors[0] for row in errors), (snippet, errors)
    print(f"array values, inline storage and {len(BAD)} invalid programs checked")
