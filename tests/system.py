"""Linux native core integration, run from the RustV root."""
import csv
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile

with tempfile.TemporaryDirectory(dir="build") as tmp:
    work = Path(tmp)
    for cc in ("build/rustv0", "build/rustv1"):
        exe = work/"tool"
        def build(source):
            subprocess.run([cc, "build", source, "-o", exe], check=True)
        build("tests/system.rv")
        output = subprocess.check_output([exe]).decode().split("\n", 3)
        stats = os.statvfs("/")
        assert int(output[0]) == stats.f_frsize and int(output[1]) == stats.f_blocks
        assert json.loads(output[2]) == 'a\n"b\\c'
        assert list(csv.reader(io.StringIO(output[3], newline=""))) == [["x,y",'a"b',"line\r\nend"]]
        build("examples/space_budget.rv")
        for args, status in [([],2), ([tmp,"x"],1), ([tmp,"0"],0), ([tmp+"/absent","0"],1)]:
            run = subprocess.run([exe,*args],capture_output=True)
            assert run.returncode == status, run
        for body in ['match ok(1) { ok(n) { print(int_text(n)); } }',
                     'let n = parse_int("1")?;', 'let r = sorted_by([1], missing);']:
            source = work/"invalid.rv"
            source.write_text("fn main() {"+body+"}")
            assert subprocess.run([cc,"build",source,"-o",exe],capture_output=True).returncode != 0
print("Both native stages passed Linux system, result, sorting, output and exit-status checks")
