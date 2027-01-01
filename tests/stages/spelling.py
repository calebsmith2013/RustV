# SPDX-License-Identifier: GPL-3.0-only
"""Compare both spelling thresholds with a full alignment table and all compiler stages."""
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, SUFFIX

SOURCE = ROOT / "compiler/spelling.rv"
ORACLE = r'''
fn expected(a: &[u8], b: &[u8]) -> u64 {
    // Compute every alignment, including costs beyond the suggestion limit.
    let mut table = [[0u8; 65]; 65];
    for i in 0..=a.len() { table[i][0] = i as u8; }
    for j in 0..=b.len() { table[0][j] = j as u8; }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let mut cost = (table[i - 1][j] + 1)
                .min(table[i][j - 1] + 1)
                .min(table[i - 1][j - 1] + u8::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                cost = cost.min(table[i - 2][j - 2] + 1);
            }
            table[i][j] = cost;
        }
    }
    table[a.len()][b.len()] as u64
}

fn check(a: &str, b: &str) {
    let full = expected(a.as_bytes(), b.as_bytes());
    for limit in [1, 2] {
        let actual = rustv::rv_spelling_distance(
            a.len() as u64, b.len() as u64, limit,
            |i, j| a.as_bytes()[i as usize] == b.as_bytes()[j as usize],
        );
        assert_eq!(actual, full.min(limit + 1), "{a} -> {b}, limit {limit}");
    }
}

fn stream<'a>(word: &str, items: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut items = items;
    rustv::rv_spelling_search(word.len() as u64, || items.next(), |candidate, score, repeated| {
        rustv::rv_spelling_step(score, candidate.len() as u64, repeated, |i,j| {
            word.as_bytes()[i as usize] == candidate.as_bytes()[j as usize]
        })
    })
}

fn main() {
    let mut names = vec![String::new()];
    for i in 0..121 {
        for ch in ['a', 'b', '_'] { names.push(format!("{}{ch}", names[i])); }
    }
    for a in &names {
        for b in &names { check(a, b); }
    }
    // Borrow local names, including a match that must skip the end of the stream.
    for a in names.iter().filter(|a| a.len() >= 2) {
        let mut visited = 0;
        let entries = ["xx", a.as_str(), "late"];
        assert!(stream(a, entries.into_iter().inspect(|_| visited += 1)).is_none());
        assert_eq!(visited, 2);
        for group in names.chunks(7) {
            let mut close = group.iter().map(String::as_str)
                .filter(|s| s.len() >= 2 && expected(a.as_bytes(),s.as_bytes()) <= 1);
            let first = close.next();
            let best = if group.contains(a) || close.next().is_some() { None } else { first };
            assert_eq!(stream(a, group.iter().map(String::as_str)), best);
        }
    }
    for n in 0..=59 {
        let prefix = "x".repeat(n);
        for (a, b) in [("ab", "ba"), ("ba", "acb"), ("abbc", "bcab"),
                       ("aabc", "baba"), ("aab", "bcdef"), ("aab", "ababa")] {
            check(&format!("{prefix}{a}"), &format!("{prefix}{b}"));
        }
    }
    println!("Checked {} pairs at both spelling thresholds", names.len().pow(2) + 60 * 6);
}
'''


def error(source, word, replacement=None):
    path.write_text(source, encoding="utf-8")
    expected = [f"did you mean `{replacement}`?"] if replacement else []
    reports = set()
    for driver in STAGES:
        result = subprocess.run([driver, "check", "--fast", "--lib", "--json", path],
                                encoding="utf-8", capture_output=True, timeout=30)
        assert result.returncode == 1, result
        reports.add(result.stdout)
        item, = json.loads(result.stdout)["diagnostics"]
        location = item["location"]
        assert source[location["start"]:location["end"]] == word, (source, item)
        assert item["message"].startswith(f"unknown bound {word} for "), item
        assert item["help"] == expected, (driver, source, item, expected)
    assert len(reports) == 1, reports


with TemporaryDirectory(prefix="RustV diagnostic suggestions ") as folder:
    work = Path(folder)
    host = work / "host.rs"
    modules = set()
    for driver in STAGES:
        subprocess.run([driver, "emit-sync", SOURCE, "-o", host], check=True, timeout=60)
        modules.add(host.read_text(encoding="utf-8"))
    assert len(modules) == 1
    host.write_text(modules.pop() + ORACLE, encoding="utf-8")
    oracle = work / ("oracle" + SUFFIX)
    subprocess.run(["rustc", "--edition=2021", "-Copt-level=1", "-Dwarnings", host, "-o", oracle],
                   check=True, timeout=120)
    subprocess.run([oracle], check=True, timeout=60)

    path = work / "declaration.rv"
    for typo, correction in (("integre", "integer"), ("nubmer", "number"), ("flot", "float"),
                             ("sgined", "signed"), ("seend", "send"), ("shwo", "show"),
                             ("odr", "ord"), ("eqe", "eq"), ("ad", "add")):
        error(f"fn f<T: {typo}>(T x) {{}}", typo, correction)
    error("use std json; struct Value<T: jsno>(T field);", "jsno", "json")
    error("fn f<T: jsno>() {}", "jsno")
    error("fn f<T: number + numebr>() {}", "numebr")
    error("fn f<T: numebr + integer>() {}", "numebr")
    error("fn f<T: integer + flot>() {}", "flot")
    error("fn f<T: eq, U: show + ord, V: itegr>() {}", "itegr")
    error("trait Measured { fn size(self) -> int; } fn f<T: Mesured>() {}", "Mesured", "Measured")
    error("trait Code {} trait Mode {} fn f<T: Node>() {}", "Node")
    error("trait Mode {} trait Code {} fn f<T: Node>() {}", "Node")
    error("fn f<T: " + "a" * 65 + ">() {}", "a" * 65)

    # A slice module cannot import the text runtime.
    path.write_text("use native; fn f<T: shwo>() {} export fn go() -> int { 1 }", encoding="utf-8")
    for driver in STAGES:
        result = subprocess.run([driver, "emit-sync", "--slices", path, "-o", host],
                                encoding="utf-8", capture_output=True, timeout=30)
        assert result.returncode == 1 and "unknown bound shwo" in result.stderr, result
        assert "did you mean" not in result.stderr and "show" not in result.stderr, result

print("Generic spelling suggestions preserve cursor positions and skip duplicates, conflicts and ties")
