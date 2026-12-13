"""Check data modules with both compiler stages, including failed staged writes."""
from pathlib import Path
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
for stage in ("rustv0", "rustv1"):
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        app = work / "test"
        (work / "bad").write_bytes(b'v,x\n1,"x\ny"\n2\n')
        (work / "saved").write_bytes(b"safe")
        for fixture in ("data", "csv_stream"):
            subprocess.run([ROOT / "build" / stage, "build", ROOT / f"tests/{fixture}.rv",
                            "-o", app], check=True)
            output = subprocess.check_output([app], cwd=work, timeout=20)
            assert output == (b"3\n" if fixture == "data" else b"")
        assert (work / "saved").read_bytes() == b"safe"
        assert (work / "rows").read_bytes() == b'v,x\n1,"x\ny"\n2,\xff\n'
        assert (work / "rows.idx").read_bytes() == struct.pack(">4Q", 0, 4, 12, 3)
        assert {p.name for p in work.iterdir()} == {"bad", "saved", "rows", "rows.idx", "test"}
