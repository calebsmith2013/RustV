"""Keep byte and list assignments equivalent in all three RustV compilers."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
expected = b"outer\ninner\npixel\nvalue\nindexed writes matched\n"


def run(*args, error=None):
    result = subprocess.run(args, capture_output=True, timeout=120, cwd=ROOT)
    if error:
        assert result.returncode and error in result.stderr, (args, result.stderr)
    else:
        assert result.returncode == 0, (args, result.stderr)
    return result.stdout


with tempfile.TemporaryDirectory(dir=BUILD) as folder:
    work = Path(folder)
    exe, source, emitted = work / "test", work / "src.rv", work / "app.rs"
    for stage in ("rustv0", "rustv1", "rustv2"):
        compiler = BUILD / stage
        run(compiler, "build", "tests/index_writes.rv", "-o", exe)
        assert run(exe) == expected
        run(compiler, "emit-sync", "tests/index_writes.rv", "-o", emitted)
        with emitted.open("a") as output:
            output.write("\nfn main() { rustv::rv_main().unwrap() }\n")
        run("rustc", "--edition=2021", "-Aunused", "-Anonstandard_style", emitted, "-o", exe)
        assert run(exe) == expected
        for statement, error in [
            ('let data = b"r"; data[0] = 0;', b"cannot modify immutable binding data"),
            ('let data = b"r"; byte_replace(data, 0, 0);', b"cannot modify immutable binding data"),
            ('let mut data = b"ab"; data[..] = b"z";', b"cannot assign to a slice"),
            ('let mut data = [1, 2]; data[0..1] = [3];', b"cannot assign to a slice"),
        ]:
            source.write_text("fn main() { " + statement + " }\n")
            run(compiler, "emit-sync", source, "-o", emitted, error=error)
    for statement, error in [
        ('let mut row = hex"ff"; row[0] += 1;', b"byte value outside 0..=255"),
        ('let mut row = hex"01"; row[0] = 256;', b"byte value outside 0..=255"),
        ('let mut row = b"AB"; row[2] = 0;', b"byte index out of bounds"),
        ('let mut rows = [[1], [2]]; rows[1][1] = 2;', b"list index out of bounds"),
    ]:
        source.write_text("fn main() { " + statement + " }\n")
        run(BUILD / "rustv1", "build", source, "-o", exe)
        run(exe, error=error)

print("Indexed writes preserved nested snapshots, evaluation order and checked byte values")
