"""Select and compile top-level Rust functions one at a time against an installed RustV SDK."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("sdk", type=Path)
parser.add_argument("source", type=Path)
args = parser.parse_args()
sdk, source = args.sdk.resolve(), args.source.resolve()
declarations = re.findall(r"^(?:(?:pub(?:\(crate\))?|async|const|unsafe) +)*fn ([A-Za-z_][A-Za-z0-9_]*)",
                          source.read_text(), re.M)
results = {}
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    entry = work / "entry.rv"
    entry.write_text("fn main() {}\n")
    module = work / "selected.rv"
    for name in dict.fromkeys(declarations):
        selected = subprocess.run([sdk / "rustv-import", "--function", name, source], capture_output=True)
        if selected.returncode:
            status = "import error"
            diagnostic = selected.stderr.decode().strip().removeprefix(f"rustv-import: {source}:")
        else:
            module.write_bytes(selected.stdout)
            built = subprocess.run([sdk / "rustv1", "build", module, entry, "-o", work / "probe"], capture_output=True)
            status = "build error" if built.returncode else "compiled"
            diagnostic = built.stderr.decode().strip()
        results[name] = {"status":status}
        if diagnostic:
            results[name]["diagnostic"] = diagnostic
counts = Counter(results[n]["status"] for n in declarations)
print(json.dumps({"file": source.name, "declarations": len(declarations), "distinct_names": len(results),
                  "counts_by_declaration": counts, "functions": results}, indent=2))
