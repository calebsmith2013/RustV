"""Check the Rust importer and native option/result behavior against rustc."""
from pathlib import Path
import subprocess
import sys
import tempfile

importer, compiler = (Path(arg).resolve() for arg in sys.argv[1:3])
program = """
fn parse(flag: bool, n: u64) -> Result<Option<u64>, String> {
    if !flag { return Err("bad input".to_owned()); }
    if n == 0 { Ok(None) } else { Ok(Some(n)) }
}
fn label(flag: bool, n: u64) -> Result<String, String> {
    let optional = parse(flag, n)?;
    match optional {
        Some(value) if value >= 4 => Ok("large".to_owned()),
        _ => Ok("small".to_owned())
    }
}
fn check(okay: bool) -> Result<(), String> {
    if okay { Ok(()) } else { Err("failure".to_owned()) }
}
fn line(flag: bool, n: u64) -> String {
    let answer = match label(flag, n) { Ok(label) => label, Err(reason) => reason };
    answer
}
fn mark() -> u64 {
    println!("evaluated argument");
    4
}
fn nested(value: Option<Option<u64>>) -> Option<u64> {
    let item = value??;
    Some(item)
}
fn success(flag: bool) -> bool {
    let typed: Option<u64> = None;
    let polled = flag.then_some(mark());
    if let Some(n) = polled {
        return nested(Some(Some(n))).unwrap_or(0) == 4;
    }
    check(typed.is_some()).is_err()
}
fn qualified(flag: bool) -> u64 {
    let data: Result<u64, String> = if flag { Result::Ok(7) } else { Result::Err("rejected".to_owned()) };
    let value = match data { Result::Ok(n) => n, Result::Err(_) => 0 };
    let slot = Option::Some(value);
    match slot { Option::Some(n) => n, Option::None => 3 }
}
enum Message { Body(String) }
fn ends(message: Message) -> bool {
    match message { Message::Body(text) => text.ends_with("!") }
}
fn numbers() -> Vec<u64> { vec![1u64, 2u64] }
fn selected(byte: u8) -> bool { matches!(byte, b'x' | b'y') }
fn summary(n: usize) -> String { format!("{} items", n) }
fn main() {
    println!("{}", qualified(true));
    println!("{}", qualified(false));
    println!("{}", line(false, 3));
    println!("{}", line(true, 4));
    println!("{}", line(true, 0));
    println!("{}", success(false));
    println!("{}", success(true));
    println!("{}", ends(Message::Body("hello!".to_owned())));
    println!("{}", selected(b'y'));
    println!("{}", summary(numbers().len()));
}
"""
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    src, rv = work / 'test.rs', work / 'test.rv'
    src.write_text(program)
    subprocess.run(['rustc', '--edition=2021', src, '-o', work / 'reference'], check=True)
    rv.write_bytes(subprocess.check_output([importer, src]))
    subprocess.run([compiler, 'build', rv, '-o', work / 'candidate'], check=True)
    expected = b'7\n0\nbad input\nlarge\nsmall\nevaluated argument\ntrue\nevaluated argument\ntrue\ntrue\ntrue\n2 items\n'
    assert subprocess.check_output([work / 'reference']) == subprocess.check_output([work / 'candidate']) == expected
    # Overlapping method names used to lower the entire receiver once per
    # candidate handler. Keep a deep valid chain fast enough for interactive use.
    src.write_text('fn lower(s: &str) -> String { s' + '.to_ascii_lowercase()' * 64 + ' }')
    assert subprocess.check_output([importer, src], timeout=5).count(b'text.ascii_lower(') == 64
    for invalid in (
        "fn wrong(x: Option<u64>) -> Result<u64, String> { Ok(x?) }",
        "fn wrong(x: Result<u64, bool>) -> Result<u64, String> { Ok(x?) }",
        "fn wrong(x: bool) -> Option<u64> { Some(x) }",
        "fn wrong(x: u64) -> Result<(), String> { x += 1; Ok(()) }",
        "fn wrong(x: Option<u64>) -> bool { match x { Some(n) => n > 2 } }",
        "fn wrong(a: &str, b: &str) -> Option<&str> { Some(a) }",
    ):
        src.write_text(invalid)
        run = subprocess.run([importer, src], capture_output=True)
        assert run.returncode and not run.stdout and b'test.rs:1:' in run.stderr, (invalid, run)
    # syn parses bare payload names alike for bindings, constants and unit variants.
    # For each valid Rust module, verify its pattern cannot become a catch-all.
    for sample in (
        'const HIT: &str = "hit"; fn test(x: Option<&str>) -> bool { match x { Some(HIT) => true, _ => false } }',
        'fn test(x: Option<Option<u64>>) -> bool { match x { Some(None) => true, _ => false } }',
        'const hit: u64 = 3; enum E { Num(u64) } fn test(x: E) -> bool { match x { E::Num(hit) => true, _ => false } }',
        'const HIT: u64 = 3; enum E { Num { n:u64 } } fn test(x:E) -> bool { match x { E::Num { n:HIT } => true, _ => false } }',
        'const HIT: u64 = 3; struct S { n:u64 } fn test(x:S) -> bool { match x { S { n:HIT } => true, _ => false } }',
        'mod m { pub const hit:u64 = 4; } use m::hit as matched; fn test(x:Option<u64>) -> bool { if let Some(matched) = x { true } else { false } }',
        'mod m { pub const hit:u64 = 4; } use m::*; fn test(x:Option<u64>) -> bool { if let Option::Some(hit) = x { true } else { false } }',
    ):
        src.write_text(sample)
        subprocess.run(['rustc', '--edition=2021', '--crate-type=lib', '-Awarnings', src, '-o', work / 'reference.rlib'], check=True)
        run = subprocess.run([importer, '--function', 'test', src], capture_output=True)
        assert run.returncode and not run.stdout and b'binding' in run.stderr, (sample, run)
    src.write_text('mod unrelated {} #[cfg(test)] use unrelated::*; fn test(x:Option<u64>) -> bool { if let Some(n) = x { n == 1 } else { false } }')
    assert subprocess.check_output([importer, '--function', 'test', src])
print("Option/Result construction, nested propagation, guarded and value matches, typed locals and eager arguments matched rustc.")
