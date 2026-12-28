"""Compare imported Gitbox path, profile, filename and shard helpers with rustc."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

TESTS = Path(__file__).resolve().parents[1]
PROGRAMS = TESTS / "programs/interop"
PORT = TESTS.parent / "ports/gitbox/imported_export.rv"
EXPORT = ["valid_snapshot_commit_id", "research_base_profile", "safe_path_component",
          "is_training_text", "is_git_lfs_pointer", "document_kind_for_path",
          "generated_filename", "usable_parent"]
PATH_MODULE = ["usable_parent", "research_base_profile", "generated_filename",
               "safe_path_component", "valid_snapshot_commit_id"]


def selected(tool, source, names):
    return subprocess.check_output([tool, *(a for n in names for a in ("--function", n)), source])


def run(fixture, tool, driver, upstream):
    if upstream:
        parquet = upstream / "src/parquet_export.rs"
        shard = upstream / "src/parquet_shard.rs"
        for name in [*PATH_MODULE, "partial_path_for"]:
            assert selected(tool, fixture, [name]) == selected(tool, parquet, [name]), name
        manifest = selected(tool, upstream / "src/app.rs", ["export_manifest_path"])
        assert (PORT.parent / "export_manifest.rv").read_bytes().split(b"\n", 2)[2] == manifest
        assert selected(tool, fixture, ["export_manifest_path"]) == manifest
        assert selected(tool, fixture, ["parse_part_index"]) == selected(tool, shard, ["parse_part_index"])
        assert selected(tool, parquet, EXPORT) == PORT.read_bytes().split(b"\n", 2)[2]

    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        rs = d / "reference.rs"
        rs.write_text(fixture.read_text() + '''
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let path = Path::new(&args[0]);
    match usable_parent(path) {
        Ok(parent) => println!("parent {} {}", parent == Path::new(&args[1]), parent.to_str().is_some()),
        Err(msg) => println!("error {msg}"),
    }
    println!("sidecar {}", export_manifest_path(path).as_os_str() == &args[3]);
    match partial_path_for(path) {
        Ok(p) => {
            let mut suffix = args[4].clone();
            suffix.push(format!(".{}.partial", std::process::id()));
            println!("partial {}", p.as_os_str() == suffix);
        }
        Err(e) => println!("partial error {e}"),
    }
    println!("{}", parse_part_index(&args[0]).map_or("none".into(), |n| n.to_string()));
    let raw = args[2].to_str().unwrap();
    println!("{}", research_base_profile(raw).unwrap_or("none"));
    println!("{} {} {}", generated_filename(raw), safe_path_component(raw), valid_snapshot_commit_id(raw));
}
''')
        rv = d / "entry.rv"
        rv.write_text('''use std fs;
use std env;
fn flag(bool v) -> text { return if v {"true"} else {"false"}; }
fn check() -> result<int> {
    let argv=args();
    match usable_parent(argv[0]) {
        ok(parent) {
            let utf8=if let some(value)=fs.to_text(parent) {true} else {false};
            print(text_join(["parent",flag(parent==argv[1]),flag(utf8)]," "));
        }
        err(reason) {print(text_join(["error",reason]," "));}
    }
    print(text_join(["sidecar",flag(fs.os_equal(export_manifest_path(argv[0]),argv[3]))]," "));
    match partial_path_for(argv[0]) {
        ok(p) {
            let suffix=path(text_join([".",int_text(env.process_id()),".partial"],""));
            print(text_join(["partial",flag(fs.os_equal(p,fs.append_os(argv[4],suffix)))]," "));
        }
        err(msg) {print(text_join(["partial error",msg]," "));}
    }
    match parse_part_index(argv[0]) {some(value) {print(int_text(value));} none() {print("none");}}
    let raw=path_text(argv[2])?;
    match research_base_profile(raw) {some(value) {print(value);} none() {print("none");}}
    print(text_join([flag(generated_filename(raw)),flag(safe_path_component(raw)),flag(valid_snapshot_commit_id(raw))]," "));
    return ok(0);
}
fn main() -> int {match check() {ok(code) {return code;} err(msg) {stderr(msg);return 1;}}}
''')
        native = d / 'native'
        imported = d / 'imported'
        tricky = d / "closures.rs"
        tricky.write_text("fn check(input: Option<u64>, x: Option<u64>) -> Option<bool> {"
                          " Some(input.ok_or_else(|| Some(x?)).is_err()) }")
        rejected = subprocess.run([tool, tricky], capture_output=True)
        assert rejected.returncode and not rejected.stdout and b"?" in rejected.stderr, rejected
        tricky.write_text('#[cfg(unix)] const LABEL: &str = "unix";\n'
                          '#[cfg(not(unix))] const LABEL: &str = "other";\n'
                          "fn label() -> &'static str { LABEL }")
        rejected = subprocess.run([tool, "--function", "label", tricky], capture_output=True)
        assert rejected.returncode and not rejected.stdout and b"ambiguous constant" in rejected.stderr, rejected
        subprocess.run(["rustc", "--edition=2021", rs, "-o", native], check=True)
        subprocess.run([driver, "build", fixture, rv, "-o", imported], check=True)
        names = [b"part-00000.parquet", b"part-18446744073709551615.parquet",
                 b"part-18446744073709551616.parquet", b"part-001.parquet", b"part-0000x.parquet"]
        # path, usable parent (empty for an error), sidecar, base of the PID-suffixed partial
        paths = [(name, b".", b"." + name + b".manifest.json", name) for name in names]
        paths.extend([(b"", b"", b"..manifest.json", b""), (b".", b"", b"./..manifest.json", b""),
                      (b"..", b"", b"../..manifest.json", b""), (b"/", b"", b"/..manifest.json", b""),
                      (b"folder/item", b"folder", b"folder/.item.manifest.json", b"folder/item"),
                      (b"folder/", b".", b".folder.manifest.json", b"folder"),
                      (b"folder/.", b".", b".folder.manifest.json", b"folder"),
                      (b"./folder//x", b"./folder", b"./folder/.x.manifest.json", b"./folder/x")])
        if os.name == "posix":
            paths.extend([(b"\xff/data", b"\xff", b"\xff/.data.manifest.json", b"\xff/data"),
                          (b"part-1234\xff.parquet", b".", b".part-1234\xff.parquet.manifest.json", b"part-1234\xff.parquet")])
        strings = ["", ".", "..", "/", "a\\b", "雪", "a/b.MAP", ".min", "x.MIN.js",
                   "A"*40, "a"*39+"Ｇ", "base-research-v1-123456ABCDEF",
                   "prefix-research-v1-mid-research-v1-123456abcDEF", "x-research-v1-１２"]
        for i in range(max(len(paths),len(strings))):
            path, parent, sidecar, partial = paths[i % len(paths)]
            args = [path, parent, strings[i % len(strings)], sidecar, partial]
            expected = subprocess.check_output([native,*args])
            assert b"sidecar true" in expected.splitlines(), (args, expected)
            if parent:
                assert expected.startswith(b"parent true ") and b"partial true" in expected.splitlines(), (args, expected)
            else:
                assert expected.startswith(b"error ") and b"partial error " in expected, (args, expected)
            assert subprocess.check_output([imported,*args]) == expected, args
        print(f"Matched rustc on {len(paths)} native filenames and {len(strings)} text/profile inputs.")


if __name__ == "__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("importer",type=Path)
    parser.add_argument("driver",type=Path)
    parser.add_argument("--upstream",type=Path)
    args=parser.parse_args()
    compiler = args.driver.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        fixture = Path(tmp) / "rust_import_paths.rs"
        subprocess.run([compiler, "run", PROGRAMS / "import_source.rv", "--", compiler,
                        PROGRAMS / "rust_import_paths.rv", fixture], check=True)
        run(fixture, args.importer.resolve(), compiler, args.upstream)
