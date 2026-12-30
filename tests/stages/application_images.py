# SPDX-License-Identifier: GPL-3.0-only
"""Check all native image readers on every build host without loading foreign code."""
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zipfile

from module_examples import ROOT, STAGES, SUFFIX

READER = """use std fs;
use std json;

fn main() -> result<unit> {
    for file in args() {
        match inspect_image(fs.read_bounded(file, 536870912)?) {
            ok(image) { print(json.encode_record(image)?); }
            err(issue) { print("error " + issue); }
        }
    }
    ok(())
}
"""


def elf():
    # ELF64 program headers with no section or symbol tables.
    data = bytearray(512)
    data[:7] = b"\x7fELF\2\1\1"
    struct.pack_into("<HHIQQ", data, 16, 3, 62, 1, 0x401000, 64)
    struct.pack_into("<HHH", data, 52, 64, 56, 3)
    for i, (tag, start, length) in enumerate(((1, 0, 512), (2, 240, 80), (3, 320, 48))):
        struct.pack_into("<IIQQQQQQ", data, 64 + 56*i, tag, 4, start, 0x400000 + start,
                         0, length, length, 8)
    names = b"\0libsample.so\0$ORIGIN:$ORIGIN/lib\0"
    for i, pair in enumerate(((5, 0x400180), (10, len(names)), (1, 1), (29, 14), (0, 0))):
        struct.pack_into("<QQ", data, 240 + i*16, *pair)
    loader = b"/lib64/ld-linux-x86-64.so.2\0"
    data[320:320 + len(loader)] = loader
    data[384:384 + len(names)] = names
    return data


def mach():
    commands = bytearray()
    for tag, name, header in [(14, b"/usr/lib/dyld", 12), (0x8000001C, b"@executable_path/lib", 12),
                              (0x80000018, b"@rpath/libsample.dylib", 24)]:
        size = (header + len(name) + 8) & ~7
        block = bytearray(size)
        struct.pack_into("<III", block, 0, tag, size, header)
        block[header:header + len(name)] = name
        commands.extend(block)
    return struct.pack("<8I", 0xfeedfacf, 0x100000c, 0, 2, 3, len(commands), 0, 0) + commands


def pe():
    data = bytearray(1024)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 60, 128)
    struct.pack_into("<IHHIIIHH", data, 128, 0x4550, 0x8664, 1, 0, 0, 0, 240, 2)
    struct.pack_into("<H", data, 152, 0x20b)
    struct.pack_into("<I", data, 260, 16)
    struct.pack_into("<II", data, 272, 0x2000, 40)
    struct.pack_into("<II", data, 368, 0x2040, 64)
    struct.pack_into("<IIII", data, 400, 512, 0x2000, 512, 512)
    struct.pack_into("<I", data, 524, 0x2080)
    struct.pack_into("<II", data, 576, 1, 0x2090)
    data[640:652] = b"KERNEL32.dll"
    data[656:666] = b"sample.dll"
    return data


