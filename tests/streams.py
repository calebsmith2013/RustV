"""Exercise shared handles, atomic replacements and byte regexes."""
from pathlib import Path
import stat
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    app = work / "swap"
    path = work / "input"
    link = work / "link"
    other = work / "discarded"
    link.symlink_to(path)
    for stage in ("rustv0", "rustv1"):
        path.write_bytes(b"a.a.\0\0\xffA.\0")
        path.chmod(0o751)
        subprocess.run([ROOT / "build" / stage, "build", ROOT / "tests/streams.rv",
                        "-o", app], check=True)
        subprocess.run([app, path, link, other], check=True, timeout=15)
        assert path.read_bytes() == b"#a.\0\0\xff#\0!"
        assert stat.S_IMODE(path.stat().st_mode) == 0o751
        assert link.is_symlink() and set(work.iterdir()) == {app, path, link}
