"""Compare function headers, multi-file calls and error cursors across bootstrap stages."""
from pathlib import Path
import subprocess
import tempfile

BUILD = Path(__file__).resolve().parents[1] / "build"
CALLER, HELPERS = Path(__file__).with_name("signature_calls.rv").read_text().split(
    "// Helpers in a second source file during bootstrap testing."
)
EXPECTED = b"14\n6\n8\n16\n18\n42\n3\n42\n7\n"
# The marker is the error column. Keep an earlier error even when the rest
# of the same header is malformed.
ERRORS = [
    ("fn first(int value) { }\nfn main(int value@) { }", "expected fn main()"),
    ("fn a<T>(T x, fn(T) -> T f) -> T { f(x) }\n"
     "fn b<T>(T x, fn(T) -> T f) -> T { f(@) }", "callback f expects 1 argument, got 0"),
    ("fn a<T>(T x) -> T { x } fn b<T>(T x) -> T@)", "expected {, got )"),
    ("fn a(int n) { } fn b(int n) - @bool { }", "expected >, got bool"),
    ('fn a(text x = if true { "a" } else { "b" } @; }', "expected ), got ;"),
    ("fn a@{", "expected (, got {"),
    ("fn a(@", "unexpected end of file"),
    ("fn a(mut int @) {}", "expected identifier, got )"),
    ("fn a(int n, mut int @n, map<>) {}", "duplicate parameter n"),
    ("fn a(int n @bool b) {}", "expected ), got bool"),
    ("fn a(int n, @, ) {}", "expected identifier, got ,"),
    ("fn a(fn @int q) {}", "expected (, got int"),
    ("fn a(mut fn @int q) {}", "expected (, got int"),
    ("fn a(mut fn() -> int q) { q(3@); }", "callback q expects 0 arguments, got 1"),
    ("fn a() { b(@zero); } fn b(mut fn(int) -> int x) {} fn zero() -> int { return 0; }",
     "callback zero must take 1 argument, got 0"),
    ("fn a(fn(int @int) -> bool f) {}", "expected ), got int"),
    ("fn a(fn(map<int, @>)) {}", "expected identifier, got >"),
    ("fn a(fn(int) @int f) {}", "expected -, got int"),
    ("fn a(fn(int) - @int f) {}", "expected >, got int"),
    ("fn a(fn() -> int @) {}", "expected identifier, got )"),
    ("fn a() - @int {}", "expected >, got int"),
    ("fn a() -> result<int,@>", "expected identifier, got >"),
    ("// Ω\nfn a(\n    mut list<int> x,\n    fn() -> int @x) {}", "duplicate parameter x"),
    ("fn a(fn(int) -> int f) { f(@); }", "callback f expects 1 argument, got 0"),
    ("fn a(fn() -> int f) { b(@f); } fn b(fn(int) -> int x) {}", "callback f expects 0 arguments"),
    ("fn a() { b(@zero); } fn b(fn(int) -> int x) {} fn zero() -> int { return 0; }",
     "callback zero must take 1 argument, got 0"),
]
NATIVE = """fn scale(mut int x, fn(int) -> int f) -> int { x += f(x); return x; }
fn plus_two(int n) -> int { return n + 2; }
export fn grow(mut int n,) -> int { n = scale(n, plus_two); return n; }
"""

with tempfile.TemporaryDirectory() as tmp:
    folder = Path(tmp)
    early, late, bad = (folder / name for name in ("a.rv", "z.rv", "bad.rv"))
    early.write_text(CALLER)
    late.write_text(HELPERS)
    native = folder / "native.rv"
    native.write_text(NATIVE)
    host = folder / "host.rs"
    compiled = folder / "app"
    module = folder / "generated.rs"
    identical = {}

    for stage in range(3):
        compiler = BUILD / f"rustv{stage}"

        def generate(mode, files):
            subprocess.run([compiler, *mode.split(), *files, "-o", module], check=True, timeout=40)
            body = module.read_bytes()
            assert identical.setdefault(mode, body) == body, (stage, mode)
            return body

        for order in ([early, late], [late, early]):
            assert b"impl std::ops::AsyncFn(" in generate("emit-module", order)
            assert b"impl Fn(" in generate("emit-sync", order)
        host.write_text('include!("generated.rs");\nfn main() { rustv::rv_main(); }\n')
        subprocess.run(["rustc", "--edition=2024", host, "-o", compiled], check=True)
        assert subprocess.check_output([compiled], timeout=10) == EXPECTED
        subprocess.run([compiler, "build", late, early, "-o", compiled], check=True)
        assert subprocess.check_output([compiled], timeout=10) == EXPECTED

        header = generate("emit-header", [native])
        assert b"uint64_t rv_grow(uint64_t p_n);" in header and b"rv_scale" not in header
        generate("emit-sync --slices", [native])
        host.write_text('include!("generated.rs");\nfn main() { assert_eq!(rustv::rv_grow(20), 42); }\n')
        subprocess.run(["rustc", "--edition=2024", host, "-o", compiled], check=True)
        subprocess.run([compiled], check=True, timeout=10)

        for mode in ("emit-module", "emit-sync", "emit-header"):
            cases = ERRORS if mode != "emit-header" else [
                ("export fn a(@fn(int) -> int f) {}", "exported native functions cannot take callback parameters"),
                ("export fn a(mut @fn(int) -> int f) {}", "exported native functions cannot take callback parameters")
            ]
            for marked, message in cases:
                prefix, suffix = marked.split("@")
                bad.write_text(prefix + suffix)
                line = prefix.count("\n") + 1
                column = len(prefix.rsplit("\n", 1)[-1]) + 1
                run = subprocess.run([compiler, mode, bad, "-o", module], text=True, capture_output=True, timeout=15)
                want = f"{bad}:{line}:{column}: {message}"
                assert run.returncode and want in run.stderr, (stage, mode, want, run.stderr)
print("Three stages matched on signatures, nested callback slots, mutable copies and source positions")
