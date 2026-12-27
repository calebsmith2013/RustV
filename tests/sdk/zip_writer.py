# SPDX-License-Identifier: GPL-3.0-only
"""Build the ZIP fixture for every pack and read native output with Python."""

from io import BytesIO
from pathlib import Path
import subprocess
import sys
import tempfile
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile

from multi_target import run
from portable_sdk import SUFFIX, check_target


def verify_reader(program, data, entries, *, files=None, limit=None):
    expected = b"rejected"
    if entries is not None:
        expected = b"".join(name.encode() + b"\0" + payload for name, payload in entries)
        files = len(entries) if files is None else files
    args = [program, str(100000 if files is None else files),
            str(max(len(data), 1 << 20) if limit is None else limit)]
    actual = subprocess.check_output(args, input=data, timeout=90)
    assert actual == expected, (args, len(data), len(actual), actual[:30], expected[:30])


class Stream(BytesIO):
    def seek(self, *args):
        raise OSError("exercise ZIP data descriptors")


def fixture(entries, *, stream=False, wide=False, method=ZIP_DEFLATED, comment=b""):
    data = Stream() if stream else BytesIO()
    with ZipFile(data, "w", compression=method) as z:
        z.comment = comment
        for name, value in entries:
            with z.open(name, "w", force_zip64=wide) as dest:
                dest.write(value)
    return data.getvalue()


def replace(data, offset, value):
    return data[:offset] + value + data[offset + len(value):]


def unsafe_name(name):
    # ZipInfo converts backslashes to slashes on Windows. Insert identical
    # bytes in both headers after the writer has finished normalizing paths.
    raw = name.encode("ascii")
    placeholder = "x" * len(raw)
    data = fixture([(placeholder, b"")])
    directory = data.index(b"PK\x01\x02")
    for offset in (30, directory + 46):
        assert data[offset:offset + len(raw)] == placeholder.encode()
        data = replace(data, offset, raw)
    return data


def check_reader(program):
    entries = [("data/雪.bin", b"\0\xff\xfe"), ("empty", b""),
               ("note", b"an example" * 18000)]
    limit = sum(len(n.encode()) + len(d) for n, d in entries)
    verify_reader(program, fixture([]), [], limit=22)
    for size in (65535, 65536, 65537):
        sample = [("bytes", b"z" * size)]
        packed = fixture(sample, method=ZIP_DEFLATED)
        verify_reader(program, packed, sample, limit=size + 5)
        # Change both headers so only decoding reveals the false length.
        directory = packed.index(b"PK\x01\x02")
        for declared in (size - 1, size + 1):
            value = declared.to_bytes(4, "little")
            changed = replace(replace(packed, 22, value), directory + 24, value)
            verify_reader(program, changed, None, limit=declared + 5)
    for method in (ZIP_STORED, ZIP_DEFLATED):
        for stream in (True, False):
            for wide in (True, False):
                data = fixture(entries, stream=stream, wide=wide, method=method, comment=b"v1")
                verify_reader(program, data, entries, limit=max(len(data), limit))
                if method == ZIP_DEFLATED:
                    verify_reader(program, data, None, limit=limit - 1)
                if stream:
                    at = data.index(b"PK\x07\x08")
                    verify_reader(program, replace(data, at + 4, b"\0" * 4), None)
    # A descriptor may omit the signature. Only the directory offset in
    # the end record changes when the signature is removed.
    one = [("a", b"1")]
    signed = fixture(one, stream=True)
    unsigned = signed.replace(b"PK\x07\x08", b"")
    cd = unsigned.index(b"PK\x01\x02")
    verify_reader(program, replace(unsigned, len(unsigned) - 6, cd.to_bytes(4, "little")), one)

    two = [("a", b"123"), ("b", b"456")]
    data = fixture(two, method=ZIP_STORED)
    cd = data.index(b"PK\x01\x02")
    # Reversing two directory entries must reverse the output.
    swapped = data[:cd] + data[cd + 47:-22] + data[cd:cd + 47] + data[-22:]
    verify_reader(program, swapped, two[::-1])
    verify_reader(program, data, None, files=1)
    verify_reader(program, data, None, limit=len(data) - 1)
    for at, value in [
        (0, b"x"), (6, b"\1"), (8, b"\x08"), (14, b"0"), (18, b"\x04"),
        (30, b"x"), (31, b"X"), (cd + 16, b"0"), (cd + 38, b"\x10"),
        (cd + 41, b"\xa1"), (cd + 42, b"\1"), (cd + 47 + 42, b"\0"),
        (cd + 47 + 46, b"a"), (len(data) - 18, b"\1"),
        (len(data) - 6, b"\xff" * 4), (len(data) - 2, b"\1"),
    ]:
        verify_reader(program, replace(data, at, value), None)
    for name in ("a/", "../a", "a//b", "/name", "x:y", "a\\b", "./c", "x\x7f"):
        verify_reader(program, unsafe_name(name), None)
    wide = fixture(one, wide=True)
    for at, value in [(31, b"\x02"), (33, b"\xff"), (35, b"\xff" * 8)]:
        verify_reader(program, replace(wide, at, value), None)
    # Require the exact DEFLATE stream. Padding bytes are not payload.
    data = fixture(one)
    cd = data.index(b"PK\x01\x02")
    padded = data[:cd] + b"\0" + data[cd:]
    for at, value in [(18, b"\x04"), (cd + 21, b"\x04"), (len(padded) - 6, bytes([cd + 1]))]:
        padded = replace(padded, at, value)
    for invalid in (padded, data + b"\0", data[:-1], b"x" + data):
        verify_reader(program, invalid, None)


