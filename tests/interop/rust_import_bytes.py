"""Check the pinned JSON and Parquet byte helpers with rustc and RustV."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parents[1]
PROGRAMS = HERE / "programs/interop"


def output(*cmd):
    return subprocess.check_output(cmd)


def run(fixture, importer, compiler, upstream):
    if upstream:
        for module, names in (
            ("app", ("skip_json_whitespace", "json_string_end", "json_value_end")),
            ("parquet_export", ("is_training_text", "is_git_lfs_pointer", "binary_format_hint", "binary_synopsis_language")),
        ):
            for name in names:
                flags = ["--function", name]
                if name == "json_value_end":
                    flags += ["--function", "json_string_end"]
                if name == "binary_synopsis_language":
                    flags += ["--function", "binary_format_hint"]
                actual = output(importer, *flags, upstream / f"src/{module}.rs")
                assert actual == output(importer, *flags, fixture), name
    prefix = b"version https://git-lfs.github.com/spec/v1\n"
    cases = [
        b"", b'""', b'"', b'abc"xyz"', b'"a\\"b"', b'"\\', b'"a\\\\"', b'"x"extra',
        b'\t\r\n "', b'\x0b "', b'"\xff"', '"雪"'.encode(), b'\xe2\x82',
        prefix, prefix + b"oid sha256:123", b"bad" + prefix + b"oid sha256:",
        b"[1,2]", b'{"a":"}","b":[true]}', b'["]",["x"]]', b'["\\',
        b"{{}", b"null,", b"}", b"]", b" ", b"12 ", b"[[]]",
    ]
    clfs = bytes.fromhex("1c5f0000f5c1f5c1")
    cases += [bytes(120) + clfs, bytes(119) + clfs, bytes(120) + clfs[:7],
              b"MZ" + bytes(118) + clfs, bytes.fromhex("15000100"), b"LOGG",
              b"\x7fELF", b"MZ", b"\x00asm", b"\xca\xfe\xba\xbe",
              b"SQLite format 3\x00", bytes(128)]
    # Include all byte values, both near quotes and as training text.
    cases += [b'"' + bytes([v]) + b'"' for v in range(256)]
    cases += [bytes([v]) for v in range(256)]
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        data = root / "inputs.bin"
        # Each short input is prefixed with its byte length.
        data.write_bytes(b"".join(bytes([len(c)]) + c for c in cases))

        # The native runner uses the source fixture unchanged.
        ref = root / "reference.rs"
        ref.write_text(fixture.read_text() + r'''
fn main() {
    let buf = std::fs::read(std::env::args_os().nth(1).unwrap()).unwrap();
    let mut rest = &buf[..];
    while let Some((&size, values)) = rest.split_first() {
        let (v, tail) = values.split_at(size as usize);
        rest = tail;
        println!("{} {}",is_training_text(v),is_git_lfs_pointer(v));
        for i in [0, 1, v.len(), usize::MAX] {
            let end = json_string_end(v,i).map(|x| x.to_string()).unwrap_or("none".into());
            let json = json_value_end(v,i).map(|x| x.to_string()).unwrap_or("none".into());
            println!("{} {} {}",end,json,skip_json_whitespace(v,i));
        }
        for path in ["asset.bin", "tree/TEST.BLF", "tree/FstxLogContainer.BLF"] {
            println!("{} {}",binary_format_hint(path,v),binary_synopsis_language(path,v));
        }
    }
}
''')
        output("rustc", "--edition=2021", ref, "-o", root / "reference")

        # Only the Rust fixture goes through the importer. The runner reads the
        # same exact cases using a generated RustV list of immutable literals.
        cli = root / "runner.rv"
        cli.write_text('''use std bytes;
fn bool_string(bool flag) -> text { return if flag {"true"} else {"false"}; }
fn show_end(option<int> end) -> text {
    match end {some(n) {return int_text(n);} none() {return "none";}}
}
fn main() {
    let cases = [''' + ",".join('hex"' + v.hex() + '"' for v in cases) + '''];
    for v in cases {
        print(text_join([bool_string(is_training_text(v)),bool_string(is_git_lfs_pointer(v))]," "));
        for i in [0,1,bytes.len(v),18446744073709551615] {
            print(text_join([show_end(json_string_end(v,i)),show_end(json_value_end(v,i)),int_text(skip_json_whitespace(v,i))]," "));
        }
        for name in ["asset.bin", "tree/TEST.BLF", "tree/FstxLogContainer.BLF"] {
            print(text_join([binary_format_hint(name,v),binary_synopsis_language(name,v)]," "));
        }
    }
}
''')
        rust = root / "helpers.rs"
        shutil.copyfile(fixture, rust)
        output(compiler, "build", cli, rust, "-o", root / "candidate")
        native = output(root / "reference", data)
        candidate = output(root / "candidate")
        assert candidate == native
        # A missing closing quote and an escaped closing quote both return None.
        assert native.splitlines()[:5] == [b"true false", b"none none 0", b"none none 1", b"none none 0",
                                           b"none none 18446744073709551615"]

        guards = root / "bounds.rs"
        guards.write_text("fn checked_read(data: &[u8], i: usize) -> u8 { data[i] }\n"
                          'fn main() { println!("{}", checked_read(b"hi",2)); }\n')
        output(compiler, "build", guards, "-o", root / "candidate")
        output("rustc", "--edition=2021", guards, "-o", root / "reference")
        for program in (root / "reference", root / "candidate"):
            r = subprocess.run([program], capture_output=True)
            assert r.returncode and b"out of bounds" in r.stderr, r

        # Half-open and inclusive bounds use Rust's empty-range and overflow rules.
        helpers = """
