# SPDX-License-Identifier: GPL-3.0-only
"""Run the RustV header indexer on complete and partial source buffers."""
from pathlib import Path
from tempfile import TemporaryDirectory

from module_examples import ROOT, program


with TemporaryDirectory(prefix="RustV symbol scan ") as temp:
    work = Path(temp)
    source = work / "symbols.rv"
    source.write_text((ROOT / "compiler/symbols.rv").read_text(encoding="utf-8") + """
fn main() -> result<unit> {
    let words = [
        "struct", "Point", "(", "int", "x", ")", ";",
        "impl", "<", "T", ">", "Pair", "<", "T", ">", "{",
            "fn", "pick", "(", "self", ",", "int", "n", "=", "if", "ok",
            "{", "1", "}", "else", "{", "2", "}", ")", "{",
                "{", "fn", "nested", "(", ")", "{", "}", "}",
            "}",
            "fn", "second", "(", "self", ")", "{", "}",
        "}",
        "trait", "Read", "{", "fn", "get", "(", "self", ")", ";", "}",
        "impl", "Read", "for", "Point", "{",
            "fn", "get", "(", "self", ")", "{", "}",
        "}",
        "impl", "other", ".", "Show", "for", "Tag", "{",
            "fn", "show", "(", "self", ")", "{", "}",
        "}",
        "fn", "unfinished", "(",
    ];
    for item in source_symbols(words) {
        let owner = if item.owner == 0 { "-" } else { words[item.owner] };
        let end = option_unwrap_or(list_get(words, item.end), "EOF");
        print(text_join([owner, words[item.first], words[item.first + 1], end], " "));
    }
    if list_len(source_symbols([])) != 0 { return err("empty source"); }
    for stop in 0..list_len(words) {
        for symbol in source_symbols(words[..stop]) {
            if symbol.end > stop || symbol.first >= symbol.end || symbol.owner >= stop {
                return err("invalid offset in a truncated buffer");
            }
        }
    }
    ok(())
}
""", encoding="utf-8")
    program(work, source, """- struct Point ;
Pair impl < {
Pair fn pick {
Pair fn second {
Read trait Read {
Read fn get ;
Point impl Read {
Point fn get {
Tag impl other {
Tag fn show {
- fn unfinished EOF
""")
    print("Header owners, nested defaults, partial source and body boundaries passed")
