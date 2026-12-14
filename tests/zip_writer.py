# SPDX-License-Identifier: GPL-3.0-only
"""Build the ZIP fixture for every pack and read native output with Python."""

from io import BytesIO
from pathlib import Path
import subprocess
import sys
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile

from multi_target import run
from portable_sdk import SUFFIX, check_target


READER = r"""
use std::io::{self, Cursor, Read};

fn main() {
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    let mut member = Vec::new();
    archive.by_name("data/雪.bin").unwrap().read_to_end(&mut member).unwrap();
    assert_eq!(member, [0, 255, 0, 254]);
}
"""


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


def exercise(sdk, work):
    source = Path(__file__).resolve().with_suffix(".rv")
    reader = work / "reader.rs"
    reader.write_text(READER, encoding="utf-8")
    previous = None
    for stage in ("rustv0", "rustv1"):
        driver = sdk / (stage + SUFFIX)
        targets = run(driver, work, "targets")
        assert targets
        out = work / (stage + " programs")
        run(driver, work, "build", "--sdk-only", "--all-targets", "--out-dir", out,
            source, "-o", "archive")
        run(driver, work, "build", "--rust-host", reader, "--sdk-crate", "zip",
            "--deny-warnings", "--all-targets", "--out-dir", out, "-o", "reader")
        for target in targets:
            pack = sdk / "targets" / target if (sdk / "targets").is_dir() else sdk
            info = (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
            program = out / target / ("archive.exe" if "-windows-" in target else "archive")
            check_target(program, target)
            check = program.with_name("reader" + program.suffix)
            check_target(check, target)
            if f"host: {target}" in info:
                data = subprocess.check_output([program], cwd=work, timeout=30)
                inspect(data)
                subprocess.run([check], input=data, cwd=work, timeout=30, check=True)
                if previous is not None:
                    assert previous == data
                previous = data
        print(f"{stage} checked zip_writer on {len(targets)} targets")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/zip_writer.py SDK")
    with tempfile.TemporaryDirectory(prefix="ZIP fixture ") as folder:
        exercise(Path(sys.argv[1]).resolve(), Path(folder))
