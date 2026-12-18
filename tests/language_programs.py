# SPDX-License-Identifier: GPL-3.0-only
"""Native and compiled WebAssembly output must agree, including evaluation order."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

import target_parity

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = {
    "target_parity": target_parity.transcript(),
    "target_pipeline": target_parity.PIPELINE,
    "portable_language": "milk 00->04, tea 02->05\n",
    "default_arguments": "read 3\nread 1\nread 2\nread 6\n123 456 5\n",
    "methods": "receiver\n3\n1\n2\nok! 123\n",
    "traits": "tea 7\ntea 7\ntea/-\n",
    "associated": "health\nname\nKal Sam 7 Kal\n",
    "supertraits": "inherited traits ok\n",
    "trait_defaults": "£6 £pass 10\n",
    "user_iteration": "once\niteration ok\n",
    "generic_bodies": "generic bodies ok\n",
    "numeric_bounds": "numeric bounds ok\n",
    "integer_math": "integer math ok\n",
    "integer_text": "integer text ok\n",
    "conditional_updates": "conditional counters ok\n",
    "algorithms": "algorithms ok\n",
    "hash_tables": "hash tables ok\n",
    "hash_keys": "hash keys ok\n",
    "ordered_types": "ordered records and variants ok\n",
    "rings": "9 2 3\n",
    "ordered_library": "library keys ok\n",
    "inferred_bindings": "🌱\n2..4\n",
    "inference_holes": "inferred types ok\n",
    "defer": "return\nflush\nclose\nfail\nclose\noption\noption\ntry\niteration 0\nmiddle\niteration 1\niteration 2\nvalue\nloop\nf 0\nf 7\nunit\ndone\nnew\ninside\noriginal\n",
    "control_paths": "21 22 4 16\n",
    "recursive_values": "20 end\n",
    "boxed_values": "28 hello!\n",
    "boxed_json": '{"value":1,"next":{"value":2,"next":null}}\n',
    "closure_types": "fern a fern\n",
    "function_values": "42 start increment 7\n",
    "library_functions": "library functions ok\n",
    "mutable_functions": "mutable callbacks ok\n",
    "pattern_coverage": "3 4\n4 10 11\n",
    "json_stream": "$.items[1].quantity: expected int, found text at line 1 column 68\n茶🍵 123 4\n",
    "format_fields": "read 0\nread 1\n+12.5% ···12.5%\n",
    "numeric": "numeric ok\n",
    "matrix": "det -4 fit 0.90 0.90\n",
    "stats_numeric": "line 9 -2 sample 2\n",
    "stats_windows": "windows 4 median 3 range 7\n",
    "utf16": "unicode boundaries ok\n",
    "text_storage": "text storage ok\n",
    "unicode": "é 5 9\n",
    "csv_typed": 'CSV record 3 field "count": expected an integer\ntyped CSV ok\n',
    "borrowed_reads": "11\n",
    "text_bytes": "UTF-8 bytes ok\n",
    "associated_types": "7 hi 4 65 x12\n",
    "generic_traits": "#2 #3 #4 2 9\n",
    "where_clauses": "12! 6\n",
    "arrays": "once\n22 255 xy\n",
    "widths": "255 -8 1014 0xff\n",
    "folding": "left\nright\ncall\n71 22 0\n",
    "invocations": "input\n255\n",
    "instructions": "14 second! 5\n",
    "bit_updates": "bit updates ok\n",
    "binary_layouts": "binary layouts ok\n",
    "binary_packets": "binary ok\n",
    "value_transfers": "transfers ok\n",
    "write_inputs": "write inputs ok\n",
    "structured_errors": "explain\n[quantity] missing at items.csv:4:7\n",
    "validation": ("value 2\nvalue 5\nerror 9\nwork 5\nrelease 5\nwork 0\nrelease 0\n"
                   "work 5\nbroken 5\nwork 0\nbroken 0\nvalidation ok\n"),
    "standard_labels": "read 5\nread 1\nstop\nrelease 9\nread 7\nread 6\nstandard labels ok\n",
    "standard_calls": "library arguments ok\n",
    "buffer_reads": "buffer reads agree\n",
    "indexed_reads": "indexed reads agree\n",
    "local_lists": "local lists ok\n",
    "ordered_collections": "stack and multimap ok\n",
    "graph": "graph ok\n",
    "graph_analysis": "graph analysis ok\n",
    "intervals": "ranges ok\n",
    "iter_pipelines": "begin\npull 1\npull 2\npull 3\npull 1\npull 2\npull 1\npull 2\npull 3\nend\npull 9\npipelines ok\n",
    "iter": "start\npull 1\npull 2\npull 3\nstop\nlazy iterators ok\n",
}


def compare(backend, run):
    programs = {ROOT / "tests" / f"{name}.rv": output for name, output in FIXTURES.items()}
    programs[ROOT / "examples/sensor_peaks.rv"] = "freezer -14 above limit\nhumidity 45 within limit\n"
    for source, expected in programs.items():
        actual = run(source)
        wanted = expected.encode("utf-8")
        if actual != wanted:
            pos = next((i for i, (a, b) in enumerate(zip(actual, wanted)) if a != b), min(len(actual), len(wanted)))
            raise AssertionError((backend, source, pos, actual[pos:pos + 120], wanted[pos:pos + 120]))
    print(f"{backend} matched all {len(programs)} language and library fixtures", flush=True)


def compiled_web(driver, work, env=None):
    report = work / "inventory report.wasm"
    run = '''const {compiledProgram} = require(process.argv[1]);
const result = compiledProgram(require("fs").readFileSync(0))({args: []});
require("assert").strictEqual(result.status, 0, result.error);
require("assert").strictEqual(result.frame, undefined);
process.stdout.write(result.stdout);'''

    def compile_console(source):
        subprocess.run([driver, "web", "--console", source, "-o", report],
                       cwd=work, env=env, check=True, timeout=200)
        return subprocess.check_output(["node", "-e", run, ROOT / "web/worker.js"],
                                       input=report.read_bytes(), timeout=60)

    compare("compiled WebAssembly", compile_console)
    subprocess.run([driver, "web", "--console", target_parity.FAILURE, "-o", report],
                   cwd=work, env=env, check=True, timeout=200)
    failure = """const {compiledProgram} = require(process.argv[1]);
