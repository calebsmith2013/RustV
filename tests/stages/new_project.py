# SPDX-License-Identifier: GPL-3.0-only
"""Compare project selection, diagnostics and generated files with the Rust seed."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SUFFIX = ".exe" if os.name == "nt" else ""
DRIVERS = [ROOT / f"build/rustv{i}{SUFFIX}" for i in range(3)]


def compare(*args, error=None, required=(), message=None):
    reference = None
    for driver in DRIVERS:
        with tempfile.TemporaryDirectory(dir=work) as tmp:
            result = subprocess.run([driver, "new", *args], cwd=tmp, capture_output=True,
                                    env=dict(os.environ, RUSTV_DOCS=str(work)), timeout=30)
            files = {p.relative_to(tmp).as_posix(): p.read_bytes()
                     for p in Path(tmp).rglob("*") if p.is_file()}
            actual = result.returncode, result.stdout, result.stderr, files
            if error:
                assert result.returncode and error.encode() in result.stderr, (driver, args, result)
                assert not list(Path(tmp).iterdir()), (driver, args, files.keys())
            else:
                assert result.returncode == 0, (driver, args, result.stderr)
                if message:
                    assert message.encode() in result.stdout, (driver, args, result.stdout)
                if required:
                    assert set(required).issubset(files), (driver, args, files.keys())
                else:
                    assert not files, (driver, args, files.keys())
            if reference is None:
                reference = actual
            assert reference == actual, (driver, args, actual[:3], files.keys())


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    (work / "compiled").mkdir()
    lesson = dict(id="trace", title="Trace", source="fn main() {}\n", challenge="Try it",
                  checks=dict(cases=[{}], tests="// test\n", hint="Read the source"))
    manual = dict(version=(ROOT / "VERSION").read_text().strip(), lessons=[lesson])
    (work / "compiled/manual.js").write_text("const manual = " + json.dumps(manual), encoding="utf-8")

    compare("a dir", required=("a dir/RustV.toml", "a dir/main.rv"))
    compare("--lib", "lib", required=("lib/lib.rv", "lib/lib_test.rv"))
    for mode in ([], ["--web"]):
        compare("--form", *mode, "view", required=("view/main.rv", "view/designer/main.rv"))
    compare("--exercise", "--list", message="Trace")
    compare("--exercise", "trace", "lesson", required=("lesson/README.md", "lesson/tests/exercise.rv"))
    compare("--lantern", "--list", message="glow")
    compare("--lantern", "--json", "--list", message='"sketch"')
    compare("--lantern", "app", required=("app/main.rv",))
    compare("--lantern", "--with-tests", "app", "--template", "stars", required=("app/main.rv",))
    compare("--lantern", "--template", "lily", "--with-demo", "game", "--with-tests",
            required=("game/demo.json", "game/main.rv"))

    for alias in ("flutter", "bells"):
        compare("--lantern", "--template", alias, "app", "--with-tests",
                required=("app/main.rv", "app/flight_test.rv"))
    compare("--lantern", "--template", "sketh", "new", error="did you mean `sketch`?")

    # The catalog is a listing. Let an editor stop reading without
    # panicking when it closes its end of the pipe.
    for driver in DRIVERS:
        for extra in ([], ["--json"]):
            read, write = os.pipe()
            os.close(read)
            with os.fdopen(write, "wb") as sink:
                result = subprocess.run([driver, "new", "--lantern", "--list", *extra],
                                        cwd=work, stdout=sink, stderr=subprocess.PIPE, timeout=30)
            assert result.returncode == 0 and not result.stderr, (driver, extra, result)

    compare(error="usage:")
    compare("", error="expected a project directory")
    compare("--lib", "-bad", error="expected a project directory")
    compare("--form", "--web", error="expected a project directory")
    compare("--form", "--bad", "app", error="usage: rustv new --form")
    compare("--exercise", "--list", "extra", error="usage: rustv new --exercise")
    compare("--exercise", "missing", "app", error="unknown exercise")
    compare("--lantern", "--template", "--list", error="usage:")
    compare("--lantern", "--json", "--list", "--json", error="duplicate --json")
    compare("--lantern", "--template", "bad", "--with-tests", "--with-tests",
            error="unknown Lantern template")
    compare("--lantern", "--template", "stars", "--template", error="duplicate --template")
    compare("--lantern", "--template", error="expected a value after --template")
    compare("--lantern", "--with-demo", "--with-demo", "app", error="duplicate --with-demo")
    compare("--lantern", "--with-demo", "app", error="no example recording")
    if os.name == "posix":
        raw = os.fsdecode(b"app-\xff")
        compare("--lib", raw, required=(raw + "/lib.rv",))
        compare("--lantern", raw, required=(raw + "/main.rv",))
        compare("--exercise", raw, "app", error="usage: rustv new --exercise")
        compare("--lantern", "--template", raw, "app", error="unknown Lantern template")

    def catalog(lessons, version=manual["version"]):
        data = json.dumps(dict(version=version, lessons=lessons))
        (work / "compiled/manual.js").write_text("const manual = " + data, encoding="utf-8")

    compare("--exercise", "trcae", "app", error="did you mean `trace`?")
    catalog([lesson, dict(lesson, id="invalid/id")])
    compare("--exercise", "trace", "app", required=("app/main.rv",))
    compare("--exercise", "--list", error="invalid exercise")
    catalog([dict(lesson, files=[{}], source=None)])
    compare("--exercise", "trace", "app", error="this exercise needs attachments")
    catalog([dict(lesson, title="Snow\u0085")])
    compare("--exercise", "--list", error="invalid exercise")
    catalog([dict(lesson, checks={"cases": []})])
    compare("--exercise", "--list", error="invalid exercise")
    catalog([{}])
    compare("--exercise", "trace", "app", error="no function exercises")
    catalog(None, version="wrong")
    compare("--exercise", "--list", error="manual. Run make docs")

print("Project starter selection, generated files and errors match across all stages")
