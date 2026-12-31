# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the local SDK commands without contacting the network or changing the home profile."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv").resolve()
release = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
version = (ROOT / "VERSION").read_text().strip()

with tempfile.TemporaryDirectory(prefix="RustV SDK ") as tmp:
    # The CLI canonicalizes file URLs. macOS often puts TMPDIR under
    # /var/folders, which resolves to /private/var/folders.
    work = Path(tmp).resolve()
    site = work / "manual #1 + 100% ✓"
    site.mkdir()
    index = site / "index.html"
    index.write_text("offline")
    env = dict(os.environ, RUSTV_DOCS=str(site))

    def run(*args, fail=None, cmd=driver):
        result = subprocess.run([cmd, *args], env=env, cwd=work, text=True, capture_output=True, timeout=600)
        if fail is None:
            assert result.returncode == 0, (args, result)
        else:
            assert result.returncode and fail in result.stderr, (args, fail, result)
        return result.stdout.strip()

    assert run("docs", "--print") == index.as_uri()
    assert run("docs", "--print", "find", "x&y") == index.as_uri() + "#api?q=find%20x%26y"
    assert run("docs", "--api", "test.equal", "--print") == index.as_uri() + "#api/test.equal"
    assert run("docs", "--play", "jelly", "--print").endswith("#play/jelly")
    assert run("docs", "--guide", "language", "--print").endswith("#guide/language")
    assert run("docs", "--gallery", "--print").endswith("#gallery")
    run("docs", "--print", "--api", "invalid&name", fail="usage")
    assert run("docs", "雪", "--print", "é/#%") == index.as_uri() + "#api?q=%E9%9B%AA%20%C3%A9%2F%23%25"
    assert run("docs", "--print", "--play") == index.as_uri() + "#play/hello"
    assert "usage: rustv docs" in run("docs", "--help")
    run("docs", "--print", "--print", fail="usage")
    run("docs", "--print", "--guide", ".. /", fail="usage")
    run("docs", "--unknown", fail="usage")
    index.unlink()
    run("docs", "--print", fail="RUSTV_DOCS")
    detached = work / driver.name
    shutil.copy2(driver, detached)
    for words in (("--full",), ("--quick", "--quick"), ("--quick", "extra")):
        run("doctor", *words, cmd=detached, fail="usage: rustv doctor [--quick]")
    run("doctor", "--quick", cmd=detached, fail="SDK checks failed")
    assert "compile, link and run" in run("doctor")
    quick = run("doctor", "--quick")
    assert "compile, link and run" not in quick
    assert "matching manual missing" in quick and "RustV.toml reader" in quick, quick
    index.write_text("offline")
    (site / "compiled").mkdir()
    manifest = site / "compiled/playground.json"
    for value, matches in [(f'{{"version":"{version}"}}', True), ('{"version":false}', False),
                           ('{"version":"old"}', False), ('{', False)]:
        manifest.write_text(value)
        line = run("doctor", "--quick")
        assert ("offline manual and browser player" in line) == matches, line
        assert ("matching manual missing" in line) != matches, line
    index.unlink()
    if "Lantern core." in quick:
        for suffix in ("rmeta", "rlib"):
            name = "librustv_visual_check." + suffix
            assert "ok  " + name in quick, quick
        # The native driver can inspect a detached core without a target manifest.
        if "  target: " not in quick:
            for file in ("rustv-import", "sdk.version", "librustv_std.rlib", "librustv_modules.rlib",
                         "librustv_lantern.rlib", "librustv_visual_check.rmeta"):
                (work / file).touch()
            run("doctor", "--quick", cmd=detached, fail="librustv_visual_check.rlib")
            (work / "librustv_visual_check.rlib").touch()
            (work / "librustv_visual_check.rmeta").unlink()
            run("doctor", "--quick", cmd=detached, fail="librustv_visual_check.rmeta")
            # A receipt advertises a download. Installed files take precedence.
            (work / "librustv_visual_check.rmeta").touch()
            http = work / "components/http"
            http.mkdir(parents=True)
            (work / "components/http.sha256").touch()
            (work / "sdk.version").write_bytes(b"rustc test\r\nhost: local\r\nhost: ignored\r\n")
            missing = run("doctor", "--quick", cmd=detached)
            assert "rustv sdk add http" in missing and "host: local" in missing and "host: ignored" not in missing
            (http / "librustv_http.rlib").touch()
            installed = run("doctor", "--quick", cmd=detached)
            assert "HTTP and HTTPS client" in installed and "rustv sdk add http" not in installed
    env.pop("RUSTV_DOCS")
    dest = work / "chosen kit"
    assert "newer SDK" in run("update", "--check", "--version", "9.9.9", "--prefix", dest)
    assert version in run("update", "--version", "0.0.2", "--check")
    for bad in ["1.0", "../x", "0.0.2/other", "0.0.-1", "01.0.3", "1.0.1\n", "1.2.3-dev-dev",
                "4294967296.0.0", "0.0.18446744073709551616", "1.2.3_0", "1.0.+1"]:
        run("update", "--version", bad, "--check", fail="expected a RustV version")
    assert "newer SDK" in run("update", "--check", "--version", "4294967295.0.0")
    for flag in ("--lantern", "--check", "--no-path"):
        run("update", flag, flag, fail="usage: rustv update")
    run("update", "--prefix", dest, "--prefix", dest, fail="duplicate --prefix")
    assert "usage: rustv update" in run("update", "--from", work, "-h")
    local = work / "local SDK"
    local.mkdir()
    (local / "SHA256SUMS").touch()
    assert run("update", "--lantern", "--check", "--from", local, "--prefix", dest) == (
        f"Installed RustV {version}\nSelected RustV {version}"
    )
    if os.name != "nt":
        # Preserve native directory bytes while requiring a text version.
        path = local / os.fsdecode(b"kit-\xff")
        path.mkdir()
        (path / "SHA256SUMS").touch()
        assert version in run("update", "--from", path, "--check")
        run("update", "--version", path, "--check", fail="expected a version")
        read_end, write_end = os.pipe()
        os.close(read_end)
        with os.fdopen(write_end, "wb") as pipe:
            closed = subprocess.run([driver, "update", "--check", "--version", "1.0.0"],
                                    cwd=work, env=env, stdout=pipe, stderr=subprocess.PIPE, timeout=60)
        assert closed.returncode and closed.stderr and b"panicked" not in closed.stderr, closed
        # Return only the effective URL. No network or downloaded code.
        curl = work / "curl"
        curl.write_text("#!/bin/sh\nprintf '%s' \"$RUSTV_TEST_REDIRECT\"\n")
        curl.chmod(0o755)
        original = env
        env = dict(env, PATH=str(work) + os.pathsep + env["PATH"])
        repo = "https://github.com/ktheindifferent/RustV/releases"
        env["RUSTV_TEST_REDIRECT"] = repo + "/tag/v0.0.1"
        assert run("update").endswith("Already up to date.")
        env["RUSTV_TEST_REDIRECT"] = repo + "/tag/v9.0.0"
        assert run("update", "--check").endswith("A newer SDK is available.")
        env["RUSTV_TEST_REDIRECT"] += "-dev"
        run("update", "--check", fail="expected a stable release")
        env["RUSTV_TEST_REDIRECT"] = "https://example.invalid/releases/tag/v9.0.0"
        run("update", "--check", fail="unexpected GitHub release redirect")
        env = original
    run("update", "--check", "--version", "0.0.8-dev", fail="needs --from")
    run("update", "--from", work, "--prefix", dest, fail="missing SHA256SUMS")
    assert not dest.exists()
    if release:
        # An optional distribution lets the packaged tests exercise the full
        # update including real verification and switching both commands.
        selected = os.environ.get("RUSTV_TEST_RELEASE", version)
        args = ["update", "--prefix", dest, "--version", selected, "--no-path"]
        run(*args, "--from", release)
        if os.name == "nt":
            target = next(dest.glob(f"{selected}-*/rustv1.exe"))
        else:
            target = dest / "bin/rustv1"
            assert (dest / "bin/rustv").samefile(target)
        assert run("--version", cmd=target) == "rustv " + selected
        previous = target.resolve()
        broken = work / "broken"
        broken.mkdir()
        (broken / "SHA256SUMS").write_bytes((release / "SHA256SUMS").read_bytes())
        for archive in release.glob("*-portable-sdk.*"):
            (broken / archive.name).write_bytes(b"invalid")
        run("update", "--version", "9.9.9", "--prefix", dest, "--from", broken, "--no-path",
            fail="Checksum mismatch")
        assert target.resolve() == previous and run("--version", cmd=target) == "rustv " + selected
        assert not list(dest.rglob(".install-*"))
    print(driver.name, "checked SDK diagnostics, local manual URLs and update selection",
          "including verified install and bad checksum rollback" if release else "")
