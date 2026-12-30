# SPDX-License-Identifier: GPL-3.0-only
"""Install a release archive into an isolated prefix and test the installed SDK."""
from pathlib import Path
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

from portable_release import qualify, ROOT
from portable_sdk import check_profile
from play_server import verify as verify_preview
from studio_mcp import verify_worker
sys.path.insert(0, str(ROOT / "tools"))
from package_portable_release import HOSTS


def bundled_rust(work, kit):
    """Build a dependency-free Cargo project without using rustup or the network."""
    tools = kit / "toolchain/rust/bin"
    env = dict(os.environ, PATH=str(tools) + os.pathsep + os.environ["PATH"],
               CARGO_HOME=str(work / "cargo-home"))
    for name in ("RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTFLAGS",
                 "CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR", "RUSTUP_TOOLCHAIN"):
        env.pop(name, None)
    project = work / "rust-example"
    (project / "src").mkdir(parents=True)
    (project / "Cargo.toml").write_text(
        '[package]\nname = "hello"\nversion = "0.1.0"\nedition = "2021"\n[workspace]\n')
    (project / "src/main.rs").write_text('fn main() { println!("Hello, Cargo!"); }\n')
    cargo = tools / ("cargo.exe" if os.name == "nt" else "cargo")
    assert subprocess.check_output([cargo, "run", "--offline", "--quiet"], env=env, cwd=project,
                                   text=True, timeout=180) == "Hello, Cargo!\n"


def windows_path(dist, prefix, kit):
    # Use the same script block as the online command in an isolated session.
    script = r"""
$ErrorActionPreference = 'Stop'
$run = [scriptblock]::Create([IO.File]::ReadAllText($env:INSTALLER))
$env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
& $run -From $env:DIST -InstallRoot $env:PREFIX -Release $env:TEST_RELEASE -SessionOnly
$first = $env:Path
& $run -From $env:DIST -InstallRoot $env:PREFIX -Release $env:TEST_RELEASE -SessionOnly
if ($first -ne $env:Path) { throw 'PATH changed on repeat install' }
$selected = @{}
foreach ($name in 'cargo.exe', 'rustc.exe', 'rustv1.exe', 'rustv.exe') {
    $selected[$name] = (Get-Command $name -CommandType Application -ErrorAction Stop).Path
    Write-Host "Resolved $name at $($selected[$name])"
    & $name --version
    if ($LASTEXITCODE -ne 0) { throw "$name failed on PATH" }
}
[IO.File]::WriteAllText($env:RESOLVED_PATHS, ($selected | ConvertTo-Json -Compress))
"""
    report = prefix / "resolved-paths.json"
    env = dict(os.environ, INSTALLER=str(ROOT / "install.ps1"), RESOLVED_PATHS=str(report),
               DIST=str(dist), PREFIX=str(prefix), TEST_RELEASE=(ROOT / "VERSION").read_text().strip())
    subprocess.run([shutil.which("pwsh") or "powershell.exe", "-NoProfile", "-NonInteractive",
                    "-Command", script], env=env, timeout=120, check=True)
    # TEMP may use a short (8.3) username while PowerShell reports the long path.
    selected = json.loads(report.read_text(encoding="utf-8-sig"))
    for name in ("rustv.exe", "rustv1.exe", "rustc.exe", "cargo.exe"):
        expected = kit / name if name.startswith("rustv") else kit / "toolchain/rust/bin" / name
        print(f"Checking {selected[name]} against {expected}", flush=True)
        assert expected.samefile(selected[name]), (expected, selected[name])