def check(driver, work):
    reader = work / "main.rv"
    reader.write_text(READER, encoding="utf-8")
    app = work / ("reader" + SUFFIX)
    subprocess.run([driver, "build", ROOT / "tools/application_image.rv", reader, "-o", app],
                   check=True, timeout=180)
    inputs = [driver]
    for name, data in (("elf", elf()), ("pe", pe()), ("mach", mach())):
        for suffix, content in [("", data), ("-short", data[:32]), ("-cut", data[:-1])]:
            path = work / (name + suffix)
            path.write_bytes(content)
            inputs.append(path)
    raw = subprocess.check_output([app, *inputs], text=True, timeout=45).splitlines()
    assert len(raw) == len(inputs), raw
    platform = "pe" if os.name == "nt" else "mach-o" if sys.platform == "darwin" else "elf"
    assert json.loads(raw[0])["format"] == platform, raw
    for i, (kind, arch, libs, paths) in enumerate([
        ("elf", "x86_64", ["libsample.so"], ["$ORIGIN", "$ORIGIN/lib"]),
        ("pe", "x86_64", ["KERNEL32.dll", "sample.dll"], []),
        ("mach-o", "aarch64", ["@rpath/libsample.dylib"], ["@executable_path/lib"]),
    ]):
        full, short, cut = raw[1 + 3*i:4 + 3*i]
        image = json.loads(full)
        assert image["format"] == kind and image["architecture"] == arch, image
        assert image["needed"] == libs and image["search"] == paths, image
        assert short.startswith("error ") and cut.startswith("error "), (short, cut)

    tool = work / ("dependencies" + SUFFIX)
    subprocess.run([driver, "build", ROOT / "tools/application_image.rv",
                    ROOT / "tools/application_dependencies.rv", ROOT / "core/compression/zip_layout.rv",
                    ROOT / "compiler/bundle_paths.rv",
                    ROOT / "tools/application_archive.rv", "-o", tool], check=True, timeout=180)
    manifest = work / "plan.json"
    inputs = dict(entry="station.exe", program=str(work / "pe"), platform="windows",
                  architecture="x86_64", runtime=False, extra=[], packages=["station"],
                  provided={}, host=[], assets=[])

    def plan(error=None):
        manifest.write_text(json.dumps(inputs), encoding="utf-8")
        result = subprocess.run([tool, manifest], text=True, capture_output=True, timeout=30)
        if error:
            assert result.returncode and error in result.stderr, result
        else:
            assert result.returncode == 0 and str(work) not in result.stdout, result
            return json.loads(result.stdout)

    plan("requires sample.dll")
    # A delay-loaded dependency may already have been queued explicitly.
    library = work / "Sample.DLL"
    data = pe()
    struct.pack_into("<H", data, 150, 0x2002)
    library.write_bytes(data)
    inputs.update(provided={library.name: str(library)}, extra=[library.name])
    report = plan()
    assert report["bundled"] == [library.name] and report["host"] == ["KERNEL32.dll"]
    assert sorted(report["images"]) == [library.name, "station.exe"]
    inputs["architecture"] = "aarch64"
    plan("expected pe for aarch64")
    inputs.update(entry="station", program=str(work / "elf"), platform="linux",
                  architecture="x86_64", extra=[], provided={}, host=["libsample.so"])
    assert plan()["host"] == ["/lib64/ld-linux-x86-64.so.2", "libsample.so"]
    bad = elf()
    bad[398:398 + 7] = b"/tmp/ab"
    (work / "elf").write_bytes(bad)
    plan("unsupported ELF runtime search path")

    root = work / "contents"
    root.mkdir(exist_ok=True)
    (root / "data").mkdir(exist_ok=True)
    payload = {"data/雪.txt": b"\0\xff\n", "empty": b"", "station": b"application"}
    for name, data in payload.items():
        (root / name).write_bytes(data)
    files = dict(files=list(payload), executable=["station"])
    manifest.write_text(json.dumps(files), encoding="utf-8")
    sums = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n"
                   for name, data in payload.items()).encode()
    payload["SHA256SUMS"] = sums
    subprocess.run([tool, manifest, root], check=True, timeout=30)
    assert (root / "SHA256SUMS").read_bytes() == sums
    archives = [work / "a.zip", work / "b.zip"]
    for output in archives:
        subprocess.run([tool, manifest, root, output], check=True, timeout=30)
    assert archives[0].read_bytes() == archives[1].read_bytes()
    with zipfile.ZipFile(archives[0]) as archive:
        assert archive.namelist() == list(payload)
        for member in archive.infolist():
            assert archive.read(member) == payload[member.filename]
            assert member.date_time == (1980, 1, 1, 0, 0, 0)
            assert member.external_attr >> 16 == (0o100755 if member.filename == "station" else 0o100644)
    for name in ("../main.rv", "Station", "SHA256SUMS"):
        invalid = dict(files=[*files["files"], name], executable=[])
        manifest.write_text(json.dumps(invalid), encoding="utf-8")
        result = subprocess.run([tool, manifest, root, work / "bad.zip"],
                                text=True, capture_output=True, timeout=30)
        assert result.returncode and "invalid or duplicate" in result.stderr
        assert not (work / "bad.zip").exists()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="RustV image ") as tmp:
        for driver in STAGES:
            check(driver, Path(tmp))
    print("Native import readers, dependency reports, deterministic ZIPs and file modes passed")
