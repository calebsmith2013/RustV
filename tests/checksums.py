# SPDX-License-Identifier: GPL-3.0-only
"""Compare each RustV borrowed-slice implementation with zlib and check all chunk boundaries."""
import random
from pathlib import Path
import subprocess
import sys
import tempfile
import zlib

ROOT = Path(__file__).resolve().parents[1]
PROBE = r'''
mod checksum;
use checksum::rustv::*;
use std::io::Read;
fn main() {
    let mut buffer = Vec::new();
    std::io::stdin().read_to_end(&mut buffer).unwrap();
    let mut input = buffer.as_slice();
    while !input.is_empty() {
        let n = u32::from_le_bytes(input[..4].try_into().unwrap()) as usize;
        let step = u32::from_le_bytes(input[4..8].try_into().unwrap()) as usize;
        let data = &input[8..8+n];
        input = &input[8+n..];
        let mut crc = 0;
        let mut adler = 1;
        for part in data.chunks(step) {
            crc = rv_crc32_append(crc, part);
            adler = rv_adler32_append(adler, part);
        }
        assert_eq!(rv_crc32(data), crc);
        assert_eq!(rv_adler32(data), adler);
        assert_eq!(rv_crc32_append(crc, b""), crc);
        assert_eq!(rv_adler32_append(adler, b""), adler);
        println!("{crc} {adler}");
    }
}
'''


def test(compiler):
    rand = random.Random(15102026)
    inputs, expected = bytearray(), []
    sizes = [0, 1, 2, 4, 7, 5551, 5552, 5553, 11104, 65521, 65536, 1048576]
    sizes.extend(rand.randrange(0, 4000) for _ in range(500))
    for n in sizes:
        for data in (rand.randbytes(n), bytes([255])*n):
            step = rand.choice([1, 3, 4, 32, 5551, 5552, 5553, 131072])
            inputs.extend(n.to_bytes(4, "little"))
            inputs.extend(step.to_bytes(4, "little"))
            inputs.extend(data)
            expected.append(f"{zlib.crc32(data)} {zlib.adler32(data)}")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work/"main.rs").write_text(PROBE)
        subprocess.run([compiler, "emit-sync", "--slices", ROOT/"core/checksum.rv",
                        "-o", work/"checksum.rs"], check=True)
        subprocess.run(["rustc", "--edition=2021", "-O", "main.rs"], cwd=work, check=True)
        rows = subprocess.check_output([work/"main"], input=inputs).decode().splitlines()
        assert rows == expected
        print(f"{compiler.name} CRC-32 and Adler-32 matched zlib for {len(rows)} buffers")


if __name__ == "__main__":
    for driver in (sys.argv[1:] or [ROOT/"build/rustv1"]):
        test(Path(driver).resolve())
