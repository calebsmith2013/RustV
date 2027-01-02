# SPDX-License-Identifier: GPL-3.0-only
"""Relocate the base kit, then add packages, Parquet and audio."""
from pathlib import Path
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import stdlib_progress

COMMAND = """fn main() -> result<int> {
    if math.count_ones(7) != 3 { return err("count"); }
    if random.int_at(42,0) != 0xbdd732262feb6e95 { return err("indexed draw"); }
    let upper = text.trim(" RUSTV ");
    if upper != "RUSTV" { return err("text"); }
    write_bytes("saved.bin", b"abc");
    print(upper);
    ok(7)
}
"""


def check(kit, work, service=False, developer=False):
    # Copy the four base libraries by name. Adding another search path to the
    # normal SDK must never hide a transitive dependency in this test.
    sdk = work / "kit"
    (sdk / "stdlib-deps").mkdir(parents=True)
    files = ("rustv", "sdk.version", "standalone.modules", "librustv_std.rlib",
             "librustv_modules.rlib", "stdlib-deps/librustv_temp.rlib",
             "stdlib-deps/librustv_sys.rlib")
    def install(paths):
        for name in paths:
            try:
                os.link(kit / name, sdk / name)
            except OSError:
                shutil.copy2(kit / name, sdk / name)

    install(files)

    # Keep the command's persistent test records separate from user saves.
    isolated = dict(os.environ, RUSTV_STORAGE_DIR=str(work / "settings"))
    for flag in ("RUSTV_LANTERN_PREVIEW_FILE", "RUSTV_LANTERN_RECORD", "RUSTV_LANTERN_REPLAY"):
        isolated.pop(flag, None)

    def run(*command, status=0, input_text=None, env=isolated):
        result = subprocess.run(command, input=input_text, capture_output=True, text=True,
                                cwd=work, env=env, timeout=180)
        assert result.returncode == status, (command, result.returncode, result.stdout, result.stderr)
        return result

    modules = (sdk / "standalone.modules").read_text(encoding="utf-8").splitlines()
    assert modules and modules == sorted(set(modules))
    # An unused import alone cannot detect a missing function. Resolve
    # every public export, including the compiler's two site-aware calls.
    catalog = stdlib_progress.functions()
    blocked = {line for line in (ROOT / "bootstrap/standalone.api").read_text().splitlines()
               if line and not line.startswith("#")}
    assert {"desktop", "document", "encoding", "hash", "http", "net"} <= set(modules)
    if service:
        assert {"crypto", "mssql", "mysql", "postgres", "vault"} <= set(modules)
        blocked.clear()
    else:
        assert "crypto" not in modules
    assert ("git" in modules) == developer and ("lfs" in modules) == developer
    exports = []
    extra = {"audio", "parquet"}
    assert extra <= set(modules)
    base = [name for name in modules if name not in extra]
    for module in modules:
        root = f"rustv_{module}" if module in extra else f"rustv_modules::{module}"
        for group in catalog[module].values():
            for name in group:
                if name in blocked:
                    continue
                function = name.split(".")[1]
                prefix = "" if name in ("error.here", "error.trace") else "rv_"
                exports.append(f"use {root}::{prefix}{function} as _;\n")

    compiler = sdk / "rustv"
    source = work / "main.rv"
    app = work / "command"
    source.write_text("".join(f"use std {m};\n" for m in base) + COMMAND, encoding="utf-8")
    run(compiler, "build", source, "-o", app)
    assert run(app, status=7).stdout == "RUSTV\n"
    assert (work / "saved.bin").read_bytes() == b"abc"

    # Check the installed capability view before testing the same operations
    # through aliases and the public exports of the relocated libraries.
    assert sorted(run(compiler, "--modules").stdout.splitlines()) == modules
    assert sorted(json.loads(run(compiler, "--modules", "--json").stdout)["native"]) == modules
    report = json.loads(run(compiler, "capabilities", "--json").stdout)
    assert report["profile"] == "standalone"
    entries = report["entries"]
    visible = {row["name"]: row["installed"] for row in entries if row["kind"] == "call"}
    for name, available in visible.items():
        module = name.split(".")[0]
        if module in modules:
            assert available == (name not in blocked), name
        elif module in {"git", "mysql", "postgres", "lantern", "vault"}:
            assert not available, name
    assert "2 passed" in run(compiler, "test", ROOT / "tests/programs/network/standalone.rv").stdout
    if service:
        import ssl
        from http_component import fetch
        assert sys.platform == "linux" and shutil.which("openssl")
        # Verify an independent HTTPS peer before testing protected streams.
        # The temporary CA belongs to this process and this kit alone.
        folder = work / "certificates"
        folder.mkdir(mode=0o700)
        fetch(compiler, folder)
        for stem in ("ca", "server"):
            pem = (folder / (stem + ".pem")).read_text(encoding="ascii")
            (folder / (stem + ".der")).write_bytes(ssl.PEM_cert_to_DER_cert(pem))
        run("openssl", "pkcs8", "-topk8", "-nocrypt", "-outform", "DER",
            "-in", folder / "server.key", "-out", folder / "server-pkcs8.der")
        result = run(compiler, "test", ROOT / "tests/programs/network/service_tls.rv",
                     env=dict(isolated, RUSTV_SERVICE_TEST=str(folder)))
        assert "4 passed" in result.stdout, result
    else:
        assert "3 passed" in run(compiler, "test", ROOT / "tests/programs/network/standalone_http.rv").stdout
    run(compiler, "build", ROOT / "examples/web/print_quote.rv", "-o", app)
    assert run(app).stdout.splitlines() == [
        "300 cents", "No copies", "Split the order into batches of 1000 or fewer."
    ]
    run(compiler, "build", ROOT / "tests/programs/runtime/command_assets.rv", "-o", app)
    assert run(app).stdout == "assets\n"
    for operation, expression in [
        ("hash.equal", 'digest.equal(b"a", b"a")'),
        ("http.listen_tls", 'web.listen_tls("127.0.0.1:0", 4096, sock.server_tls([b""], b"")?)'),
        ("net.server_tls", 'sock.server_tls([b""], b"")'),
        ("net.server_mtls", 'sock.server_mtls([b""], b"", b"")'),
        ("net.client_tls", 'sock.client_tls("localhost", none(), [b""], b"")'),
        ("encoding.open_aes256_gcm", 'codec.open_aes256_gcm(b"", b"", b"", b"")'),
    ]:
        source.write_text(f"use std net as sock; use std encoding as codec; use std http as web; use std hash as digest; "
                          f"fn main() -> result<unit> {{ let value = {expression}; ok(()) }}", encoding="utf-8")
        if service:
            assert visible[operation]
            run(compiler, "check", source)
            run(compiler, "check", "--fast", "--for", "installed", source)
            continue
        assert not visible[operation]
        for flags in [(), ("--fast", "--for", "installed")]:
            issue = run(compiler, "check", *flags, source, status=1)
            assert operation in issue.stderr and "standalone SDK" in issue.stderr, issue.stderr
        run(compiler, "check", "--fast", "--for", "full", source)

    # The relocated kit has no rustv-import. Check manifests, local
    # dependencies and explicit sources without a hidden tool dependency.
    project = work / "project tree"
    lib = work / "library"
    project.mkdir()
    lib.mkdir()
    (project / "RustV.toml").write_text(
        '[package]\nname="one"\nentry="entry.rv"\nsources=[]\n'
        '[dependencies]\nwords={path="../library"}\n', encoding="utf-8")
    (project / "entry.rv").write_text("fn main() { print(greeting()); }", encoding="utf-8")
    (project / "other.rv").write_text("ignored", encoding="utf-8")
    (lib / "lib.rv").write_text('fn greeting() -> text { "ready" }', encoding="utf-8")
    assert not (sdk / "rustv-import").exists()
    listing = run(compiler, "sources", project).stdout
    assert listing.startswith("one\nentry ") and "dependency " in listing and "other.rv" not in listing
    run(compiler, "build", project, "-o", app)
    assert run(app).stdout.strip() == "ready"
    run(compiler, "lock", project)
    assert (project / "RustV.lock").read_bytes().startswith(b"# RustV dependency lock v1\n")
    run(compiler, "check", "--locked", project)

    (lib / "RustV.toml").write_text(
        '[package]\nname="words"\nentry="lib.rv"\nversion="1.0.0"\n', encoding="utf-8")
    archive = work / "word library.zip"
    exported = run(compiler, "library", "export", lib, "-o", archive)
    pin = exported.stdout.split("SHA256 ")[1].strip()
    assert len(pin) == 64
    verified = run(compiler, "library", "verify", archive, "--sha256", pin)
    assert pin in verified.stdout
    recipient = work / "receiver"
    recipient.mkdir()
    (recipient / "main.rv").write_text('fn main() { print(greeting()); }', encoding="utf-8")
    received = recipient / "RustV.toml"
    received.write_bytes(b"# local settings\r\n[package]\r\nname = 'show'\r\n")
    run(compiler, "library", "import", archive, "--sha256", pin, "--as", "words", recipient)
    assert received.read_bytes().endswith(b'[dependencies]\r\nwords = "vendor/words-1.0.0/package"\r\n')
    before = received.read_bytes()
    run(compiler, "library", "import", archive, "--as", "words", recipient, status=1)
    assert received.read_bytes() == before
    run(compiler, "library", "import", archive, "--as", "words", "--replace", recipient)
    run(compiler, "build", "--locked", recipient, "-o", app)
    assert run(app).stdout.strip() == "ready"

    callbacks = ROOT / "tests/programs/concurrency/callback_tasks.rv"
    shutil.copyfile(callbacks, source)
    run(compiler, "build", source, "-o", app)
    assert run(app).stdout.splitlines() == [f"joined {n}" for n in (3, 0, 1, 2)] + ["done"]

    # Check the adapters through a relocated four-library kit. The command
    # has no access to the full SDK or its transport dependencies.
    assert {"db", "env", "parallel", "regex", "service", "syntax", "unicode", "url"} <= set(modules)
    shutil.copyfile(ROOT / "tests/programs/runtime/command_data.rv", source)
    run(compiler, "build", source, "-o", app)
    assert run(app).stdout == "Café / greet\n"

    # The standalone compiler supplies the location helper. At runtime, a
    # separate engine directory may provide its own converter inventory.
    source.write_text("""use std document;
use std desktop;
fn main() -> result<unit> {
    let kit = sdk_path();
    print(document.capabilities(kit));
    print(document.profile(kit)?);
    if let ok(value) = document.extract(kit,"pdf",b"%PDF-demo") {
        print(value);
        desktop.snapshot(kit,"capture",path("render.png"))?;
    } else if is_ok(desktop.snapshot(kit,"{}",path("render.png"))) {
        return err("unexpected renderer");
    }
    ok(())
}
""", encoding="utf-8")
    run(compiler, "build", source, "-o", app)
    plain = isolated.copy()
    plain.pop("RUSTV_SDK", None)
    assert run(app, env=plain).stdout.splitlines() == ["unavailable (requires bwrap and prlimit)", "none"]
    root = work / "external engines"
    tools = root / "engines/usr/bin"
    tools.mkdir(parents=True)
    for name in ("bwrap", "prlimit", "pdftotext"):
        tool = tools / name
        tool.touch(mode=0o755)
        tool.chmod(0o755)
    inventory = root / "engines/usr/share/rustv-engine-packages.tsv"
    inventory.parent.mkdir()
    inventory.write_bytes(b"abc")
    assert run(app, env=dict(plain, RUSTV_SDK=str(root))).stdout.splitlines() == [
        "pdf=available, office=unavailable, ebook=unavailable", "pdf-a9993e364706"]
    assert not (work / "render.png").exists()
    if sys.platform == "linux":
        import contract_engines
        contract_engines.install(root)
        assert run(app, env=dict(plain, RUSTV_SDK=str(root))).stdout.splitlines()[-1] == "PDF"
        assert (work / "render.png").read_bytes() == b"\x89PNG\r\n\x1a\npayload"

    # Link the timer controls against the four base libraries. Read only a
    # temporary user directory and leave the login and scheduler state alone.
    home = work / "timer home"
    home.mkdir(mode=0o700)
    timer = dict(isolated, HOME=str(home), RUSTV_TIMER_TEST=str(home), XDG_DATA_HOME=str(home),
                 XDG_CONFIG_HOME=str(home / "config"), LOCALAPPDATA=str(home), APPDATA=str(home))
    shutil.copyfile(ROOT / "tests/programs/storage/service_schedule.rv", source)
    run(compiler, "build", source, "-o", app)
    assert run(app, "status", env=timer).stdout.strip() == "not installed"
    assert not (home / "rustv/services/timer-test/schedule.json").exists()

    # Both examples must link without the full runtime, including the
    # direct record macros and the platform's local message transport.
    assert {"archive", "cli", "compression", "csv", "docopt", "dotenv", "fs", "io",
            "json", "process", "qr", "raster", "regex", "sdl", "storage", "streams",
            "system", "terminal", "toml", "wav"} <= set(modules)
    for name, output in (("command_records", "records and local streams"),
                         ("command_media", "image and archive")):
        shutil.copyfile(ROOT / f"tests/programs/runtime/{name}.rv", source)
        run(compiler, "build", source, "-o", app)
        assert run(app).stdout.strip() == output, name

    # Use the same public project commands and response verifier as the
    # full kit. No project source file should be needed to run these tools.
    project = work / "demo"
    run(compiler, "new", project)
    run(compiler, "env", "--project", project, "--set", "DEMO_KEY", input_text="synthetic_fixture\n")
    assert run(compiler, "env", "--project", project, "--example").stdout == "DEMO_KEY=\n"
    fixture = ROOT / "tests/stages/project"
    requests = (fixture / "requests.jsonl").read_text(encoding="utf-8")
    report = run(compiler, "mcp", "--stdio", "--project", project, input_text=requests)
    assert "synthetic_fixture" not in report.stdout and "synthetic_fixture" not in report.stderr
    replies = work / "replies"
    replies.write_text(report.stdout, encoding="utf-8")
    shutil.copyfile(fixture / "replies.rv", source)
    run(compiler, "build", source, "-o", app)
    run(app, replies)

    for name, expected in (("command_pool", "file 2. 1"), ("task_jobs", "tasks"), ("task_scope", "scoped"),
                           ("task_pools", "pool scopes"), ("task_stats", "ok"),
                           ("parallel", "parallel iterators"), ("local_services", "utilities"),
                           ("standalone_syntax", "syntax")):
        shutil.copyfile(callbacks.with_name(name + ".rv"), source)
        run(compiler, "build", source, "-o", app)
        assert run(app).stdout.strip() == expected, name

    source.write_text("""use std log;
fn worker() {
    log.info("start");
    sleep(2);
    log.warn("end");
}
fn main() {
    log.error("root");
    spawn worker();
    spawn worker();
}
""", encoding="utf-8")
    run(compiler, "build", source, "-o", app)
    result = run(app)
    assert not result.stdout, result
    root, *lines = result.stderr.splitlines()
    assert root == "ERROR [task=main] root", result
    jobs = {}
    for line in lines:
        match = re.fullmatch(r"(INFO|WARN) \[task=([0-9]+)\] (start|end)", line)
        assert match, line
        level, label, message = match.groups()
        jobs.setdefault(label, []).append((level, message))
    assert len(jobs) == 2, jobs
    assert all(events == [("INFO", "start"), ("WARN", "end")] for events in jobs.values()), jobs

    shutil.copyfile(ROOT / "tests/programs/runtime/command_tools.rv", source)
    run(compiler, "build", source, "-o", app)
    archive = work / "sample.tar.zst"
    assert run(app, archive).stdout.strip() == "commands"
    assert archive.read_bytes().startswith(bytes.fromhex("28b52ffd"))

    shutil.copyfile(ROOT / "tests/programs/storage/standalone_files.rv", source)
    run(compiler, "build", source, "-o", app)
    saves = work / "saves"
    saves.mkdir(mode=0o700)
    env = dict(isolated, RUSTV_STORAGE_DIR=str(saves))
    assert run(app, env=env).stdout.strip() == "files"

    # Each source is a library with a generated entry point. The isolated
    # kit must drive the child scheduler and the assertion runtime itself.
    assert "test" in modules
    shutil.copyfile(callbacks.with_name("task_clock.rv"), source)
    schedule = work / "events.txt"
    result = run(compiler, "test", "--record-time", schedule, source)
    assert "4 passed" in result.stdout, result
    events = schedule.read_text(encoding="utf-8")
    assert events.count("select cancelled") == 2 and events.count("select left") == 1, events
    assert "30000 event delivering" in events and "advance 29999" in events, events
    replay = run(compiler, "test", "--replay-time", schedule, "--repeat", "5", source)
    assert replay.stdout.count(" 5 times") == 4 and "4 passed" in replay.stdout, replay
    schedule.write_text(events.replace("event delivering", "event different"), encoding="utf-8")
    mismatch = run(compiler, "test", "--replay-time", schedule, "--filter", "before",
                   source, status=1)
    assert "time replay diverged" in mismatch.stderr, mismatch
    shutil.copyfile(callbacks.with_name("paused_clock.rv"), source)
    result = run(compiler, "test", "--virtual-time", source)
    assert "3 passed" in result.stdout, result
    source.write_text("""use std test;
fn test_value() { test.equal(3, 3); }
fn test_inactive() { test.expect(is_err(test.advance(10)), "real clock"); }
""", encoding="utf-8")
    result = run(compiler, "test", source)
    assert "2 passed" in result.stdout, result
    source.write_text("use std git; fn test_service() {}\n", encoding="utf-8")
    if developer:
        assert "1 passed" in run(compiler, "test", source).stdout
        # Build a small local history with no dependency on a user identity,
        # global hooks or a network host. Keep the checkout outside the kit.
        repo = work / "local copy"
        repo.mkdir()
        git_env = {k: v for k, v in isolated.items() if not k.startswith("GIT_")}
        git_env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                       HOME=str(work), XDG_CONFIG_HOME=str(work / "config"))
        def local_git(*args):
            run("git", "-C", repo, *args, env=git_env)
        local_git("init", "--template=", "-q", "-b", "main")
        note = repo / "note.txt"
        note.write_bytes(b"first\n")
        local_git("add", "note.txt")
        local_git("-c", "user.name=Test", "-c", "user.email=test@example.org", "commit", "-qm", "first")
        note.write_bytes(b"second\n")
        local_git("add", "note.txt")
        (repo / "other.txt").write_bytes(b"untracked")
        before = (repo / ".git/index").read_bytes()
        run(compiler, "build", ROOT / "tests/programs/storage/developer_git.rv", "-o", app)
        assert run(app, sdk, repo, env=git_env).stdout == "Repository versions agree\n"
        assert (repo / ".git/index").read_bytes() == before
    else:
        issue = run(compiler, "test", source, status=1)
        assert "full RustV SDK" in issue.stderr, issue

    for imports in ("use lantern as art;", "use sdk local_http;"):
        source.write_text(imports + " fn main() {}", encoding="utf-8")
        issue = run(compiler, "check", source, status=1)
        assert "full RustV SDK" in issue.stderr, issue

    # Install only the published archives. The JSON catalog and source
    # checker must track actual files after relocation, including partial
    # installations and package calls behind aliases.
    names = (ROOT / "tools/command-packages.txt").read_text().splitlines()
    assert names == sorted(set(names)) and len(names) == 14
    published = {p.name for p in (kit / "packages").glob("lib*.rlib")}
    assert {f"lib{name}.rlib" for name in names} <= published

    def check_packages(installed):
        entries = json.loads(run(compiler, "capabilities", "--json").stdout)["entries"]
        rows = {r["name"] for r in entries if r["kind"] == "sdk" and r["installed"]}
        assert rows == installed, rows
        feature, = [r for r in entries if r["kind"] == "feature" and r["name"] == "sdk-packages"]
        assert feature["installed"] == bool(installed)
        calls = [r for r in entries if r["kind"] == "call" and r["requires"] == "package"]
        assert {r["name"].split(".")[0] for r in calls if r["installed"]} == installed
        for row in calls:
            assert row["installed"] == (row["name"].split(".")[0] in installed), row

    check_packages(set())
    # The four base libraries can generate migrations and preview server
    # SQL. Keep the live command on a private SQLite file at every stage.
    db_env = {k: v for k, v in isolated.items() if not k.upper().startswith("DB_")}
    db_env["DB_ADAPTER"] = "sqlite"

    def database(*args, status=0):
        return run(compiler, "db", *args, "--project", project, status=status, env=db_env)

    database("new", "create_books", "title:string:unique")
    assert "IDENTITY" in database("plan", "--adapter", "mssql").stdout
    assert "database adapter unavailable" in database("version", status=1).stderr
    assert not (project / "db/development.sqlite3").exists()
    (sdk / "packages").mkdir()
    install(["packages/libgzip.rlib"])
    check_packages({"gzip"})
    run(compiler, "run", ROOT / "tests/programs/packages/gzip.rv")
    command = ROOT / "tests/programs/packages/standalone.rv"
    issue = run(compiler, "check", "--fast", "--for", "installed", command, status=1)
    assert "standalone SDK" in issue.stderr, issue.stderr
    install([f"packages/lib{name}.rlib" for name in names if name != "gzip"])
    # A relocated kit can have the package archives but lack their shared driver.
    check_packages(set(names) - {"sqlite", "sqlite_store"})
    lending = ROOT / "examples/database/lending.rv"
    issue = run(compiler, "check", "--fast", "--for", "installed", lending, status=1)
    assert "sqlite" in issue.stderr and "standalone SDK" in issue.stderr, issue.stderr
    install(["stdlib-deps/librustv_sqlite.rlib"])
    check_packages(set(names))
    database("migrate")
    report = json.loads(database("status", "--json").stdout)
    assert report["consistent"] and report["pending"] == 0 and report["current_version"] != "0", report
    database("rollback")
    assert database("version").stdout.strip() == "0"
    run(compiler, "check", "--fast", "--for", "installed", lending)
    run(compiler, "test", lending)
    for flags in [(), ("--fast", "--for", "installed")]:
        run(compiler, "check", *flags, command)
    run(compiler, "build", command, "-o", app)
    assert run(app).stdout == "Verified directory, gzip, ZIP and HTTP packages\n"
    metrics = run(compiler, "test", ROOT / "tests/contracts/support.rv",
                  ROOT / "tests/contracts/stdlib/sdk_metrics.rv", env=dict(isolated, RUSTV_CASES="4"))
    assert "3 passed" in metrics.stdout, metrics
    source.write_text('use sdk gzip as pack; fn main() -> result<unit> { '
                      'let data = await_rust(pack.compress(b"abc", 3))?; ok(()) }', encoding="utf-8")
    run(compiler, "run", source)
    source.write_text("use sdk gitbox_storage; fn main() {}", encoding="utf-8")
    issue = run(compiler, "check", source, status=1)
    assert "standalone SDK" in issue.stderr and "gitbox_storage" in issue.stderr, issue.stderr

    # Exercise page I/O before installing the audio target. Empty WAV
    # files exercise the reader without opening a physical audio device.
    install(["librustv_parquet.rlib", "stdlib-deps/libsnap.rlib", "stdlib-deps/libzstd.rlib"])
    (work / "build").mkdir(exist_ok=True)
    shutil.copyfile(ROOT / "tests/programs/formats/parquet_browser.rv", source)
    run(compiler, "build", source, "-o", app)
    run(app)
    install(["librustv_audio.rlib", "stdlib-deps/librustv_audio_device.rlib"])
    shutil.copyfile(ROOT / "tests/contracts/stdlib/audio.rv", source)
    support = work / "support.rv"
    shutil.copyfile(ROOT / "tests/contracts/support.rv", support)
    audio = run(compiler, "test", source, support)
    assert "2 passed" in audio.stdout, audio

    # Resolve the complete API surface and link all modules together.
    references = work / "public.rs"
    references.write_text("".join(exports), encoding="utf-8")
    run("rustc", "--edition=2021", "--emit=metadata", "--crate-type=lib", "-Aunused_imports",
        "--extern", f"rustv_modules={sdk / 'librustv_modules.rlib'}",
        "--extern", f"rustv_audio={sdk / 'librustv_audio.rlib'}",
        "--extern", f"rustv_parquet={sdk / 'librustv_parquet.rlib'}",
        "-L", f"dependency={sdk}", "-L", f"dependency={sdk / 'stdlib-deps'}", references)
    source.write_text("".join(f"use std {m};\n" for m in modules) + COMMAND, encoding="utf-8")
    run(compiler, "build", source, "-o", app)
    assert run(app, status=7).stdout == "RUSTV\n"

    for module in ("crypto", "mssql", "mysql", "postgres", "git", "lfs", "vault"):
        if module in modules:
            continue
        for body in ("", "spawn sleep(1);"):
            source.write_text(f"use std {module}; fn main() {{ {body} }}", encoding="utf-8")
            issue = run(compiler, "check", source, status=1)
            assert "full RustV SDK" in issue.stderr, (module, body, issue.stderr)
    print(f"{len(modules)} imports, {len(exports)} exports, four base libraries, Parquet, audio, project tools, records, TCP, UDP, HTTP, WebSockets, local messages, graphics, file digests, missing engines, child tasks and test replay passed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="Standalone SDK ", dir=ROOT / "build") as folder:
        assert sys.argv[2:] in ([], ["--service"], ["--developer"])
        check(Path(sys.argv[1]).resolve(), Path(folder), service=bool(sys.argv[2:]),
              developer=sys.argv[2:] == ["--developer"])
