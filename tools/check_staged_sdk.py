"""Compile and run a tiny consumer against the exact staged Linux SDK."""
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile


def check_sdk(sdk, work):
    env = {"HOME": str(work), "PATH": ""}
    for name, source in {
        "static": 'use std text; fn main() { print(text.trim(" ready ")); }',
        "shared": '''
use std parquet;
use std syntax;
use std json;
use std text;
use sdk gitbox_storage;
json struct Probe(text message);
fn verify(path snapshot) -> result<int> {
    let tree=syntax.parse("rust","fn check() {}")?;
    let nodes=syntax.nodes(tree,["function_item"],1);
    if list_len(nodes)!=1 {return err("expected function");}
    if let some(name)=syntax.field(nodes[0],"name") {
        let stored=json.store_zstd(snapshot,Probe(syntax.text(name,80)),65536,65536)?;
        let record:Probe=json.read_zstd(snapshot,65536,65536)?;
        if record.message!="check" {return err("snapshot mismatch");}
    } else {return err("missing syntax field");}
    let rules = await_rust(gitbox_storage.text_rules("check.txt", "ordinary prose"));
    if list_len(rules)!=0 {return err("unexpected rule");}
    print(text.trim(" ready "));return ok(0);
}
fn main() -> int {
    match verify(args()[0]) {ok(code) {return code;} err(reason) {stderr(reason);return 1;}}
}
''',
    }.items():
        program = work / f"{name}.rv"
        program.write_text(source + "\n")
        executable = work / name
        subprocess.run([sdk / "rustv1", "build", program, "-o", executable], check=True, env=env)
        if subprocess.check_output([executable, work / "snapshot.zst"], env=env) != b"ready\n":
            raise RuntimeError(f"staged {name} SDK consumer produced the wrong output")


def check_package(package):
    with tempfile.TemporaryDirectory(dir=None if package.is_dir() else package.parent) as temp:
        root = Path(temp)
        if package.is_dir():
            sdk = package
        else:
            sdk = root / "sdk"
            sdk.mkdir()
            # This is the archive just written by the packager. Its generated
            # aliases are relative and all regular files are under the SDK root.
            with tarfile.open(package, "r:gz") as tar:
                tar.extractall(sdk, filter="data")
        check_sdk(sdk, root)


if __name__ == "__main__":
    check_package(Path(sys.argv[1]).resolve())
