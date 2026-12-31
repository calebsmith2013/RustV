# SPDX-License-Identifier: GPL-3.0-only
"""Compare source-only target diagnostics and editor snapshots with no SDK."""
import json
import os
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from module_examples import STAGES


def query(*args, success=True, packet=None):
    run = subprocess.run([compiler, *args], cwd=root, env=env, input=packet,
                         capture_output=True, timeout=20)
    assert (run.returncode == 0) == success, (args, run.stderr, run.stdout[:400])
    return run


def command_profile(driver):
    # Check the installed-file probes without building or executing a kit.
    with TemporaryDirectory(dir=root) as directory:
        kit = Path(directory)
        tool = kit / driver.name
        shutil.copy2(driver, tool)
        (kit / "packages").mkdir()
        (kit / "packages/libsqlite.rlib").touch()
        modules = kit / "standalone.modules"
        modules.write_text("hash\nencoding\n", encoding="utf-8")

        def report(*args):
            data = json.loads(subprocess.check_output(
                [tool, "capabilities", "--json", *args], cwd=kit, env=env, timeout=20))
            assert data["profile"] == "standalone"
            return {(item["kind"], item["name"]): item["installed"] for item in data["entries"]}

        partial = report()
        package = [("feature", "sdk-packages"), ("sdk", "sqlite"), ("call", "sqlite.read_snapshot")]
        assert not any(partial[key] for key in package)
        assert not partial["call", "hash.equal"]
        (kit / "stdlib-deps").mkdir()
        (kit / "stdlib-deps/librustv_sqlite.rlib").touch()
        modules.write_text("hash\nencoding\ncrypto\n", encoding="utf-8")
        complete = report()
        assert all(complete[key] for key in package)
        assert complete["call", "hash.equal"]
        assert not complete["sdk", "sqlite_store"]
        for kind, name in package:
            assert report(name) == {(kind, name): True}


def early_reader():
    # Close the only reader before launch so the result is independent
    # of the amount of output and the scheduler.
    for args in [("--help",), ("-h",), ("--version",), ("--sdl",), ("--lantern",),
                 ("--modules", "--sync"), ("capabilities", "--json")]:
        read, write = os.pipe()
        os.close(read)
        with os.fdopen(write, "wb") as sink:
            result = subprocess.run([compiler, *args], cwd=root, env=env, stdout=sink,
                                    stderr=subprocess.PIPE, timeout=20)
        assert result.returncode == 0 and not result.stderr, (args, result)
    # A different write error must still reach the caller.
    if Path("/dev/full").is_char_device():
        with open("/dev/full", "wb", buffering=0) as sink:
            result = subprocess.run([compiler, "--version"], cwd=root, env=env, stdout=sink,
                                    stderr=subprocess.PIPE, timeout=20)
        assert result.returncode == 1 and result.stderr.startswith(b"rustv:"), result


def blocked(mode, source, needle, message, hint):
    app.write_text(source, encoding="utf-8")
    args = ["check", "--fast", "--for", mode, app]
    run = query(*args, "--json", success=False)
    result = json.loads(run.stdout)
    assert not result["ok"] and not run.stderr, run
    issue = result["diagnostics"][0]
    assert message in issue["message"] and hint in " ".join(issue["help"]), issue
    at = issue["location"]
    assert source.encode()[at["start"]:at["end"]].decode() == needle, issue
    plain = query(*args, success=False).stderr.decode()
    assert f'{app.name}:{at["line"]}:{at["column"]}:' in plain, plain
    assert message in plain and hint in plain, plain
    return issue


def packet(source):
    body = json.dumps([[str(app), source]]).encode()
    return f"Content-Length: {len(body)}\r\n\r\n".encode() + body


def responses(stream):
    while stream:
        header, rest = stream.split(b"\r\n\r\n", 1)
        size = int(header.split(b": ")[1])
        yield json.loads(rest[:size])
        stream = rest[size:]


