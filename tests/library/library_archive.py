# SPDX-License-Identifier: GPL-3.0-only
"""Verify a versioned library, move it to a clean client and upgrade it offline."""
from hashlib import sha256
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[2]


def exercise(driver, root):
    builder = root / "producer"
    lib = builder / "readings"
    dep = builder / "calibration"
    for folder in (lib / "src", dep, builder / "helper"):
        folder.mkdir(parents=True)
    config = """[package]
name = "weather"
version = "1.2.0"
sources = ["src/other.rv"]
assets = ["display.bin"]
licenses = ["legal.txt"]
[dependencies]
cal = "../calibration"
"""
    (lib / "RustV.toml").write_text(config)
    (lib / "src/lib.rv").write_text("""module config;
use local cal.config as sensor;
pub fn label() -> text { embed_text("station.txt") }
pub fn value() -> int { parse(sensor.value()) }
""")
    (lib / "src/other.rv").write_text("module config; fn parse(int n) -> int { n + 2 }")
    (lib / "src/station.txt").write_bytes(b"north")
    (lib / "src/private.rv").write_text("unselected")
    (lib / "src/other_test.rv").write_text("excluded")
    (lib / "display.bin").write_bytes(b"\x00\xff")
    (lib / "legal.txt").write_text("Library notice")
    (lib / "LICENSE-MIT").write_text("Library license")
    (lib / ".env").write_text("unselected")
    (dep / "LICENSE").write_text("Calibration license")
    (dep / "RustV.toml").write_text('[dependencies]\nmath="../helper/count.rv"\n')
    (dep / "lib.rv").write_text("""module config;
use local math.count;
fn parse(int n) -> int { n * 2 }
pub fn value() -> int { parse(count.read()) }
""")
    (builder / "helper/count.rv").write_text("module count; pub fn read() -> int { 20 }")
    (builder / "helper/NOTICE").write_text("Counter notice")
    (builder / "helper/not-part-of-this.rv").write_text("unselected")
    cache = root / "empty-cargo-home"
    cache.mkdir()

    def run(*args, cwd=root, error=None):
        env = dict(os.environ, CARGO_HOME=str(cache), CARGO_NET_OFFLINE="true")
        if args[0] == "library":
            env["PATH"] = ""
        r = subprocess.run([driver, *args], cwd=cwd, env=env, text=True, capture_output=True, timeout=180)
        if error is None:
            assert r.returncode == 0, (args, r)
        else:
            assert r.returncode and error in r.stderr, (args, error, r)
        return r.stdout

    run("lock", lib)
    run("library", "export", lib, "-o", error="expected a value after -o")
    run("library", "export", lib, "-o", ".zip", error="choose a .zip output file")
    run("library", "export", lib, "-o", "a.zip", "-o", "b.zip", error="duplicate -o")
    run("library", "verify", "--sha256", "x", "--sha256", error="duplicate --sha256")
    run("library", "import", "--as", "test", "--replace", error="rustv library import")
    run("library", "import", "--as", "--replace", "--as", "b", error="duplicate --as")
    releases = []
    for version in ("1.2.0", "2.0.0-beta.1"):
        (lib / "RustV.toml").write_text(config.replace("1.2.0", version))
        if releases:
            (lib / "src/other.rv").write_text("module config; fn parse(int n) -> int { n + 3 }")
        package = root / f"weather {version}.zip"
        msg = run("library", "export", lib, "--locked", "-o", package)
        assert sha256(package.read_bytes()).hexdigest() in msg and version in msg
        assert version in run("library", "verify", package)
        assert version in run("library", "verify", "--sha256", sha256(package.read_bytes()).hexdigest(), package)
        copy = package.with_suffix(".copy.zip")
        run("library", "export", "--locked", lib, "-o", copy)
        assert package.read_bytes() == copy.read_bytes()
        run("library", "export", lib, "-o", package, error="cannot create")
        releases.append(package)
    archive, update = releases
    # Replace only the selected string. Preserve other byte spans, including
    # quoted keys, comments and CRLF. Test each accepted dependency form.
    stub = root / "stub"
    stub.mkdir()
    (stub / "lib.rv").write_text("fn value() -> int { 2 }")
    for i, spelling in enumerate((
        "[dependencies]\r\n'north'  =  '../stub'  # direct\r\n",
        "[dependencies]\nnorth = { path = '../stub' } # table\n",
        "dependencies.north.path = '../stub' # dotted\n",
        "dependencies = { north = {path='../stub'} } # inline\n",
        "[dependencies.north]\n# path to the package\npath = '../stub'",
    )):
        target = root / f"reader-{i}"
        target.mkdir()
        (target / "main.rv").write_text("fn main() {}")
        manifest = target / "RustV.toml"
        before = ("# client\n" + spelling).encode()
        manifest.write_bytes(before)
        run("library", "import", archive, "--as", "north", target, error="already exists")
        assert manifest.read_bytes() == before and not (target / "vendor").exists()
        run("library", "import", archive, "--as", "north", "--replace", target)
        expected = before.replace(b"'../stub'", b'"vendor/weather-1.2.0/package"')
        assert manifest.read_bytes() == expected, manifest.read_bytes()
        run("lock", "--check", target)
    data = archive.read_bytes()
    pin = sha256(data).hexdigest()
    assert str(builder).encode() not in data
    with zipfile.ZipFile(archive) as z:
        entries = {key: z.read(key) for key in z.namelist()}
        assert z.testzip() is None
        assert z.comment == b"RustV library v1 SHA256 " + sha256(data[:-64]).hexdigest().encode()
        assert all(i.compress_type == zipfile.ZIP_DEFLATED for i in z.infolist())
        assert all(i.date_time == (1980, 1, 1, 0, 0, 0) for i in z.infolist())
    sums = entries.pop("SHA256SUMS").decode()
    assert sums == "".join(f"{sha256(payload).hexdigest()}  {name}\n" for name, payload in sorted(entries.items()))
    assert {"package/RustV.lock", "package/src/lib.rv", "package/src/other.rv", "package/display.bin",
            "package/src/station.txt", "package/LICENSE-MIT", "package/legal.txt", "dep-0001/LICENSE",
            "dep-0002/NOTICE", "dep-0002/count.rv"} <= entries.keys(), entries.keys()
    assert all(b"unselected" not in value and str(builder).encode() not in value for value in entries.values())
    assert not any(name.endswith("_test.rv") for name in entries)
    expected = (
        '[package]\nname = "weather"\nversion = "1.2.0"\nentry = "src/lib.rv"\n'
        'sources = ["src/other.rv"]\nassets = ["display.bin", "src/station.txt"]\n'
        'licenses = ["LICENSE-MIT", "legal.txt"]\n\n[dependencies]\n"cal" = "../dep-0001"\n'
    )
    assert entries["package/RustV.toml"] == expected.encode(), entries["package/RustV.toml"]
    (lib / "RustV.toml").write_text(config.replace('version = "1.2.0"', 'version = "../2"'))
    run("library", "export", lib, "-o", root / "invalid.zip", error="package.version")
    (lib / "RustV.toml").write_text(config.replace("display.bin", "../outside"))
    run("library", "export", lib, "-o", root / "invalid.zip", error="relative")
    assert not (root / "invalid.zip").exists()
    shutil.rmtree(builder)

    client = root / "clean client"
    client.mkdir()
    (client / "main.rv").write_text("""use local north.config;
fn main() { print(config.label()); print(int_text(config.value())); }
""")
    (client / "main_test.rv").write_text("""use local north.config as test_cfg;
fn test_config() -> bool { test_cfg.label() == "north" }
""")
    manifest = client / "RustV.toml"
    original = '# keep project comments\n[package]\nname = "outpost"\n'
    manifest.write_text(original)
    lock = client / "RustV.lock"
    run("library", "import", archive, "--sha256", "0"*64, client, error="SHA-256")
    bad = root / "bad.zip"
    for content in [data[:-5], data[:25] + bytes([data[25]^1]) + data[26:], data + b"extra"]:
        bad.write_bytes(content)
        run("library", "import", bad, client, error="checksum")
        assert manifest.read_text() == original and not (client / "vendor").exists() and not lock.exists()
    # A checksum attests only to bytes. Independently validate paths,
    # dependency confinement and the complete set of selected files.
    for edited, expected in [
        ({**entries, "../sibling.txt": b"bad"}, "invalid or duplicate archive path"),
        ({**entries, "package/nul.log": b"device"}, "invalid or duplicate archive path"),
        ({**entries, "package/LpT1 .txt": b"device"}, "invalid or duplicate archive path"),
        ({**entries, "package/dot.": b"bad"}, "invalid or duplicate archive path"),
        ({**entries, "package/<name>": b"bad"}, "invalid or duplicate archive path"),
        ({**entries, "dep-xyz1/other.rv": b"bad"}, "invalid library directory"),
        ({**entries, "dep-9999/rustv.toml": b"bad"}, "invalid manifest name"),
        ({**entries, "package/Display.bin": b"case"}, "duplicate archive path"),
        ({**entries, "package/RustV.toml": b'[package]\nname = "weather"\n'}, "complete library manifest"),
        ({**entries, "package/RustV.toml": entries["package/RustV.toml"].replace(
            b'"../dep-0001"', b'{path = "../dep-0001"}')}, "inside the archive"),
        ({**entries, "package/RustV.toml": entries["package/RustV.toml"].replace(
            b"../dep-0001", b"../dep-1")}, "invalid archived dependency"),
        ({**entries, "package/unselected": b"bad"}, "selected package files"),
        ({**entries, "package/RustV.toml": entries["package/RustV.toml"].replace(
            b"../dep-0001", b"../../outside")}, "inside the archive"),
    ]:
        with zipfile.ZipFile(bad, "w") as z:
            for name, value in edited.items():
                z.writestr(name, value)
            z.writestr("SHA256SUMS", "".join(
                f"{sha256(v).hexdigest()}  {k}\n" for k, v in sorted(edited.items())))
            z.comment = b"RustV library v1 SHA256 " + b"0"*64
        body = bad.read_bytes()[:-64]
        bad.write_bytes(body + sha256(body).hexdigest().encode())
        run("library", "import", bad, client, error=expected)
        assert manifest.read_text() == original and not (client / "vendor").exists() and not lock.exists()
    # Independently rewrite the envelope in reverse order. Check both
    # supported methods and the inner checksum after resealing the ZIP.
    for method in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
        for valid in (True, False):
            with zipfile.ZipFile(bad, "w", compression=method) as z:
                z.writestr("SHA256SUMS", sums if valid else sums + "\n")
                for name in sorted(entries, reverse=True):
                    z.writestr(name, entries[name])
                z.comment = b"RustV library v1 SHA256 " + b"0"*64
            body = bad.read_bytes()[:-64]
            bad.write_bytes(body + sha256(body).hexdigest().encode())
            if valid:
                run("library", "verify", bad, "--sha256", sha256(bad.read_bytes()).hexdigest().upper())
            else:
                run("library", "verify", bad, error="SHA256SUMS")
    assert not list(client.glob(".rustv-*"))
    run("library", "import", archive, "--sha256", pin, "--as", "north", client)
    assert manifest.read_text().startswith(original) and 'north = "vendor/weather-1.2.0/package"' in manifest.read_text()
    assert "north\n42\n" == run("run", "--locked", client)
    assert "1 passed" in run("test", "--locked", client)
    saved = (manifest.read_bytes(), lock.read_bytes())
    run("library", "import", update, "--as", "north", client, error="already exists")
    assert saved == (manifest.read_bytes(), lock.read_bytes())
    assert not (client / "vendor/weather-2.0.0-beta.1").exists()
    for name in ("package/display.bin", "package/legal.txt", "package/src/station.txt",
                 "package/src/other.rv", "dep-0001/LICENSE", "dep-0002/count.rv"):
        file = client / "vendor/weather-1.2.0" / name
        prior = file.read_bytes()
        file.write_bytes(prior+b" ")
        run("check", "--locked", "--fast", client, error=file.name)
        run("library", "import", update, "--as", "north", "--replace", client, error=file.name)
        assert saved == (manifest.read_bytes(), lock.read_bytes())
        file.write_bytes(prior)

    moved = root / "moved"
    client.rename(moved)
    run("library", "import", update, "--as", "north", "--replace", moved)
    assert (moved / "vendor/weather-1.2.0/package/src/lib.rv").exists()
    assert "north\n43\n" == run("run", "--locked", moved)
    # The original version is now outside the current lock. Reuse must
    # check the whole tree before changing either project file.
    previous = moved / "vendor/weather-1.2.0"
    asset = previous / "package/display.bin"
    saved = [(moved / name).read_bytes() for name in ("RustV.toml", "RustV.lock")]

    def reject_reuse():
        run("library", "import", archive, "--as", "north", "--replace", moved,
            error="already exists with different contents")
        assert saved == [(moved / name).read_bytes() for name in ("RustV.toml", "RustV.lock")]
        assert not list(moved.glob(".rustv-*"))

    contents = asset.read_bytes()
    asset.write_bytes(bytes([contents[0] ^ 1]) + contents[1:])
    reject_reuse()
    asset.unlink()
    reject_reuse()
    asset.write_bytes(contents)
    extra = previous / "package/src/unexpected"
    extra.mkdir()
    reject_reuse()
    extra.rmdir()
    if os.name != "nt":
        for original in (asset, previous / "package/src", previous):
            spare = root / "saved-entry"
            original.rename(spare)
            original.symlink_to(spare, target_is_directory=spare.is_dir())
            reject_reuse()
            original.unlink()
            spare.rename(original)
    run("library", "import", archive, "--as", "north", "--replace", moved)
    assert "north\n42\n" == run("run", "--locked", moved)
    assert not list(moved.glob(".rustv-*"))
    if os.name != "nt":
        other = root / "another"
        other.mkdir()
        (other / "main.rv").write_text("fn main() {}")
        (other / "vendor").symlink_to(moved / "vendor", target_is_directory=True)
        run("library", "import", archive, other, error="vendor directory")
        assert not (other / "RustV.toml").exists()
    print(driver.name, "deterministic library exports, integrity, locked import, upgrade and rollback passed")
    return [package.read_bytes() for package in releases]


if __name__ == "__main__":
    reference = None
    for compiler in [Path(s).resolve() for s in sys.argv[1:]] or [ROOT / f"build/rustv{i}" for i in range(3)]:
        with tempfile.TemporaryDirectory(prefix="RustV libraries ") as tmp:
            archives = exercise(compiler, Path(tmp))
            if reference is not None:
                assert archives == reference, f"{compiler} exported different library bytes"
            reference = archives
