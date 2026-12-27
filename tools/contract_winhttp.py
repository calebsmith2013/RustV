# SPDX-License-Identifier: GPL-3.0-only
"""Measure the separate Win64 JSON client using the shipped source kit."""

import argparse
import hashlib
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from threading import Thread

import contract_coverage as coverage
import lantern_package

ROOT = Path(__file__).resolve().parents[1]
CLIENT = ("lib.rv", "winhttp.rv")
SUPPORT = ("checks.rv", "example.rv", "build.rv")
SOURCES = frozenset("stdlib/windows/" + file for file in CLIENT + SUPPORT)
TRIALS = "tests/contracts/winhttp_trials.rv"
SIMULATION = "tests/contracts/winhttp_simulation.rv"
BACKEND = "tests/contracts/winhttp_backend.rv"
CASE = "trials::generated_client"
MAX_INT = (1 << 64) - 1


def functions(root, files):
    return {f"stdlib/windows/{file}/{name}" for file in files
            for name in coverage.definitions(root / "stdlib/windows" / file)}


def fingerprint(root=ROOT):
    files = lantern_package.windows_inputs(root)
    for path in (TRIALS, SIMULATION, BACKEND):
        files[path] = root / path
    digest = hashlib.sha256()
    for name, path in sorted(files.items()):
        digest.update(name.encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def probe(key):
    # This standalone library does not link rustv_std or the SDK probe sink.
    return (' { static HIT: ::std::sync::atomic::AtomicBool = ::std::sync::atomic::AtomicBool::new(false);'
            ' if !HIT.swap(true, ::std::sync::atomic::Ordering::Relaxed) {'
            f' eprintln!("\\n{coverage.MARK}{key}"); }} }}\n')


def marked(source, raw):
    keys = {name: f"stdlib/windows/{source.name}/{name}" for name in coverage.definitions(source)}
    return coverage.instrument_native(raw.decode("utf-8"), keys, probe)


def events(log, inputs=()):
    expected = iter(inputs)
    hits = set()
    first = {}
    trial = None
    done = False
    for line in log.decode("utf-8", "replace").splitlines():
        if line.startswith("RustV trial "):
            trial = line.removeprefix("RustV trial ")
            if done or trial != next(expected, None):
                raise ValueError("unexpected Win64 trial input")
        elif line == "RustV trials done":
            if trial is None or done:
                raise ValueError("unexpected end of Win64 trials")
            done = True
            trial = None
        elif line.startswith(coverage.MARK):
            key = line.removeprefix(coverage.MARK)
            hits.add(key)
            if trial is not None:
                first.setdefault(key, trial)
    if bool(inputs) != done or next(expected, None) is not None:
        raise ValueError("incomplete Win64 trial sequence")
    return hits, first


def example(run, command):
    payload = '"雪"'.encode()
    paths = []

    class Handler(BaseHTTPRequestHandler):
        timeout = 10

        def do_GET(self):
            paths.append(self.path)
            self.send_response(200)
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            self.wfile.write(payload)

        def log_message(self, *args):
            pass

    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            reply = run(*command, f"http://127.0.0.1:{server.server_port}")
        finally:
            server.shutdown()
            thread.join()
    if paths != ["/status"] or reply.stdout.strip() != b"127.0.0.1 returned 200 and 5 bytes":
        raise ValueError("unexpected Win64 example request or status")
    return events(reply.stderr)[0]


TARGET = "x86_64-pc-windows-gnu"
LINKER = "x86_64-w64-mingw32-gcc"


def options():
    return dict(mode=os.environ.get("WINHTTP_MODE", "auto"),
                backend=os.environ.get("WINHTTP_BACKEND", "rustc"),
                runner=os.environ.get("WINHTTP_RUNNER", "" if os.name == "nt" else "wine"))


def mode_for(mode, backend, runner):
    if mode == "host":
        return mode
    if mode not in ("auto", "win64"):
        raise ValueError("expected WINHTTP_MODE auto, host or win64")
    # Only a missing capability permits fallback. A failed build, test
    # or Windows run must fail the check, even in automatic mode.
    available = bool(shutil.which(LINKER) and (shutil.which(runner) if runner else os.name == "nt"))
    if available:
        folder = subprocess.run([backend, "--print", "target-libdir", "--target", TARGET],
                                check=True, capture_output=True, text=True, timeout=30).stdout.strip()
        available = bool(folder and next(Path(folder).glob("libstd-*.rlib"), None))
    if mode == "win64" and not available:
        raise ValueError("Win64 requires the Windows GNU target, MinGW linker and a compatible runner")
    return "win64" if available else "host"


def client_names(kit, mode):
    if mode == "win64":
        return set(kit["client"])
    if mode == "host":
        # Do not claim the Windows handle operations for the replacement transport.
        return {key for key in kit["client"] if key.startswith("stdlib/windows/lib.rv/")}
    raise ValueError("unknown Win64 verification mode")


def execute(args, work, inputs, root):
    driver = ROOT / "build" / f"rustv{args.stage}"
    backend = shutil.which(args.backend)
    if not backend:
        raise ValueError("missing WINHTTP_BACKEND")
    mode = mode_for(args.mode, backend, args.runner)
    host = mode == "host"
    runner = [args.runner] if not host and args.runner else []
    env = coverage.worker_environment(os.environ)
    kit = work / "source"
    output = work / "generated"
    before = fingerprint(root)
    lantern_package.windows_sources(kit, stage=True, root=root)

    def run(*command):
        return subprocess.run(command, cwd=work, env=env, check=True, timeout=args.timeout,
                              stdin=subprocess.DEVNULL, capture_output=True)

    def lower(path):
        return run(driver, "project", "lower", path).stdout

    # Run the actual offline builder, including its input list and the
    # selected stage's Unicode, URL and Windows translations.
    builder = work / ("builder.exe" if os.name == "nt" else "builder")
    (work / "build.rs").write_text(marked(kit / "build.rv", lower(kit / "build.rv")), encoding="utf-8")
    run(backend, "--edition=2024", "-Dwarnings", "build.rs", "-o", builder)
    compiler = backend
    target = (f"--target={TARGET}", f"-Clinker={LINKER}")
    if host:
        # Substitute only the platform transport and compile for the
        # host. The original builder still chooses every input and flag.
        compiler = work / ("host-backend.exe" if os.name == "nt" else "host-backend")
        env["RUSTV_TEST_BACKEND"] = backend
        (work / "simulation.rs").write_bytes(lower(root / SIMULATION))
        (work / "backend.rs").write_bytes(lower(root / BACKEND))
        run(backend, "--edition=2024", "-Dwarnings", "-Funsafe-code", "backend.rs", "-o", compiler)
        target = ("-Funsafe-code",)
    built = run(builder, driver, compiler, kit, output)
    hits = events(built.stderr)[0]
    # Exercise the example with the uninstrumented library first.
    (work / "example.rs").write_text(marked(kit / "example.rv", lower(kit / "example.rv")), encoding="utf-8")
    run(backend, "--edition=2024", *target, "-Dwarnings", "--extern",
        f"rustv_winhttp={output}/librustv_winhttp.rlib", "example.rs", "-o", "status.exe")
    hits.update(example(run, [*runner, work / "status.exe"]))

    env["RUSTV_CORE_DIR"] = str(output)

    def transport(code):
        return code.replace(b"#[cfg(windows)]", b"") if host else code

    for file in (*CLIENT, "checks.rv"):
        source = kit / file
        dest = work / source.with_suffix(".rs").name
        if file == "winhttp.rv" and host:
            shutil.copyfile(work / "simulation.rs", dest)
            continue
        raw = lower(source) if file == "checks.rv" else (output / dest.name).read_bytes()
        suffix = "\nmod trials;\n" if file == "lib.rv" else ""
        dest.write_text(marked(source, transport(raw)) + suffix, encoding="utf-8")
    (work / "trials.rs").write_bytes(transport(lower(root / TRIALS)))
    (work / "trials.txt").write_text("\n".join(inputs) + "\n", encoding="ascii")
    run(backend, "--edition=2024", *target, "-Dwarnings", "-Coverflow-checks=yes",
        "--test", "lib.rs", "-o", "checks.exe")
    # Separate processes keep fixed examples from claiming an input hit.
    fixed = run(*runner, work / "checks.exe", "--test-threads=1", "--nocapture", "--skip", CASE)
    hits.update(events(fixed.stderr)[0])
    sampled = run(*runner, work / "checks.exe", "--nocapture", "--exact", CASE)
    tested, first = events(sampled.stderr, inputs)
    hits.update(tested)
    if before != fingerprint(root):
        raise ValueError("Win64 sources changed during the checks")
    return dict(mode=mode, stage=args.stage, source_id=before, hits=sorted(hits), first_inputs=first)


def catalog(root):
    return dict(source_id=fingerprint(root), client=sorted(functions(root, CLIENT)),
                support=sorted(functions(root, SUPPORT)))


def decimal(value):
    if (type(value) is not str or not 1 <= len(value) <= 20 or not value.isascii()
            or not value.isdecimal() or str(int(value)) != value or int(value) > MAX_INT):
        raise ValueError("invalid Win64 seed or input")
    return int(value)


def validate(report, kit, stage, sequence):
    if not isinstance(report, dict) or set(report) != {
            "mode", "hits", "source_id", "stage", "seed", "first_inputs", "count", "trials",
            "replay", "from_draw", "from_input"}:
        raise ValueError("invalid Win64 report fields")
    if type(report["stage"]) is not int or report["stage"] != stage:
        raise ValueError("Win64 compiler stage differs")
    if report["source_id"] != kit["source_id"]:
        raise ValueError("Win64 report does not match the source kit")
    count = report["trials"]
    if type(count) is not int or not 1 <= count <= 100000:
        raise ValueError("invalid Win64 trial count")
    cursors = [None if v is None else decimal(v) for v in
               (report["replay"], report["from_draw"], report["from_input"])]
    if (sum(v is not None for v in cursors) > 1 or
            any(v is not None and v + count - 1 > MAX_INT for v in cursors[1:])):
        raise ValueError("invalid Win64 trial range")
    inputs = sequence(decimal(report["seed"]), count, *cursors)
    if type(report["count"]) is not int or report["count"] != len(inputs):
        raise ValueError("incomplete Win64 input count")
    client = client_names(kit, report["mode"])
    all_names = client | set(kit["support"])
    hits = report["hits"]
    if not isinstance(hits, list) or not all(isinstance(v, str) for v in hits):
        raise ValueError("invalid Win64 hit list")
    if hits != sorted(all_names):
        raise ValueError("Win64 coverage differs: " + ", ".join(sorted(all_names ^ set(hits))))
    first = report["first_inputs"]
    if not isinstance(first, dict) or not all(isinstance(v, str) for v in first.values()):
        raise ValueError("invalid Win64 first inputs")
    if gap := client - first.keys():
        raise ValueError("no Win64 input reached: " + ", ".join(sorted(gap)))
    if not first.keys() <= all_names or not set(first.values()) <= set(inputs):
        raise ValueError("invalid Win64 trial evidence")
    return report


def read_report(path, kit, stage, sequence):
    with path.open("rb") as stream:
        data = stream.read(1024 * 1024 + 1)
    if len(data) > 1024 * 1024:
        raise ValueError("Win64 report exceeds 1 MiB")
    try:
        report = json.loads(data)
    except (ValueError, RecursionError) as error:
        raise ValueError("invalid Win64 JSON report") from error
    return validate(report, kit, stage, sequence)


def write_report(path, report):
    # The same exclusive creation policy as the SDK runner. A failed
    # check must never promote a stale report to release evidence.
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        output = Path(tmp) / "report.json"
        output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        os.link(output, path)


def measure(args, root, kit, sequence):
    """Use the SDK's trial selection when run as part of a full check."""
    args = argparse.Namespace(**(options() | vars(args)))
    inputs = sequence(args.seed, args.cases, args.replay, args.from_draw, args.from_input)
    directory = ROOT / "build/contracts"
    directory.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        report = execute(args, Path(tmp), inputs, root)
    report.update(seed=str(args.seed), trials=args.cases, count=len(inputs))
    for key in ("replay", "from_draw", "from_input"):
        value = getattr(args, key)
        report[key] = None if value is None else str(value)
    return validate(report, kit, args.stage, sequence)


def summary(kit, report):
    client = len(client_names(kit, report["mode"]))
    label = "Host simulation" if report["mode"] == "host" else "Win64 executable"
    return (f'{label} stage {report["stage"]}: {client}/{len(kit["client"])} client functions reached in '
            f'{report["count"]} inputs, {len(kit["support"])} builder, example and check functions exercised')


def main():
    from contracts import trial_sequence
    p = argparse.ArgumentParser(description=__doc__)
    defaults = options()
    p.add_argument("--mode", choices=("auto", "host", "win64"), default=defaults["mode"])
    p.add_argument("--backend", default=defaults["backend"])
    p.add_argument("--runner", default=defaults["runner"])
    p.add_argument("--stage", type=int, choices=(0, 1, 2), default=2)
    p.add_argument("--timeout", type=int, default=420)
    p.add_argument("--seed", type=int, default=1506137)
    p.add_argument("--cases", type=int, default=64)
    p.add_argument("--report", type=Path)
    window = p.add_mutually_exclusive_group()
    window.add_argument("--from-draw", type=int)
    window.add_argument("--from-input", type=int)
    window.add_argument("--replay", type=int)
    args = p.parse_args()
    if not 1 <= args.cases <= 100000 or not 1 <= args.timeout <= 28800:
        p.error("expected 1..100000 cases and a timeout of 1..28800 seconds")
    for n in (args.seed, args.from_draw, args.from_input, args.replay):
        if n is not None and not 0 <= n <= MAX_INT:
            p.error("expected unsigned 64-bit seed or input")
    if any(v is not None and v + args.cases - 1 > MAX_INT for v in (args.from_input, args.from_draw)):
        p.error("input or draw range exceeds the largest value")
    if args.report and (os.path.lexists(args.report) or not args.report.parent.is_dir()):
        p.error("--report needs a new file in an existing directory")
    kit = catalog(ROOT)
    report = measure(args, ROOT, kit, trial_sequence)
    print(summary(kit, report))
    if args.report:
        write_report(args.report, report)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.SubprocessError) as error:
        if detail := getattr(error, "stderr", None):
            if isinstance(detail, bytes):
                detail = detail.decode("utf-8", "replace")
            print(detail[-4000:], file=sys.stderr)
        raise SystemExit(str(error))
