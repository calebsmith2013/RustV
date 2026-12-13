"""Compare the RustV port with point_segment_distance in two read-only source trees."""
import argparse
from pathlib import Path
import random
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
cli = argparse.ArgumentParser()
cli.add_argument("engine", type=Path)
cli.add_argument("game", type=Path)
cli.add_argument("--native", type=Path, help="path to the Rust bootstrap compiler")
args = cli.parse_args()
validation = (args.game / "src/game/validation.rs").read_text()
start = validation.index("fn point_segment_distance(")
reference = validation[start:validation.index("\n}", start) + 2]
math = (args.engine / "src/math.rs").read_text()
vec2 = math[:math.index("#[derive", math.index("impl Div<f32> for Vec2"))]
rng = random.Random(803)
cases = [[rng.uniform(-100, 100) for _ in range(6)] for _ in range(128)]
cases.extend([[3, 4, 0, 0, 0, 0], [3, 4, 0, 0, .00001, .00001]])
rust = [vec2, reference, "fn main() {"]
rv = [(root / "ports/geometry.rv").read_text().split("fn main()")[0], "fn main() {"]
for case in cases:
    values = [f"{x:.8f}" for x in case]
    points = [f"Vec2::new({a}, {b})" for a, b in zip(values[::2], values[1::2])]
    rust.append('println!("{}", point_segment_distance(' + ", ".join(points) + ').to_bits());')
    rv.append("print(f32_text(point_segment_distance(" + ", ".join(p.replace("Vec2::new", "lantern.Vec2") for p in points) + ")));")
import struct
with tempfile.TemporaryDirectory(dir=root) as tmp:
    path = Path(tmp)
    (path / "reference.rs").write_text("\n".join(rust + ["}"]))
    (path / "geometry.rv").write_text("\n".join(rv + ["}"]))
    subprocess.run(["rustc", path / "reference.rs", "-o", path / "reference"], check=True)
    expected = subprocess.check_output([path / "reference"], text=True).splitlines()
    if args.native:
        subprocess.run([args.native, "build", path / "geometry.rv", "-o", path / "geometry"], check=True)
        command = [path / "geometry"]
    else:
        command = [root / "rustv-prototype", "run", path / "geometry.rv"]
    actual = subprocess.check_output(command, text=True)
    bits = [str(int.from_bytes(struct.pack(">f", float(x)), "big")) for x in actual.splitlines()]
    if bits != expected:
        raise SystemExit("geometry output differs from the Rust source")
    print(f"{len(bits)} geometry results match bit for bit")