const {status, stdout, stderr} = compiledProgram(require("fs").readFileSync(0))({args: []});
process.stdout.write(JSON.stringify([status, stdout, stderr]));"""
    actual = json.loads(subprocess.check_output(["node", "-e", failure, ROOT / "web/worker.js"],
                                                input=report.read_bytes(), timeout=60))
    assert actual == [1, target_parity.CLEANUP.decode(), target_parity.MESSAGE.decode()], actual
    # A table needs the native worker pool. Report this at the RustV source
    # even through an alias, before invoking the web code generator.
    for name, body in [("table", "fn main() { m.table([0], false, false, false); }"),
                       ("Table", "fn sample(m.Table t) {} fn main() {}")]:
        source = work / "table.rv"
        source.write_text("use std stats as m;\n" + body, encoding="utf-8")
        result = subprocess.run([driver, "web", "--console", source, "-o", report],
                                cwd=work, env=env, capture_output=True, text=True, timeout=60)
        assert result.returncode != 0 and f"stats.{name} requires the native table runtime" in result.stderr, result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--web", action="store_true", help="run the compiled WebAssembly target")
    parser.add_argument("drivers", type=Path, nargs="*", default=[ROOT / "build/rustv1"])
    args = parser.parse_args()
    for path in args.drivers:
        driver = path.resolve()
        with tempfile.TemporaryDirectory(prefix="RustV language ") as work:
            if args.web:
                compiled_web(driver, Path(work))
            else:
                target_parity.native_error(driver, Path(work))
                compare(driver.name, lambda src: subprocess.check_output(
                    [driver, "run", src], cwd=work, timeout=180))
