# SPDX-License-Identifier: GPL-3.0-only
"""Run the RustV header indexer on complete and partial source buffers."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


with TemporaryDirectory(prefix="RustV symbol scan ") as temp:
    work = Path(temp)
    source = work / "symbols.rv"
    indexer = "\n".join((ROOT / "compiler" / name).read_text(encoding="utf-8")
                        for name in ("generics.rv", "parameter_bounds.rv", "symbols.rv"))
    source.write_text(indexer + """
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
        "impl", "<", "T", ">", "other", ".", "Read", "<", "fn", "(", "T", ")", "-", ">",
            "list", "<", "T", ">", ">", "for", "Cell", "<", "T", ">", "{",
            "fn", "read", "(", "self", ")", "{", "}",
        "}",
        "fn", "unfinished", "(",
    ];
    for item in source_symbols(words) {
        let owner = if item.owner == 0 { "-" } else { words[item.owner] };
        let end = option_unwrap_or(list_get(words, item.end), "EOF");
        print(text_join([owner, words[item.first], words[item.first + 1], end], " "));
    }
    if list_len(source_symbols([])) != 0 { return err("empty source"); }
    let item = [
        "enum", "Status", "{", "Idle", ",", "Read", "(", "(", "int", ",", "text", ")", ")", ",",
        "Done", "{", "fn", "(", "int", ")", "-", ">", "bool", "check", "}", ",", "}",
    ];
    let fields = source_symbols(item)[0].variants;
    if list_len(fields) != 3 || fields[0].name != 3 || fields[0].close != 3 ||
       fields[1].name != 5 || fields[1].close != 12 || fields[2].name != 14 || fields[2].close != 24 {
        return err("variant boundaries");
    }
    for stop in 0..list_len(item) {
        for symbol in source_symbols(item[..stop]) {
            for field in symbol.variants {
                if field.name >= stop || field.close > stop || field.close < field.name {
                    return err("incomplete variant");
                }
            }
        }
    }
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
Cell impl < {
Cell fn read {
- fn unfinished EOF
""")
    for tail in ("Read(", "Read((T,", "Read { list<T> items,", "Read { fn(T) ->", "Read(bool }", "Read { T name )"):
        source.write_text("enum State<T> { Empty, " + tail, encoding="utf-8")
        errors = []
        for stage in STAGES:
            result = subprocess.run([stage, "emit-module", source, "-o", work / "bad.rs"],
                                    capture_output=True, text=True, timeout=20)
            assert result.returncode and "panicked" not in result.stderr, (tail, result)
            errors.append(result.stderr)
        assert len(set(errors)) == 1, (tail, errors)
    print("Header owners, nested defaults, enum payloads and incomplete headers passed")