def inspect(data):
    expected = {"data/雪.bin": bytes([0, 255, 0, 254]), "empty": b"",
                "summary.txt": "Résumé\n".encode()}
    with ZipFile(BytesIO(data)) as archive:
        assert archive.namelist() == list(expected)
        assert archive.testzip() is None
        for member in archive.infolist():
            assert member.compress_type == ZIP_DEFLATED
            assert member.create_system == 3 and member.external_attr >> 16 == 0o100644
            assert member.date_time == (1980, 1, 1, 0, 0, 0)
            assert archive.read(member) == expected[member.filename]
    return list(expected.items())


def inspect_directory(program, reader, work, count):
    data = subprocess.check_output([program, str(count)], cwd=work, timeout=90)
    if count < 65535:
        assert data[-42:-38] != b"PK\x06\x07"
    else:
        assert data[-42:-38] == b"PK\x06\x07"
        assert data[-98:-94] == b"PK\x06\x06"
    with ZipFile(BytesIO(data)) as archive:
        assert len(archive.infolist()) == count
        assert archive.read("d/0") == b""
        assert archive.read(f"d/{count-1}") == b""
        if count == 65536:
            assert archive.testzip() is None
    verify_reader(reader, data, [(f"d/{i}", b"") for i in range(count)], limit=10000000)


def exercise(sdk, work):
    source = (Path(__file__).resolve().parents[1] / "programs/packages/zip_writer.rv")
    reader = source.with_name("zip_reader.rv")
    previous = None
    for stage in ("rustv0", "rustv1"):
        driver = sdk / (stage + SUFFIX)
        targets = run(driver, work, "targets")
        assert targets
        out = work / (stage + " programs")
        run(driver, work, "build", "--sdk-only", "--all-targets", "--out-dir", out,
            source, "-o", "archive")
        run(driver, work, "build", "--sdk-only", "--all-targets", "--out-dir", out,
            reader, "-o", "reader")
        for target in targets:
            pack = sdk / "targets" / target if (sdk / "targets").is_dir() else sdk
            info = (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
            program = out / target / ("archive.exe" if "-windows-" in target else "archive")
            check_target(program, target)
            check = program.with_name("reader" + program.suffix)
            check_target(check, target)
            if f"host: {target}" in info:
                data = subprocess.check_output([program], cwd=work, timeout=30)
                verify_reader(check, data, inspect(data))
                if previous is not None:
                    assert previous == data
                previous = data
                if stage == "rustv1":
                    check_reader(check)
                    for count in (65534, 65535, 65536, 65540):
                        inspect_directory(program, check, work, count)
        print(f"{stage} checked zip_writer on {len(targets)} targets")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/sdk/zip_writer.py SDK")
    with tempfile.TemporaryDirectory(prefix="ZIP fixture ") as folder:
        exercise(Path(sys.argv[1]).resolve(), Path(folder))