with TemporaryDirectory(prefix="RustV targets ") as tmp:
    root = Path(tmp).resolve()
    env = dict(os.environ, PATH="", TMPDIR=str(root / "missing"), CARGO_HOME=str(root / "missing"))
    app = root / "main.rv"
    previous = None
    for i, driver in enumerate(STAGES):
        compiler = root / f"driver{i}{driver.suffix}"
        shutil.copy2(driver, compiler)
        early_reader()
        command_profile(compiler)
        assert query("--help").stdout == query("-h").stdout
        plain = query("capabilities").stdout
        structured = query("capabilities", "--json").stdout
        assert previous in (None, (plain, structured)), "stage changed capability output"
        previous = plain, structured
        result = json.loads(structured)
        entries = {(x["kind"], x["name"]): x for x in result["entries"]}
        assert len(entries) == len(result["entries"])
        assert entries["feature", "fixed-arrays"]["targets"] == ["full", "portable", "sync", "web", "playground"]
        for call in ("url.ip", "url.network", "url.contains_ip", "url.contains_network", "url.segment", "url.decode_segment"):
            assert entries["call", call]["targets"] == entries["feature", "fixed-arrays"]["targets"]
        for name in ("parse", "host", "resolve", "scoped", "text"):
            assert entries["call", "url." + name]["targets"] == ["full", "portable", "web", "playground"]
        assert not entries["call", "lantern.run"]["installed"]
        assert "playground" not in entries["feature", "spawn"]["targets"]
        assert "web" not in entries["call", "encoding.open_aes256_gcm"]["targets"]
        for operation in ("path", "path_text"):
            assert "sync" in entries["call", operation]["targets"]
        assert "sync" in entries["call", "unicode.utf16"]["targets"]
        assert "sync" not in entries["call", "unicode.graphemes"]["targets"]
        for key in ("http.get", "fixed-arrays", "url.ip"):
            item, = json.loads(query("capabilities", key, "--json").stdout)["entries"]
            assert entries[item["kind"], key] == item
        assert entries["call", "process.capture_command"]["targets"] == ["full", "portable"]
        source = 'use std http as web;\nfn main() {}\n'
        assert entries["call", "http.get"]["targets"] == ["full", "portable"]
        assert entries["call", "http.get"]["requires"] == "http"
        assert entries["call", "http.listen"]["targets"] == ["full"]
        for stream in ("stdin", "stdout", "stderr"):
            assert "web" in entries["call", "io." + stream + "_terminal"]["targets"]
        blocked("portable", source, "http", "std http", "sdk add http")
        query("check", "--fast", app)
        query("check", "--for", "full", app)
        blocked("installed", "use lantern; fn main() { lantern.run(scene, state, draw); }",
                "run", "lantern.run", "sdk add lantern")
        for name in ("parse", "host", "resolve", "scoped", "text"):
            source = f"use std url as u; fn main() {{ let f = u.{name}; }}"
            blocked("sync", source, name, "url." + name, "native")
            for mode in ("web", "playground"):
                query("check", "--fast", "--for", mode, app)
        blocked("sync", 'use std unicode as u; fn main() { let n = u.graphemes("π"); }',
                "graphemes", "unicode.graphemes", "native")
        # An annotation should name the same restricted type and point to
        # the same member with or without another synchronous import.
        for module, item, hint in (("encoding", "Sha1", "conversions"), ("encoding", "Sha256", "conversions"),
                                   ("stats", "Table", "native SDK"), ("url", "Url", "CIDR")):
            for extra in ("", "use std unicode; "):
                source = f"{extra}use std {module} as lib; fn visit(lib.{item} arg) {{}} fn main() {{}}"
                blocked("sync", source, item, module + "." + item, hint)
        blocked("web", "use sdk local_package; fn main() {}",
                "local_package", "sdk local_package", "native")
        blocked("installed", "use sdk local_package; fn main() {}",
                "local_package", "sdk local_package", "rustv doctor")
        blocked("web", 'use std random; fn main() { let generator = random.hc128(none()); }',
                "hc128", "random.hc128", "native")
        blocked("portable", 'use std json as j; fn main() { let n = j.read_zstd(path("a"), 1, 1); }',
                "read_zstd", "json.read_zstd", "full SDK")
        blocked("playground", "use std csv; csv struct Row(text name); fn main() {}",
                "csv", "csv-records", "native")
        blocked("playground", "fn task() {} fn main() { spawn task(); }", "spawn", "spawn", "native")
        error = 'fn main() { print("🐾"); sleep(4); }'
        issue = blocked("playground", error, "sleep", "sleep", "native")
        valid = 'fn main() { let n = array[4, 6]; print(int_text(n[1])); }'
        app.write_text(valid, encoding="utf-8")
        for mode in ("full", "sync", "portable", "web", "playground"):
            query("check", "--fast", "--for", mode, app)
        for name in ("option.try_map", "result.using"):
            assert entries["call", name]["targets"] == entries["feature", "fixed-arrays"]["targets"]
        app.write_text(((Path(__file__).resolve().parents[1] / "programs/runtime/validation.rv")).read_text(encoding="utf-8"), encoding="utf-8")
        query("check", "--for", "playground", app)
        shadow = 'fn text_byte_at(int n) { print(int_text(n)); } fn main() { text_byte_at(2); }'
        app.write_text(shadow, encoding="utf-8")
        query("check", "--for", "playground", app)
        # Unsaved edits in one long-running stream. A failed edit must
        # neither replace the successful snapshot nor contaminate a fix.
        stream = query("lsp", "--check-stream", "--for", "playground",
                       packet=b"".join(map(packet, [valid, error, valid, shadow]))).stdout
        initial, bad, fixed, local = responses(stream)
        assert bad["diagnostics"][0] == issue, bad
        assert not any(x["errors"] for x in (initial, fixed, local))
        assert "unknown check target" in query("check", "--for", "mobile", app, success=False).stderr.decode()
        for options in [("--for",), ("--for", "mobile", "--for", "full"),
                        ("--for", "sync", "--for", "full"), ("--for", "--fast")]:
            direct = query("check", *options, success=False)
            server = query("lsp", "--check-stream", *options, success=False)
            assert direct.stderr == server.stderr and b"usage: rustv capabilities" in direct.stderr, options
        invalid = query("check", "--for", "--lib", "mobile", success=False)
        assert b'unknown check target "mobile"' in invalid.stderr
        structured = query("check", "--json", "--for", "--lib", "mobile", success=False)
        assert 'unknown check target "--lib"' in json.loads(structured.stdout)["diagnostics"][0]["message"]
        assert "unknown capability" in query("capabilities", "no.such.call", success=False).stderr.decode()
        assert not (root / "missing").exists()
print("Target inventories, aliases, features, source positions, shadowing and editor recovery passed without an SDK")
