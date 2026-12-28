"""Compare RustV's imported named types against rustc on pinned Gitbox definitions."""
import argparse
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
PROGRAMS = ROOT / "tests/programs/interop"
PROVIDER = ("parse_provider_name", "default_token_env", "default_token_command")
MAIN = '''
fn threshold(policy: &ResearchPolicy) -> u64 {
    policy.minimum_retained_bytes
}
fn research_count(value: ResearchDisposition) -> u64 {
    match value {
        ResearchDisposition::Retain => 0,
        ResearchDisposition::Dangerous(items) => if items.is_empty() { 0 } else { 1 },
        ResearchDisposition::TooSmall { minimum_bytes: minimum, .. } => minimum,
    }
}
fn owner(value: RepositoryScope) -> String {
    match value {
        RepositoryScope::ExternalOwner(name) => name,
        _ => "other".to_string(),
    }
}
fn source_label(provider: &str) -> &'static str {
    match parse_provider_name(provider) {
        Some(value) => provider_name(value),
        None => "unknown",
    }
}
fn main() {
    println!("{}", source_label("github"));
    println!("{}", source_label("gitea"));
    println!("{}", source_label("gitlab"));
    println!("{}", source_label("new forge"));
    println!("{}", default_token_env(Provider::GitLab));
    println!("{}", default_token_command(Provider::Gitea));
    println!("{}", threshold(&ResearchPolicy {
        filter_dangerous_repositories: false, minimum_retained_bytes: 42,
    }));
    println!("{}", owner(RepositoryScope::ExternalOwner("雪".to_string())));
    println!("{}", owner(RepositoryScope::Account));
    println!("{}", research_count(ResearchDisposition::Retain));
    println!("{}", research_count(ResearchDisposition::Dangerous(Vec::new())));
    println!("{}", research_count(ResearchDisposition::Dangerous(vec![DangerousFinding {
        path: "file".to_string(), rule_ids: vec!["rule"],
    }])));
    println!("{}", research_count(ResearchDisposition::TooSmall {
        minimum_bytes: 19, retained_bytes: 17,
    }));
}
'''


def translated(importer, source, selections=()):
    options = [part for name in selections for part in ("--function", name)]
    return subprocess.check_output([importer, *options, source])


def check(fixture, importer, driver, upstream):
    port = ROOT / "ports/gitbox/provider.rv"
    assert translated(importer, fixture, PROVIDER) == port.read_bytes().split(b"\n", 2)[2]
    if upstream:
        assert translated(importer, upstream / "src/app.rs", PROVIDER) == translated(importer, fixture, PROVIDER)
        modules = [(upstream / "src" / name).read_text() for name in ("app.rs", "research.rs")]
        for item in fixture.read_text().split("\n", 2)[2].split("\n}\n"):
            if item.strip():
                assert any(item.strip() + "\n}" in source for source in modules), item
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        source = work / "records.rs"
        source.write_text(fixture.read_text() + MAIN)
        original = work / "original"
        app = work / "imported"
        subprocess.run(["rustc", "--edition=2021", "-A", "dead_code", source, "-o", original], check=True)
        subprocess.run([driver, "build", source, "-o", app], check=True)
        expected = "github\ngitea\ngitlab\nunknown\nGITLAB_TOKEN\npass show gitea/token\n42\n雪\nother\n0\n0\n1\n19\n".encode()
        assert subprocess.check_output([app]) == subprocess.check_output([original]) == expected

        # Rust specifies field evaluation order by initializer, even when fields
        # were listed in a different order at the definition.
        source.write_text('''struct Pair { first:u64, second:u64 }
fn first() -> u64 { println!("first"); 1 }
fn second() -> u64 { println!("second"); 2 }
fn value(p:Pair)->u64 { p.first }
fn main() { println!("{}", value(Pair{second:second(), first:first()})); }
''')
        subprocess.run(["rustc", "-A", "dead_code", source, "-o", original], check=True)
        subprocess.run([driver, "build", source, "-o", app], check=True)
        assert subprocess.check_output([app]) == subprocess.check_output([original]) == b"second\nfirst\n1\n"

        for sample in (
            '#[repr(C)] struct Header { size:u64 } fn f(h:Header)->u64 { h.size }',
            'enum Kind { A=8 } fn main() {}',
            '#[derive(Custom)] struct Header { size:u64 } fn main() {}',
            '#[cfg(unix)] enum Kind { A } fn get()->Kind { Kind::A }',
            'struct Boxed<T>{ value:T } fn main() {}',
            'enum Kind { A } fn value()->Kind { Kind::Missing }',
            'enum Kind { A(bool) } fn value()->Kind { Kind::A(42u64) }',
            'struct Pair { a:u64, b:bool } fn value()->Pair { Pair { a:7 } }',
            'enum Kind { A{flag: bool} } fn bad(k:Kind)->bool { match k { Kind::A{typo}=>typo } }',
            'struct Data { yes:bool } fn bad(value:&Data)->&Data {value}',
            "struct Data { yes:bool } fn bad()->&'static Data { &Data{yes:true} }",
            'struct Data { path:String } fn bad(value:&Data)->String {value.path}',
            'struct Data { yes:bool } fn bad(value:&mut Data)->bool {value.yes}',
            'struct Data { yes:bool } struct Store { data:Option<&Data> } fn main() {}',
        ):
            source.write_text(sample)
            invalid = subprocess.run([importer, source], capture_output=True)
            assert invalid.returncode and not invalid.stdout, sample

        source.write_text('struct Tracker { alive:bool } impl Drop for Tracker { fn drop(&mut self) { println!("drop"); } } fn alive(t:Tracker)->bool { t.alive }')
        invalid = subprocess.run([importer, "--function", "alive", source], capture_output=True)
        assert invalid.returncode and b"manual trait" in invalid.stderr and not invalid.stdout


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("importer", type=Path)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("--upstream", type=Path)
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        fixture = Path(tmp) / "rust_import_records.rs"
        subprocess.run([compiler, "run", PROGRAMS / "import_source.rv", "--", compiler,
                        PROGRAMS / "rust_import_records.rv", fixture], check=True)
        check(fixture, args.importer.resolve(), compiler, args.upstream)
