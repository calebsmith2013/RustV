"""Regenerate the playground's measured Lantern glyph coverage."""

import argparse
import base64
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
DEST = ROOT / "playground/fonts.json"


def glyphs(source):
    atlas = {}
    for line in source.decode().splitlines():
        name, columns, rows, payload = line.split()
        w, h = int(columns), int(rows)
        coverage = base64.b64decode(payload, validate=True)[3::4]
        if len(coverage) != 98 * w * h or w > 32 or h > 32:
            raise ValueError(f"unexpected {name} sheet dimensions")
        # Separate each glyph to keep diffs local when the engine changes.
        alpha = []
        for i in range(98):
            data = b"".join(coverage[(row * 98 + i) * w:(row * 98 + i + 1) * w] for row in range(h))
            alpha.append(base64.b64encode(data).decode())
        atlas[name] = {"width": w, "height": h, "alpha": alpha}
    if set(atlas) != {"pixel", "ui", "readable", "comfortable"}:
        raise ValueError("not all Lantern styles were rendered")
    return json.dumps(atlas, indent=2) + "\n"


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("sdk", type=Path)
    cli.add_argument("--check", action="store_true")
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        tool = Path(tmp) / "measure"
        subprocess.run([args.sdk.resolve() / "rustv1", "build", ROOT / "tools/lantern_fonts.rv",
                        "-o", tool], cwd=tmp, check=True)
        data = glyphs(subprocess.check_output([tool], cwd=tmp))
    if args.check:
        if DEST.read_text() != data:
            raise SystemExit("Lantern font coverage changed. Review the new glyphs.")
        print("All four Lantern typefaces matched the playground atlas.")
    else:
        DEST.write_text(data)
