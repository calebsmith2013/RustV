# SPDX-License-Identifier: GPL-3.0-only
"""Use UTF-16 conversions from a synchronous host without Unicode crates."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES, SUFFIX


SOURCE = """
use std unicode as u;

fn units(text label) -> list<u16> { return u.utf16(label); }
fn decode(list<u16> data) -> result<text> { return u.from_utf16(data); }
fn measure(text label, fn(text) -> int count) -> int { return count(label); }
fn length(text label) -> int { return measure(label, u.utf16_len); }
fn bytes_at(text label, int units) -> option<int> { return u.utf16_offset(label, units); }
fn units_at(text label, int offset) -> option<int> { return u.utf16_index(label, offset); }
"""

HOST = r"""
fn check(label: &str) {
    let units: Vec<_> = label.encode_utf16().collect();
    assert_eq!(rustv::rv_length(label.into()), units.len() as u64);
    let data = rustv::rv_units(label.into());
    assert_eq!(data.clone().into_vec(), units);
    assert_eq!(rustv::rv_decode(data).unwrap(), label);

    let mut boundaries = vec![None; units.len() + 2];
    for byte in 0..=label.len() + 1 {
        let expected = label.get(..byte).map(|s| s.encode_utf16().count() as u64);
        assert_eq!(rustv::rv_units_at(label.into(), byte as u64), expected);
        if let Some(index) = expected {
            boundaries[index as usize] = Some(byte as u64);
        }
    }
    for (index, expected) in boundaries.into_iter().enumerate() {
        assert_eq!(rustv::rv_bytes_at(label.into(), index as u64), expected);
    }
    assert_eq!(rustv::rv_bytes_at(label.into(), u64::MAX), None);
    assert_eq!(rustv::rv_units_at(label.into(), u64::MAX), None);
}

fn main() {
    for text in ["", "\0", "e\u{301}", "A🌱éZ", "👩🏽‍💻", "\u{10ffff}", "🇮🇪"] {
        check(text);
    }
    for scalar in [0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x10000] {
        check(&format!("x{}z", char::from_u32(scalar).unwrap()));
    }
    for count in [127, 128, 129] {
        check(&"🌱".repeat(count));
    }
    for bad in [vec![0xd800], vec![0xdc00], vec![0xffff, 0xdfff],
                vec![0xdbff, 0xd800], vec![0xd800, 0x41]] {
        assert!(rustv::rv_decode(rustv::RvList::from_vec(bad)).is_err());
    }
}
"""


def main():
    with TemporaryDirectory(prefix="RustV UTF-16 ") as directory:
        work = Path(directory)
        source = work / "utf16.rv"
        output = work / "utf16.rs"
        source.write_text(SOURCE, encoding="utf-8")
        generated = None
        for stage in STAGES:
            modules = subprocess.check_output([stage, "--modules", "--sync"], text=True)
            assert "unicode" in modules.splitlines(), modules
            subprocess.run([stage, "emit-sync", source, "-o", output], check=True, timeout=30)
            current = output.read_text(encoding="utf-8")
            assert "pub mod unicode {" in current and "pub fn rv_utf16_len(" in current
            assert "unicode_segmentation" not in current and "unicode_normalization" not in current
            assert generated is None or current == generated
            generated = current
        output.write_text(generated + HOST, encoding="utf-8")
        binary = work / ("host" + SUFFIX)
        subprocess.run(["rustc", "--edition=2021", output, "-o", binary], check=True, timeout=90)
        subprocess.run([binary], check=True, timeout=30)

        for item, body in [
            ("count", "fn call(text s) -> int { return u.count(s); }"),
            ("normalize", "fn callback() { let normalize = u.normalize; }"),
            ("iter_graphemes", "fn split() { u.iter_graphemes(\"abc\"); }"),
            ("Graphemes", "type Segments = u.Graphemes;"),
        ]:
            source.write_text("use std unicode as u;\n" + body + "\n", encoding="utf-8")
            diagnostics = set()
            for stage in STAGES:
                run = subprocess.run([stage, "emit-sync", source, "-o", output],
                                     capture_output=True, text=True, timeout=30)
                assert run.returncode == 1, run
                assert f"unicode.{item} is unavailable in synchronous modules" in run.stderr, run
                diagnostics.add(run.stderr)
            assert len(diagnostics) == 1, diagnostics
        source.write_text("use std unicode;\nfn count(text s) -> int { return unicode.count(s); }\n",
                          encoding="utf-8")
        for stage in STAGES:
            subprocess.run([stage, "check", "--lib", "--fast", source], check=True, timeout=30)
    print("Checked embedded UTF-16 units, positions, unsupported operations and native type checking")


if __name__ == "__main__":
    main()
