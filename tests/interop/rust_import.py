"""Compare RustV's imported Rust functions with a separate rustc build."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parents[2]
PROGRAMS = ROOT / "tests/programs/interop"
PORT = ROOT / "ports/gitbox/document_failure.rv"
CLASSIFIER = "document_failure_category"


def output(*args):
    return subprocess.check_output(args)


def compare(fixture, importer, compiler, upstream=None):
    selected = output(importer, "--function", CLASSIFIER, fixture)
    assert PORT.read_bytes().split(b"\n", 2)[2] == selected, "regenerate the Gitbox port helper"
    if upstream:
        source = upstream / "src/parquet_export.rs"
        assert output(importer, "--function", CLASSIFIER, source) == selected
        assert output(importer, "--function", "availability", source).startswith(b"fn availability(bool")

    # Include inputs that match several categories to check rule ordering.
    cases = {
        "": "extraction_error",
        "工具 unavailable": "missing_tool",
        "outside the sandboxed system runtime": "missing_tool",
        "timeout after converter exited": "timeout",
        "workspace limit / output limit": "workspace_limit",
        "output limit / no useful plaintext": "output_limit",
        "text limit": "output_limit",
        "no useful plaintext": "no_useful_text",
        "did not produce plaintext": "no_useful_text",
        "not UTF-8 / converter exited": "no_useful_text",
        "converter exited": "converter_error",
        "the converter said \"TIMEOUT\"\n\t": "extraction_error",
    }
    printed = []
    for error in cases:
        arg = json.dumps(error, ensure_ascii=False)
        printed.append(f'    println!("{{}}", {CLASSIFIER}({arg}));')
    program = fixture.read_text() + """
fn in_range(n: u64) -> bool { !(n < 2 || n >= 0xff_ffu64) }
fn literal() -> &'static str { r#"quotes " and slash \\"# }
fn control() -> &'static str { "\\0\\x1b\\u{85}\\u{1f980}" }
fn main() {
""" + "\n".join(printed) + """
    println!("{}", in_range(3));
    println!("{}", in_range(65535));
    println!("{}", 0xffff_ffff_ffff_ffffu64);
    println!("{}", literal());
    println!("{}", control());
    println!("done");
}
"""
    expected = "\n".join([*cases.values(), "true", "false", str(2**64 - 1),
                          'quotes " and slash \\', "\0\x1b\u0085🦀", "done", ""]).encode()
    with tempfile.TemporaryDirectory(prefix="rustv-import-") as tmp:
        work = Path(tmp)
        rust = work / "program.rs"
        rv = work / "program.rv"
        rust.write_text(program)
        start = time.perf_counter()
        rv.write_bytes(output(importer, rust))
        translated = time.perf_counter()
        output(compiler, "build", rv, "-o", work / "imported")
        built = time.perf_counter()
        direct_start = time.perf_counter()
        output(compiler, "build", rust, "-o", work / "direct")
        direct_time = time.perf_counter() - direct_start
        output("rustc", "--edition=2021", rust, "-o", work / "reference")
        assert output(work / "reference") == output(work / "imported") == output(work / "direct") == expected
        # A failed translation cannot replace the previously built executable.
        rust.write_text('fn main() { println!("{:x}", 42); }')
        failed = subprocess.run([compiler, "build", rust, "-o", work / "direct"], capture_output=True)
        assert failed.returncode and b"program.rs:1:" in failed.stderr, failed.stderr
        assert output(work / "direct") == expected

        # Selection only includes named functions, even when unused functions
        # need unsupported syntax. Whole-file translation diagnoses them.
        source = work / "unrelated.rs"
        source.write_text("trait Other {}\nfn included(n: u64) -> bool { n > 1 }\n")
        assert b"fn included(int n)" in output(importer, "--function", "included", source)
        bad = [
            source.read_text(),
            '#![cfg(test)]\nfn main() {}',
            'fn ok() -> bool { true }\n#[cfg(test)] fn wrong() -> bool { false }',
            'fn bad() -> i32 { -1 }',
            'fn bad(s: &str) -> &\'static str { s }',
            'fn bad(s: &str) -> bool { s.is_ascii() }',
            'fn bad(n: u64) -> u64 { !n }',
            'fn bad() -> u64 { 18446744073709551616u64 }',
            'fn bad() -> u64 { 5u32 }',
            'fn main() { println!("{}", 2147483648); }',
            'fn shadow() -> bool { true } fn bad(shadow: bool) -> bool { shadow() }',
            'fn bad(none: bool) -> bool { none }',
            'fn bad(list: u64) -> bool { list < 9 }',
            'fn owned(s: &str) -> bool { true }',
            'fn bad() -> bool { missing() }',
            'fn mismatch() -> bool { 42u64 }',
            'fn bad<T>(s: &str) -> bool { true }',
            'fn bad() -> bool { true; }',
            'fn bad() -> bool { true == "x" }',
            'fn main() { println!("{:x}", 42); }',
            'fn bad() -> &\'static str { "unrecognized"suffix }',
            'fn main() { println!("before"); todo!(); }',
            'fn main() { loop {} }',
            'fn broken( {',
        ]
        for sample in bad:
            source.write_text(sample)
            run = subprocess.run([importer, source], capture_output=True)
            assert run.returncode and not run.stdout, sample
            assert re.search(rb"unrelated.rs:\d+:\d+: ", run.stderr), run.stderr
        print(f"Imported Gitbox classifier matched rustc on {len(cases)} inputs. "
              f"Translation {(translated - start) * 1000:.1f} ms, RustV build {built - translated:.3f} s, "
              f"direct .rs build {direct_time:.3f} s.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("importer", type=Path)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("--upstream", type=Path)
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        fixture = Path(tmp) / "rust_import_gitbox.rs"
        subprocess.run([compiler, "run", PROGRAMS / "import_source.rv", "--", compiler,
                        PROGRAMS / "rust_import_gitbox.rv", fixture], check=True)
        compare(fixture, args.importer.resolve(), compiler, args.upstream)
