# SPDX-License-Identifier: GPL-3.0-only
"""Compare the RustV FFT with the direct definition of a discrete Fourier transform."""
import cmath
import math
from pathlib import Path
import random
import tempfile

from module_examples import ROOT, examples, program, run


def compare(work, execute=run):
    rng = random.Random(438)
    # Exact binary32 inputs avoid measuring decimal parsing differences.
    clips = [[rng.randrange(-64, 65) / 64 for _ in range(1 << power)] for power in range(9)]
    source = work / "dft.rv"
    source.write_text("""use std pcm;
fn main() -> result<unit> {
    for samples in CLIPS {
        for b in pcm.fft(samples)? { print(f"{b.real:.12} {b.imaginary:.12}"); }
        for sample in pcm.ifft(pcm.fft(samples)?)? { print(f"{sample:.7}"); }
    }
    return ok(());
}
""".replace("CLIPS", str(clips)), encoding="utf-8")
    lines = iter(execute(work, source).splitlines())
    for samples in clips:
        n = len(samples)
        for k in range(n):
            want = sum(x * cmath.exp(-2j * math.pi * j * k / n) for j, x in enumerate(samples))
            actual = complex(*map(float, next(lines).split()))
            assert abs(want - actual) < 1e-9, (n, k, want, actual)
        for sample in samples:
            assert abs(float(next(lines)) - sample) < 1e-6
    assert next(lines, None) is None


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        program(work, ROOT / "tests/spectrum.rv", "440 Hz, 3 windows\n")
        compare(work)
        count = examples(work, "pcm", 3)
    print(f"FFT, inverse, spectrum, tone, Hann windows, 511 reference bins and {count} examples passed")
