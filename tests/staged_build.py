# SPDX-License-Identifier: GPL-3.0-only
"""An edit that lands during compilation must cause a rebuild next time."""
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory(prefix="rustv-rebuild-") as tmp:
    work = Path(tmp)
    # Exercise the actual recipe, independently of a real compiler's speed.
    shutil.copyfile(root / "Makefile", work / "driver.mk")
    (work / "Makefile").write_text("""include driver.mk
app: source
\t$(call compile_staged,sh compile)
""")
    (work / "compile").write_text("""set -eu
test "$1" = -o
cat source > "$2"
if test -e fail; then exit 1; fi
if test -e edit; then
    sleep 0.05
    echo newer > source
    rm edit
fi
sleep 0.05
touch "$2"
echo 1 >> builds
""")

    def build(fail=False):
        result = subprocess.run(["make", "--no-print-directory", "app"], cwd=work, capture_output=True, text=True)
        assert (result.returncode != 0) == fail, result
        assert not list(work.glob(".app.*"))

    (work / "source").write_text("old\n")
    (work / "edit").touch()
    build()
    assert (work / "app").read_text() == "old\n"
    build()
    assert (work / "app").read_text() == "newer\n", "the end of the previous link masked a source edit"
    build()
    assert (work / "builds").read_text() == "1\n1\n", "unchanged input rebuilt"
    (work / "fail").touch()
    (work / "source").write_text("bad\n")
    build(fail=True)
    assert (work / "app").read_text() == "newer\n"
print("Concurrent source edits trigger a rebuild and failed links preserve the previous executable")