def exercise(dist, target, *, language_only=False, previous=()):
    windows = os.name == "nt"
    platform = HOSTS[target]
    version = (ROOT / "VERSION").read_text().strip()
    filename = f"rustv-{platform}-portable-sdk" + (".zip" if windows else ".tar.gz")

    def install(source, prefix, *, result=None, home=None, no_path=False, path=None,
                lantern=False, revision=version):
        env = os.environ.copy()
        if windows:
            command = [shutil.which("pwsh") or "powershell.exe", "-NoProfile", "-NonInteractive",
                       "-File", ROOT / "install.ps1", "-From", source, "-InstallRoot", prefix, "-NoPath"]
        else:
            command = ["sh", ROOT / "install.sh", "--from", source]
            if path is not None:
                env["PATH"] = str(path)
            if home is None:
                command.extend(["--prefix", prefix])
            else:
                env["HOME"] = str(home)
                env["SHELL"] = ""  # Bash sets an unset SHELL from the user database.
            if no_path:
                command.append("--no-path")
        if lantern:
            command.append("-Lantern" if windows else "--lantern")
        if revision != version or revision.endswith("-dev"):
            # Development builds keep the public installers pinned to stable.
            command.extend(["-Release" if windows else "--release", revision])
        run = subprocess.run(command, capture_output=True, text=True, timeout=600, env=env)
        if result is None:
            assert run.returncode == 0, (run.stdout, run.stderr)
            assert f"rustv {revision}" in run.stdout
        else:
            assert run.returncode != 0 and result in run.stderr, (run.stdout, run.stderr)

    with tempfile.TemporaryDirectory(prefix="rustv installation ") as tmp:
        work = Path(tmp)
        home = work / "user tools"
        prefix = home if windows else home / ".local"
        bad = work / "corrupt"
        bad.mkdir()
        (bad / filename).write_bytes(b"incomplete download")
        shutil.copyfile(dist / "SHA256SUMS", bad / "SHA256SUMS")
        install(bad, prefix, result="Checksum mismatch")
        assert not list(prefix.rglob(".install-*"))
        assert not list(prefix.rglob("rustv1*"))
        (bad / "SHA256SUMS").write_bytes(b"")
        install(bad, prefix, result="Missing or ambiguous checksum")
        (bad / "SHA256SUMS").write_bytes((dist / "SHA256SUMS").read_bytes() * 2)
        install(bad, prefix, result="Missing or ambiguous checksum")
        installed = prefix if windows else prefix / "share/rustv"
        kit = installed / f"{version}-{platform}"
        for stable, archives in previous:
            upgrade_root = work / f"upgrade from {stable}"
            upgrade_kit = (upgrade_root if windows else upgrade_root / "share/rustv") / kit.name
            install(archives, upgrade_root, revision=stable)
            old = upgrade_kit.parent / f"{stable}-{platform}"
            command = old / ("rustv.exe" if windows else "rustv")
            assert subprocess.check_output([command, "--version"], text=True).strip() == f"rustv {stable}"
            def compare_projects(driver):
                cases = [ROOT / "tests/programs/language/portable_language.rv"]
                if stable == "0.0.9":
                    cases.extend([ROOT / "examples/modules", ROOT / "examples/sensor_peaks.rv"])
                outputs = []
                for case in cases:
                    run = subprocess.run([driver, "run", case], cwd=work, timeout=180, capture_output=True)
                    assert run.returncode == 0, (case, run.stderr)
                    outputs.append((run.returncode, run.stdout, run.stderr))
                if stable == "0.0.9":
                    doc = subprocess.check_output([driver, "doc", "--json", cases[1]], cwd=work, timeout=180)
                    public = sorted((item["qualified"], item["signature"]) for item in json.loads(doc)["items"])
                    assert public
                    outputs.append(public)
                return outputs

            before = compare_projects(command)
            update = [command, "update", "--from", dist, "--version", version, "--prefix", upgrade_root,
                      "--no-path"]
            check = subprocess.check_output([*update, "--check"], cwd=work, text=True, timeout=60)
            assert "A newer SDK is available." in check and not upgrade_kit.exists(), check
            # The published 0.0.4 updater starts Windows PowerShell. Give
            # that child its normal module path even under a pwsh runner.
            env = os.environ.copy()
            if windows:
                env.pop("PSMODULEPATH", None)
            shutil.copyfile(dist / "SHA256SUMS", bad / "SHA256SUMS")
            broken = [bad if arg == dist else arg for arg in update]
            failed = subprocess.run(broken, cwd=work, env=env, capture_output=True, timeout=180)
            assert failed.returncode and b"Checksum mismatch" in failed.stderr, failed
            assert not upgrade_kit.exists()
            active = command if windows else upgrade_root / "bin/rustv"
            assert subprocess.check_output([active, "--version"], cwd=work).strip() == f"rustv {stable}".encode()
            subprocess.run(update, cwd=work, env=env, check=True, timeout=600)
            assert command.exists() and upgrade_kit.is_dir()
            upgraded = upgrade_kit / "rustv.exe" if windows else active
            assert subprocess.check_output([upgraded, "--version"], text=True).strip() == f"rustv {version}"
            assert compare_projects(upgraded) == before
            if stable == "0.0.9":
                # Use the actual updated command before removing the installation.
                subprocess.run([sys.executable, ROOT / "tests/stages/station_project.py", upgraded],
                               cwd=work, check=True, timeout=600)
            shutil.rmtree(upgrade_root)
            print(f"{platform} passed offline upgrade from {stable} to {version}", flush=True)
        install(dist, prefix)
        driver = kit / "rustv1.exe" if windows else prefix / "bin/rustv1"
        primary = kit / "rustv.exe" if windows else prefix / "bin/rustv"
        assert subprocess.check_output([primary, "--version"], text=True).strip() == f"rustv {version}"
        assert driver.is_file() and (kit / "site/index.html").is_file()
        if "-linux-" in target and not language_only:
            help_text = subprocess.check_output([primary, "ide", "--help"], text=True, timeout=30)
            assert "rustv-ide" in help_text
            verify_worker(kit)
        check_profile(primary, [kit], work, os.environ)
        subprocess.run([sys.executable, ROOT / "tests/compiler/lsp.py", primary], cwd=work,
                       check=True, timeout=180)
        for suite in ("sdk/package_namespaces", "library/library_archive", "stages/application_images", "stages/application_bundle", "stages/console"):
            subprocess.run([sys.executable, ROOT / f"tests/{suite}.py", primary], cwd=work,
                           check=True, timeout=420)
        subprocess.run([sys.executable, ROOT / "tests/stages/task_channels.py", primary], cwd=work,
                       check=True, timeout=300)
        subprocess.run([sys.executable, ROOT / "tests/stages/task_deadlines.py", primary], cwd=work,
                       check=True, timeout=300)
        subprocess.run([sys.executable, ROOT / "tests/stages/detailed_errors.py", primary], cwd=work,
                       check=True, timeout=300)
        subprocess.run([sys.executable, ROOT / "tests/stages/runtime_sites.py", primary], cwd=work,
                       check=True, timeout=300)
        assert subprocess.check_output([primary, "run", ROOT / "tests/programs/network/net.rv"], cwd=work,
                                       text=True, timeout=180) == "network\n"
        assert subprocess.check_output([primary, "run", ROOT / "tests/programs/formats/crypto.rv"], cwd=work,
                                       text=True, timeout=180) == "crypto\n"
        assert subprocess.check_output([primary, "run", ROOT / "tests/programs/collections/collections.rv"], cwd=work,
                                       text=True, timeout=180) == "Em, Ari, Mai, Teo\n"
        assert subprocess.check_output([primary, "run", ROOT / "tests/programs/language/portable_language.rv"], cwd=work,
                                       text=True, timeout=180) == "milk 00->04, tea 02->05\n"
        if not language_only:
            report = work / "inventory report.html"
            subprocess.run([primary, "web", "--playground", "--console", ROOT / "tests/programs/language/portable_language.rv",
                            "-o", report], cwd=work, check=True, timeout=180)
            assert b'"console":true' in report.read_bytes()
        assert subprocess.check_output([primary, "run", ROOT / "tests/programs/media/spectrum.rv"], cwd=work,
                                       text=True, timeout=180) == "440 Hz, 3 windows\n"
        assert subprocess.check_output([primary, "run", ROOT / "tests/programs/media/filters.rv"], cwd=work,
                                       text=True, timeout=180) == "RGBA filters and overlays\n"
        # Run the compiler found through the installed command from outside
        # the checkout, including checks that need no native backend.
        for check in ("stages/source_diagnostics.py", "stages/inference_holes.py", "stages/value_transfers.py",
                      "stages/stream_traits.py", "stages/parallel.py", "sdk/target_parity.py", "stages/glob_paths.py",
                      "stages/windows_arguments.py", "stages/terminal_colors.py", "stages/terminal_detection.py",
                      "library/file_streams.py", "stages/format_fields.py", "stages/json_stream.py",
                      "stages/csv_index.py", "stages/xml_stream.py", "stages/toml_queries.py", "stages/wav_codec.py", "stages/wav_read.py", "stages/color_core.py", "stages/seeded.py",
                      "stages/indexed_reads.py", "stages/integer_math.py", "stages/library_functions.py", "stages/supertraits.py",
                      "stages/runtime_selection.py", "stages/storage.py", "stages/desktop_actions.py", "stages/scene_motion.py"):
            subprocess.run([sys.executable, ROOT / "tests" / check, primary], cwd=work,
                           check=True, timeout=300)
        marker = kit / "keep local changes.txt"
        marker.write_text("unchanged")
        install(dist, prefix)
        assert marker.read_text() == "unchanged"
        bundled_rust(work, kit)
        if windows:
            windows_path(dist, prefix, kit)
            # Exercise this SDK's embedded installer with a broken module
            # search path, a new prefix and an invalid archive.
            shutil.copyfile(dist / "SHA256SUMS", bad / "SHA256SUMS")
            other = work / "failed update"
            env = dict(os.environ, PSMODULEPATH=str(work / "no modules"))
            attempt = subprocess.run([primary, "update", "--from", bad, "--prefix", other, "--no-path"],
                                     cwd=work, env=env, capture_output=True, text=True, timeout=90)
            assert attempt.returncode and "Checksum mismatch" in attempt.stderr, attempt
            assert not list(other.rglob(".install-*")) and not list(other.rglob("rustv*.exe"))
        else:
            # Exercise the default location without changing the caller's profile.
            profile = home / ".profile"
            profile.write_text("# existing settings\n")
            install(dist, prefix, home=home, no_path=True)
            assert profile.read_text() == "# existing settings\n"
            tools = kit / "toolchain/rust/bin"
            for index, existing in enumerate([("rustc", "cargo"), ("cargo",), ("rustc",), ()]):
                path = work / f"commands {index}"
                path.mkdir()
                for name in ("sh", "mkdir", "uname", "readlink", "cat", "ln", "grep"):
                    (path / name).symlink_to(shutil.which(name))
                for name in existing:
                    (path / name).write_text("#!/bin/sh\necho local\n")
                    (path / name).chmod(0o755)
                profile.write_text("# existing settings\n")
                for _ in range(2):
                    install(dist, prefix, home=home, path=path)
                settings = profile.read_text()
                assert settings.startswith("# existing settings\n")
                assert settings.count('export PATH="$HOME/.local/bin:$PATH"') == 1
                assert settings.count("toolchain/rust/bin") == (len(existing) != 2)
                for name in ("rustc", "cargo"):
                    selected = subprocess.check_output(
                        ["sh", "-c", '. "$HOME/.profile"; command -v "$1"', "sh", name],
                        env=dict(os.environ, HOME=str(home), PATH=str(path)), text=True).strip()
                    assert Path(selected) == (path if name in existing else tools) / name, selected
            busy = work / "other" / "bin"
            busy.mkdir(parents=True)
            (busy / "rustv1").write_text("user file")
            install(dist, busy.parent, result="A file already exists")
            assert (busy / "rustv1").read_text() == "user file"
        # Invoke the command on PATH, including the installer's link. On macOS
        # current_exe can return the link rather than the compiler in the kit.
        assert subprocess.check_output([driver, "targets"], text=True).strip() == target
        assert subprocess.check_output([driver, "run", kit / "hello.rv"], text=True,
                                       timeout=120) == "Hello, RustV!\n"
        subprocess.run([primary, "new", "--lib", "small library"], cwd=work, check=True, timeout=30)
        package = work / "small library"
        subprocess.run([primary, "fmt", "--check"], cwd=package, check=True, timeout=30)
        subprocess.run([primary, "lock"], cwd=package, check=True, timeout=60)
        subprocess.run([primary, "watch", "check", "--locked", "--lib", "--once",
                        "--incremental-dir", ".rustv/check cache"], cwd=package, check=True, timeout=180)
        assert any(p.is_file() for p in (package / ".rustv/check cache").rglob("*"))
        tests = subprocess.check_output([primary, "test"], cwd=package, text=True, timeout=180)
        assert "ok  test_double" in tests and "1 passed, 0 failed" in tests, tests
        subprocess.run([primary, "doctor"], cwd=work, check=True, timeout=180)
        if not language_only:
            manual = subprocess.check_output([primary, "docs", "--print", "--play", "jelly"],
                                             cwd=work, text=True).strip()
            assert manual.endswith("/site/index.html#play/jelly"), manual
            # Resolve exercises through the installed command, away from the repository.
            subprocess.run([primary, "new", "--exercise", "fares", "local lesson"], cwd=work,
                           check=True, timeout=60)
            cases = subprocess.check_output([primary, "test", "--list"], cwd=work / "local lesson",
                                            text=True, timeout=60)
            assert cases.count("test_fare_") == 7, cases
            # The lesson intentionally starts with three wrong answers. Report
            # RustV locations from the installed kit, even in a directory with spaces.
            attempt = subprocess.run([primary, "test"], cwd=work / "local lesson",
                                     encoding="utf-8", capture_output=True, timeout=180)
            assert attempt.returncode and "4 passed, 3 failed" in attempt.stdout, attempt
            assert len(re.findall(r"exercise\.rv:\d+:\d+: expected \d+, received \d+", attempt.stderr)) == 3, attempt
            assert "panicked at" not in attempt.stderr, attempt
        subprocess.run([primary, "update", "--check", "--from", dist], cwd=work, check=True)
        subprocess.run([primary, "update", "--from", dist, "--prefix", prefix, "--no-path"],
                       cwd=work, check=True, timeout=180)
        assert marker.read_text() == "unchanged"
        rust = work / "import.rs"
        rust.write_text("fn increment(n: u64) -> u64 { n + 1 }\n")
        app = work / "mixed.rv"
        app.write_text('fn main() { print(int_text(increment(7))); }\n')
        assert subprocess.check_output([driver, "run", app, rust], cwd=work, text=True,
                                       timeout=180) == "8\n"
        if not language_only:
            subprocess.run([driver, "new", "--lantern", "--template", "garden", "song"],
                           cwd=work, check=True, timeout=30)
            subprocess.run([driver, "web", "--playground", "song", "-o", "song.html"],
                           cwd=work, check=True, timeout=180)
            assert (work / "song.html").stat().st_size > 100_000
            subprocess.run([primary, "play", "--once", "--no-open", "song"], cwd=work,
                           check=True, timeout=180)
            subprocess.run([primary, "package"], cwd=work / "song", check=True, timeout=180)
            for folder in ("build", "dist"):
                generated = work / "song/.rustv" / folder / "song.html"
                assert generated.read_bytes() == (work / "song.html").read_bytes()
            verify_preview(primary)
        library = work / ("glide.lib" if windows else "glide.a")
        subprocess.run([driver, "build-lib", ROOT / "examples/embedded/glide.rv", "-o", library],
                       cwd=work, check=True, timeout=180)
        assert library.is_file() and library.stat().st_size > 1000
        subprocess.run([sys.executable, ROOT / "tests/compiler/locks.py", primary], cwd=work, check=True, timeout=300)
        qualify(kit, target)
        if (kit / "components/console.sha256").exists():
            from console_component import verify as verify_console
            verify_console(kit, primary, dist, work)
        if (kit / "components/http.sha256").exists():
            from http_component import verify as verify_http
            verify_http(kit, primary, dist, work)
        if (kit / "components/lantern.sha256").exists():
            from lantern_component import verify
            verify(kit, primary, dist, work)
            install(dist, prefix, lantern=True)
            assert marker.read_text() == "unchanged"
            subprocess.run([primary, "update", "--from", dist, "--prefix", prefix, "--no-path", "--lantern"],
                           cwd=work, check=True, timeout=200)
        print(f"{platform} passed portable installation, checksum failures and repeat installation")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: python tests/sdk/installers.py RELEASE_DIRECTORY HOST")
    exercise(Path(sys.argv[1]).resolve(), sys.argv[2])
