"""Check associativity and precedence in long expressions across bootstrap stages."""
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    source = Path(tmp) / "mixed.rv"
    output = Path(tmp) / "mixed.rs"
    count = 512
    source.write_text("fn calculate() -> bool { return 1" + " - 2 * 3" * count + " == 0 || true && false; }")
    arithmetic = "(" * count + "1u64" + " - (2u64 * 3u64))" * count
    expected = f"return (({arithmetic} == 0u64) || (true && false));"
    for n in range(3):
        subprocess.run([root / "build" / f"rustv{n}", "emit-module", source, "-o", output], check=True)
        assert expected in output.read_text(), f"stage {n} changed operator grouping"
