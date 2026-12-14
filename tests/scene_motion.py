# SPDX-License-Identifier: GPL-3.0-only
"""Check a swept rectangle against the closed form for a reflecting box."""
from pathlib import Path
import random
import tempfile

from module_examples import ROOT, program, run


def folded(position, speed, time, length):
    # Unfold each reflection into a straight path through mirrored copies.
    phase = (position + speed * time) % (length * 2)
    if phase > length:
        return 2 * length - phase, -speed
    return phase, speed


def compare(work, execute=run):
    rng = random.Random(376)
    # Keep the distance small enough that a single step can resolve all
    # contacts. Fractional coordinates also exercise the exact snap.
    cases = [[rng.randrange(241) / 8, rng.randrange(177) / 8,
              rng.randrange(-444, 445) / 8, rng.randrange(-444, 445) / 8,
              rng.randrange(1, 24) / 16] for _ in range(256)]
    source = work / "box.rv"
    source.write_text("""use lantern as art;
fn main() -> result<unit> {
    let walls = [art.Rect2(-1.0, -1.0, 1.0, 26.0), art.Rect2(32.0, -1.0, 1.0, 26.0),
                 art.Rect2(-1.0, -1.0, 34.0, 1.0), art.Rect2(-1.0, 24.0, 34.0, 1.0)];
    for row in INPUTS {
        let start = art.Rect2(row[0], row[1], 2.0, 2.0);
        let speed = art.Vec2(row[2], row[3]);
        let step = art.move_rect(start, speed, row[4], walls, 1.0)?;
        if step.remaining > 0.0 { return err("unused time"); }
        print(f"{step.body.x:.7} {step.body.y:.7} {step.velocity.x:.7} {step.velocity.y:.7}");
    }
    return ok(());
}
""".replace("INPUTS", str(cases)), encoding="utf-8")
    lines = execute(work, source).splitlines()
    for row, answer in zip(cases, lines, strict=True):
        values = list(map(float, answer.split()))
        for i, width in enumerate((30, 22)):
            position, speed = folded(row[i], row[i + 2], row[4], width)
            assert abs(values[i] - position) < 0.0001, (row, i, position, values)
            if 0 < position < width:
                assert speed == values[i + 2], (row, i, speed, values)
    print(f"Checked {len(lines)} trajectories against a reflecting box")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="RustV motion ") as directory:
        work = Path(directory)
        program(work, ROOT / "tests/scene_motion.rv", "scene transitions and continuous motion\n")
        program(work, ROOT / "tests/sparks.rv", "")
        program(work, ROOT / "tests/animation.rv", "animations passed\n")
        program(work, ROOT / "tests/platformer.rv", "jump and pause passed\n")
        compare(work)