fn closed(v:&[u8], first:usize, last:usize)->usize {
    match v.get(first..=last) { Some(data) => data.len(), None => usize::MAX }
}
fn half_open(v:&[u8], first:usize,last:usize)->usize {
    match v.get(first..last) { Some(data) => data.len(), None => usize::MAX }
}
fn prefix(v:&[u8], last:usize)->bool { &v[..last] == b"a" }
fn suffix(v:&[u8], first:usize)->bool { &v[first..] == b"bc" }
"""
        statements=['println!("{}",prefix(b"abc",1));','println!("{}",suffix(b"abc",1));']
        for first in ("0","1","2","3","4","usize::MAX"):
            for end in ("0","1","2","3","4","usize::MAX"):
                for operation in ("closed","half_open"):
                    statements.append(f'println!("{{}}",{operation}(b"abc",{first},{end}));')
        guards.write_text(helpers+"fn main() {\n"+"\n".join(statements)+"\n}")
        output(compiler, "build", guards, "-o", root/"candidate")
        output("rustc", "--edition=2021", guards, "-o", root/"reference")
        assert output(root/"reference") == output(root/"candidate")

        guards.write_text(helpers+'fn main() { println!("{}",prefix(b"a",2)); }')
        output(compiler, "build", guards, "-o", root/"candidate")
        output("rustc", "--edition=2021", guards, "-o", root/"reference")
        for program in (root/"candidate",root/"reference"):
            assert subprocess.run([program],capture_output=True).returncode
        for literal in ('hex"a"', 'hex"fg"'):
            cli.write_text(f'use std bytes; fn main() {{ print(int_text(bytes.len({literal}))); }}')
            bad = subprocess.run([compiler, "build", cli, "-o", root / "bad"], capture_output=True)
            assert bad.returncode and b"hexadecimal digits" in bad.stderr, bad

        print(f"Seven unchanged Gitbox byte helpers matched rustc on {len(cases)} inputs at four offsets.")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("importer", type=Path)
    p.add_argument("compiler", type=Path)
    p.add_argument("--upstream", type=Path)
    args = p.parse_args()
    compiler = args.compiler.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        fixture = Path(tmp) / "rust_import_bytes.rs"
        subprocess.run([compiler, "run", PROGRAMS / "import_source.rv", "--", compiler,
                        PROGRAMS / "rust_import_bytes.rv", fixture], check=True)
        run(fixture, args.importer.resolve(), compiler, args.upstream)
