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
fn drain(mut numbers: Vec<usize>) -> usize {
    numbers.push(numbers.len());
    let mut total: usize = 0;
    while let Some(n) = numbers.pop() { total += n; }
    if numbers.pop().is_some() { return 99; }
    total
}
fn stack() -> usize {
    let mut empty: Vec<usize> = Vec::new();
    empty.push(7);
    let mut more = Vec::<usize>::new();
    more.push(drain(empty));
    if more.contains(&8) && !more.contains(&0) { return drain(more); }
    0
}
fn bulk() -> usize {
    let mut xs: Vec<usize> = Vec::new();
    let extra: Vec<usize> = vec![3, 7, 5];
    xs.extend(extra);
    xs.extend(Vec::<usize>::new());
    xs.truncate(xs.len() + 1);
    xs.truncate(2);
    let result = xs.pop().unwrap_or(0);
    xs.clear();
    xs.extend(vec![result, xs.len()]);
    drain(xs)
}
fn selections() -> usize {
    let values = vec![2usize, 3usize, 5usize, 7usize];
    let prefix = values[..=1].to_vec();
    let all = values[..].to_vec();
    let middle = all[1..3].to_vec();
    let tail = middle[1..].to_vec();
    let mut sum = tail[0];
    let i = 99usize;
    for i in 0..values.len() {
        if i == 1 { continue; }
        sum += values[i];
    }
    for _ in 2..=3 { sum += prefix[1]; }
    for j in usize::MAX..=usize::MAX { if j == usize::MAX { sum += 1; } }
    sum + i
}
fn edits() -> bool {
    let mut names = vec!["a".to_owned(), "c".to_owned()];
    names.insert(1, "b".to_owned());
    names.insert(names.len(), names[1].to_owned());
    let mut tail = names.split_off(1);
    let removed = tail.swap_remove(0);
    let shifted = tail.remove(0);
    let empty = tail.split_off(tail.len());
    let moved = names.split_off(0);
    removed == "b" && shifted == "b" && tail[0] == "c" && moved[0] == "a" &&
        empty.is_empty() && names.is_empty()
}
fn ordered(mut numbers: Vec<usize>) -> bool {
    let mut labels: Vec<String> = vec!["雪".to_owned(), "a".to_owned(), "a".to_owned()];
    if labels.is_sorted() || numbers.is_sorted() { return false; }
    labels.reverse();
    if labels[2] != "雪".to_owned() { return false; }
    let last = labels.len() - 1;
    labels.swap(0, last);
    if labels[0] != "雪".to_owned() { return false; }
    labels.sort();
    labels.dedup();
    if labels.len() != 2 { return false; }
    numbers.dedup();
    if numbers.len() != 3 { return false; }
    numbers.sort_unstable();
    numbers.dedup();
    if numbers.len() != 2 { return false; }
    labels.is_sorted() && labels[0] == "a".to_owned() && numbers[0] == 2 && numbers.is_sorted()
}
struct Mark { offset: usize }
fn visits(bytes: &[u8], names: Vec<String>) -> bool {
    let index = 100usize;
    let mut seen = 0usize;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == 255u8 { seen += index; }
    }
    for byte in bytes { if *byte == 0u8 && bytes.contains(byte) { seen += 1; } }
    for byte in bytes.iter().copied() { if byte == 128u8 { seen += 2; } }
    for (i, name) in names.into_iter().enumerate() {
        if i == 1 { continue; }
        if name.ends_with("z") { seen += i; }
    }
    for (_, n) in vec![2usize, 3usize].iter().copied().enumerate() { seen += n; }
    let extra = vec![4usize, 6usize];
    for &n in &extra { seen += n; }
    for (i, &n) in extra.iter().enumerate() { seen += i + n; }
    for n in vec![4usize, 5usize] { seen += n; break; }
    for _ in Vec::<u64>::new().into_iter().enumerate() { return false; }
    let marks = vec![Mark { offset: 9usize }];
    for (i, mark) in marks.iter().enumerate() { seen += i + mark.offset; }
    index == 100 && seen == 45 && bytes.contains(&255) && !bytes.contains(&17u8)
}
fn selected(byte: u8) -> bool { matches!(byte, b'x' | b'y') }
fn summary(n: usize) -> String { format!("{} items", n) }
fn build_text(piece: &str, times: usize) -> String {
    let mut out = String::new();
    out.push_str("discard");
    out.clear();
    let saved = piece.repeat(times);
    out.push_str(&saved);
    out.push('🙂');
    out += piece;
    if out.chars().count() != 7 || out.len() != 13 { return "wrong".to_owned(); }
    out
}
fn utf8(value: &str, needle: char) -> bool {
    let first = value.find(needle).unwrap_or(99);
    let last = value.rfind("雪").unwrap_or(99);
    let mut copied = String::new();
    for ch in value.chars() { copied.push(ch); }
    for (index, ch) in value.chars().enumerate() {
        if ch != '🙂' { continue; }
        if index != 2 { return false; }
    }
    for (offset, ch) in value.char_indices() {
        if value.get(offset..=offset) == Some("a") && ch != 'a' { return false; }
        if ch == needle && offset != first && offset != last { return false; }
    }
    copied == value && &value[..first] == "a" && &value[last..] == "雪" &&
        first == 1 && last == 8 && value.get(2..3).is_none() && value.get(1..=3) == Some("雪") &&
        value.get(0..=usize::MAX).is_none()
}
fn main() {
    println!("{}", utf8("a雪🙂雪", '雪'));
    println!("{}", build_text("é", 2));
    println!("{}", visits(&[0, 255, 128], vec!["x".to_owned(), "z".to_owned(), "z".to_owned()]));
    println!("{}", edits());
    println!("{}", ordered(vec![7usize, 2usize, 7usize]));
    println!("{}", selections());
    println!("{}", bulk());
    println!("{}", stack());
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
    expected = 'true\néé🙂é\n'.encode() + b'true\ntrue\ntrue\n125\n9\n9\n7\n0\nbad input\nlarge\nsmall\nevaluated argument\ntrue\nevaluated argument\ntrue\ntrue\ntrue\n2 items\n'
    assert subprocess.check_output([work / 'reference']) == subprocess.check_output([work / 'candidate']) == expected
    subprocess.run([compiler, 'build', src, '-o', work / 'direct'], check=True)
    assert subprocess.check_output([work / 'direct']) == expected
    src.write_text(r'''
use std::collections::BTreeMap;
fn empty() -> BTreeMap<String, usize> { BTreeMap::new() }
fn names(mut map: BTreeMap<String, usize>) {
    println!("{}", map.is_empty());
    println!("{}", map.insert("雪".to_owned(), 9).is_none());
    map.insert("a".to_owned(), map.len());
    println!("{}", map.insert("雪".to_owned(), 3).unwrap_or(0));
    let key = "a".to_owned();
    println!("{}", map.get(&key).copied().unwrap_or(0));
    println!("{}", map.contains_key("雪"));
    for (i, value) in map.values().copied().enumerate() {
        println!("{}", i);
        println!("{}", value);
    }
    for key in map.into_keys() { println!("{}", key); }
}
struct Row { label: String }
fn rows() {
    let mut data: BTreeMap<u8, Row> = std::collections::BTreeMap::new();
    data.insert(3, Row { label: "three".to_owned() });
    data.insert(1, Row { label: "one".to_owned() });
    for &k in data.keys() { println!("{}", k); }
    for k in data.keys() { println!("{}", data.contains_key(k)); }
    println!("{}", data.remove(&7).is_none());
    for row in data.into_values() { println!("{}", row.label); }
}
fn main() {
    names(empty());
    rows();
    let nested = vec![BTreeMap::<u8, usize>::new()];
    println!("{}", nested[0].len());
    let mut map = BTreeMap::<char, bool>::new();
    map.insert('雪', true);
    println!("{}", map.remove(&'雪').unwrap_or(false));
    println!("{}", map.get(&'雪').copied().is_none());
    map.insert('a', false);
    map.clear();
    println!("{}", map.is_empty());
}
''')
    subprocess.run(['rustc', '--edition=2021', src, '-o', work / 'reference'], check=True)
    rv.write_bytes(subprocess.check_output([importer, src]))
    subprocess.run([compiler, 'build', rv, '-o', work / 'candidate'], check=True)
    subprocess.run([compiler, 'build', src, '-o', work / 'direct'], check=True)
    expected_maps = subprocess.check_output([work / 'reference'])
    for binary in ('candidate', 'direct'):
        assert subprocess.check_output([work / binary]) == expected_maps
    programs = Path(__file__).resolve().parents[1] / "programs/interop"
    sets = work / "rust_import_sets.rs"
    subprocess.run([compiler, "run", programs / "import_source.rv", "--", compiler,
                    programs / "rust_import_sets.rv", sets], check=True)
    subprocess.run(['rustc', '--edition=2021', sets, '-o', work / 'reference'], check=True)
    rv.write_bytes(subprocess.check_output([importer, sets]))
    assert "set_union(" in rv.read_text() and "set<text>" in rv.read_text()
    subprocess.run([compiler, 'build', rv, '-o', work / 'candidate'], check=True)
    subprocess.run([compiler, 'build', sets, '-o', work / 'direct'], check=True)
    expected_sets = subprocess.check_output([work / 'reference'])
    for binary in ('candidate', 'direct'):
        assert subprocess.check_output([work / binary]) == expected_sets
    # Compare all half-open and inclusive endpoints across 1-, 2-, 3- and
    # 4-byte scalars, including empty ranges inside a scalar and past EOF.
    src.write_text("""
fn table(s: &str) {
    for start in 0..=s.len() + 1 {
        for end in 0..=s.len() + 1 {
            println!("{}", s.get(start..end).unwrap_or("invalid"));
            println!("{}", s.get(start..=end).unwrap_or("invalid"));
        }
    }
}
fn main() { table("aé雪🙂"); }
""")
    subprocess.run(['rustc', '--edition=2021', src, '-o', work / 'reference'], check=True)
    subprocess.run([compiler, 'build', src, '-o', work / 'direct'], check=True)
    assert subprocess.check_output([work / 'direct']) == subprocess.check_output([work / 'reference'])
    src.write_text(r'''
fn first_block(data: &[u8], width: usize) -> Option<&[u8]> {
    for part in data.chunks_exact(width) { return Some(part); }
    None
}
fn blocks(data: &[u8], width: usize) {
    if let Some(first) = first_block(data, width) { println!("{}", first.len()); }
    for (i, part) in data.chunks(width).enumerate() {
        println!("{}", i);
        println!("{}", part.len());
        println!("{}", part[0]);
    }
    for part in data.chunks_exact(width) { println!("{}", part[width - 1]); }
    for (i, part) in data.windows(width).enumerate() {
        if i == 1 { continue; }
        println!("{}", part[0]);
        if i == 2 { break; }
    }
}
fn first_line(value: &str) -> Option<&str> {
    for line in value.lines() { return Some(line); }
    None
}
fn parts(value: &str, delimiter: &str) {
    for (i, word) in value.split_whitespace().enumerate() {
        if i == 1 { continue; }
        println!("{}", i);
        println!("{}", word);
    }
    for (i, line) in value.lines().enumerate() {
        println!("{}", i);
        println!("{}", line);
    }
    for part in value.split(delimiter) { println!("{}", part); }
    for (_, part) in value.split('雪').enumerate() { println!("{}", part); }
    println!("{}", first_line(value).unwrap_or("missing"));
}
fn main() {
    blocks(&[0, 255, 128, 17, 33], 2);
    blocks(b"abcd", 1);
    blocks(b"x", usize::MAX);
    blocks(b"", 3);
    parts("", "");
    parts("雪a雪雪\r\n\n", "雪");
    parts("one　two\t🙂 words\r", "");
    parts("::a::::", "::");
    for word in "a b".to_owned().split_whitespace() { println!("{}", word); break; }
}
''')
    subprocess.run(['rustc', '--edition=2021', src, '-o', work / 'reference'], check=True)
    subprocess.run([compiler, 'build', src, '-o', work / 'direct'], check=True)
    assert subprocess.check_output([work / 'direct']) == subprocess.check_output([work / 'reference'])
    # Overlapping method names used to lower the entire receiver once per
    # candidate handler. Keep a deep valid chain fast enough for interactive use.
    src.write_text(r'''
fn index(n: usize) -> usize { println!("index"); n }
fn amount(n: u64) -> u64 { println!("amount"); n }
fn main() {
    let width: usize = 3;
    let mut grid: Vec<Vec<u64>> = vec![vec![amount(2); width]; 2];
    grid[index(0)][index(1)] = amount(9);
    grid[index(1)][index(1)] += amount(grid[0][1]);
    grid[1][1] -= grid[0][0];
    println!("{}", grid[0][1]);
    println!("{}", grid[1][1]);
    let empty = vec![amount(3); 0];
    println!("{}", empty.len());
}
''')
    subprocess.run(['rustc', '--edition=2021', src, '-o', work / 'reference'], check=True)
    rv.write_bytes(subprocess.check_output([importer, src]))
    subprocess.run([compiler, 'build', rv, '-o', work / 'candidate'], check=True)
    assert subprocess.check_output([work / 'reference']) == subprocess.check_output([work / 'candidate'])
    src.write_text('fn lower(s: &str) -> String { s' + '.to_ascii_lowercase()' * 64 + ' }')
    assert subprocess.check_output([importer, src], timeout=5).count(b'text.ascii_lower(') == 64
    for invalid in (
        'use std::collections::BTreeMap; fn wrong(m: BTreeMap<u64, bool>) { m.insert(0, false); }',
        'use std::collections::BTreeMap; fn wrong(mut m: BTreeMap<u64, bool>) { m.remove(0); }',
        'use std::collections::BTreeMap; fn wrong(mut m: BTreeMap<u8, bool>) { m.insert(256, true); }',
        'use std::collections::BTreeMap; fn wrong(m: BTreeMap<u64, String>) { let s = m.get(&0).copied(); }',
        'use std::collections::BTreeMap; fn wrong(m: BTreeMap<u64, bool>) { for x in m.into_keys().copied() {} }',
        'use std::collections::BTreeMap; fn wrong(m: BTreeMap<u64, bool>) { m.clear(); }',
        'use std::collections::BTreeMap; fn wrong() { let m = BTreeMap::new(); }',
        'use std::collections::BTreeSet; fn wrong() { let s = BTreeSet::new(); }',
        'use std::collections::BTreeSet; fn wrong(s: BTreeSet<u64>) { s.insert(1); }',
        'use std::collections::BTreeSet; fn wrong(mut s: BTreeSet<u64>) { s.remove(2); }',
        'use std::collections::BTreeSet; fn wrong(mut s: BTreeSet<u8>) { s.insert(256); }',
        'use std::collections::BTreeSet; fn wrong(s: BTreeSet<u64>) { s.contains(2); }',
        'use std::collections::BTreeSet; fn wrong(s: BTreeSet<u64>) { s.is_subset(s); }',
        'use std::collections::BTreeSet; fn wrong(s: BTreeSet<String>) { for n in s.iter().copied() {} }',
        'use std::collections::BTreeSet; fn wrong() { let s = BTreeSet::<Vec<u8>>::new(); }',
        'use std::collections::{BTreeSet, BTreeMap}; fn wrong() { let s: BTreeSet<u8> = BTreeMap::new(); }',
        'fn wrong(v: Vec<String>) { let s = v.first().copied(); }',
        'fn wrong(v: Vec<bool>) { let s = v.get(true).copied(); }',
        'fn wrong(fallback: &[u8], s: String) -> &[u8] { for x in s.as_bytes().chunks(2) { return x; } fallback }',
        'fn wrong(s: &str) { for x in s.chunks(2) {} }',
        'fn wrong(s: &[u8], width: u64) { for x in s.windows(width) {} }',
        'fn wrong(s: &[u8]) { for x in s.chunks_exact(2) { let n: u8 = x; } }',
        'fn wrong(s: &str) { for x in s.split(2usize) {} }',
        'fn wrong(n: usize) { for x in n.lines() {} }',
        'fn wrong(s: &str) { for x in s.lines() { let n: char = x; } }',
        'fn wrong(backup: &str, s: String) -> &str { for x in s.lines() { return x; } backup }',
        'fn wrong(s: &str) { let n = s[1]; }',
        'fn wrong(s: &str, i: u64) -> Option<&str> { s.get(i..) }',
        'fn wrong(s: &str) -> Option<usize> { s.find(false) }',
        'fn wrong(s: &str) { for (i, ch) in s.char_indices() { let x: usize = ch; } }',
        'fn wrong(out: String) { out.push_str("a"); }',
        'fn wrong(mut out: &str) { out.clear(); }',
        'fn wrong(mut out: String) { out.push("雪"); }',
        'fn wrong(mut out: String, suffix: String) { out += suffix; }',
        'fn wrong(mut out: String, suffix: String) { out.push_str(suffix); }',
        'fn wrong(s: &str, n: u64) -> String { s.repeat(n) }',
        "fn wrong(x: Option<u64>) -> Result<u64, String> { Ok(x?) }",
        "fn wrong(x: Result<u64, bool>) -> Result<u64, String> { Ok(x?) }",
        "fn wrong(x: bool) -> Option<u64> { Some(x) }",
        "fn wrong(xs: Vec<u64>) -> Option<u64> { xs.pop() }",
        "fn wrong(mut xs: Vec<u64>) { xs.push(false); }",
        "fn wrong(xs: Vec<u64>) { xs[0] = 1; }",
        "fn wrong(mut xs: Vec<u64>, n: u64) { xs[n] = 2; }",
        "fn wrong(mut xs: Vec<u64>) { xs[0] = true; }",
        "fn wrong(mut xs: Vec<bool>) { xs[0] += false; }",
        "fn wrong(mut xs: Vec<u64>) { xs[0][1] = 2; }",
        "fn wrong(mut xs: &[u8]) { xs[0] = 2; }",
        "fn wrong(n: u64) -> Vec<bool> { vec![true; n] }",
        "fn wrong() -> Vec<bool> { vec![true; 1; 2] }",
        "fn wrong(xs: Vec<u64>) -> bool { xs.contains(&false) }",
        "fn wrong(mut xs: Vec<u64>) { xs.extend(vec![false]); }",
        "fn wrong(mut xs: Vec<u64>, n: u64) { xs.truncate(n); }",
        "fn wrong(xs: Vec<u64>) { xs.clear(); }",
        "fn wrong(xs: Vec<u64>) { xs.swap_remove(0); }",
        "fn wrong(mut xs: Vec<u64>, n: u64) { xs.remove(n); }",
        "fn wrong(mut xs: Vec<u64>) { xs.insert(0, false); }",
        "fn wrong(mut xs: Vec<u64>) -> u64 { xs.split_off(0) }",
        "fn wrong(xs: Vec<u64>) { xs.reverse(); }",
        "fn wrong(mut xs: Vec<u64>, n: u64) { xs.swap(0, n); }",
        "fn map_clear() {}",
        "fn set_insert() {}",
        "fn wrong(xs: Vec<u64>) { xs.dedup(); }",
        "struct Row { key: u64 } fn wrong(mut xs: Vec<Row>) { xs.dedup(); }",
        "fn wrong(xs: Vec<u64>) { xs.sort_unstable(); }",
        "fn wrong(xs: Vec<u64>) { xs.sort(); }",
        "fn wrong(mut xs: Vec<u64>) { xs.sort(1); }",
        "struct Row { key: u64 } fn wrong(xs: Vec<Row>) -> bool { xs.is_sorted() }",
        "fn wrong(xs: Vec<u64>, n: u64) -> Vec<u64> { xs[..n].to_vec() }",
        "fn wrong(n: usize, end: u64) { for i in n..end {} }",
        "fn wrong(n: usize) { for i in n.. {} }",
        "fn wrong(xs: Vec<usize>) { for (i, x) in xs.enumerate() {} }",
        "fn wrong(xs: Vec<String>) { for x in xs.iter().copied() {} }",
        "fn wrong(xs: Vec<usize>) { for (i, i) in xs.into_iter().enumerate() {} }",
        "fn wrong(xs: Vec<usize>) { for x in xs.iter_mut() {} }",
        "fn wrong(xs: &[u8]) -> bool { xs.contains(&256) }",
        "fn wrong(xs: &[u8]) -> bool { xs.contains(17u8) }",
        "fn wrong(x: u64) -> Result<(), String> { x += 1; Ok(()) }",
        "fn wrong(x: Option<u64>) -> bool { match x { Some(n) => n > 2 } }",
        "fn wrong(a: &str, b: &str) -> Option<&str> { Some(a) }",
    ):
        src.write_text(invalid)
        run = subprocess.run([importer, src], capture_output=True)
        assert run.returncode and not run.stdout and b'test.rs:1:' in run.stderr, (invalid, run)
    src.write_text('use other::BTreeMap; fn inspect(m: BTreeMap<u64,bool>) -> usize { m.len() }')
    rejected = subprocess.run([importer, '--function', 'inspect', src], capture_output=True)
    assert rejected.returncode and not rejected.stdout, rejected
    src.write_text('use other::BTreeSet; fn inspect(s: BTreeSet<u64>) -> usize { s.len() }')
    rejected = subprocess.run([importer, '--function', 'inspect', src], capture_output=True)
    assert rejected.returncode and not rejected.stdout, rejected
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
