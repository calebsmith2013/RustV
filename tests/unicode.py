# SPDX-License-Identifier: GPL-3.0-only
"""Check Unicode normalization against another implementation, including combining order."""
from itertools import product
from pathlib import Path
import tempfile
import unicodedata

from library_reference import run_reference
from module_examples import ROOT, STAGES, run


with tempfile.TemporaryDirectory(prefix="RustV Unicode ") as tmp:
    work = Path(tmp)
    for driver in STAGES:
        assert run(work, ROOT / "tests/unicode.rv", driver) == "é 5 9\n"
    run_reference(STAGES[-1], work, "unicode", {
        "Compare different spellings": "same name\nCafé 4\nfile 1\n",
        "Walk visible characters": "0 é\n1 👍🏽\n2 🇮🇪\n🇮🇪👍🏽é\n",
        "Convert positions and edit a range": "byte 9 cluster 2\n👍🏽\nA-B\n",
        "Locate words and sentences": "0 Don't\n6 stop\n12 Go\nDon't stop. | Go!\n",
        "Fit text into columns": "columns 4\nambiguous 1 2\n茶\n茶屋…\n|   茶|\n茶屋 / menu\n",
    })

    # Combine stable characters, Hangul jamo and non-starters with unequal
    # combining classes. Avoid an implicit dependency on the host locale.
    pieces = ["A", "o", "Ё", "\u0301", "\u030a", "\u0327", "Ａ", "①", "ﬁ", "ᄀ", "ᅡ", "ᆨ"]
    literals = ", ".join(f'"{p}"' for p in pieces)
    source = work / "forms.rv"
    source.write_text("""use std unicode as u;
fn main() -> result<unit> {
    let pieces = [PIECES];
    for a in pieces {
        for b in pieces {
            for c in pieces {
                let input = f"{a}{b}{c}";
                for form in ["NFC", "NFD", "NFKC", "NFKD"] {
                    let normal = u.normalize(input, form)?;
                    if !u.is_normalized(normal, form)? || u.is_normalized(input, form)? != (normal == input) {
                        return err("normalization state");
                    }
                    print(normal);
                }
            }
        }
    }
    ok(())
}
""".replace("PIECES", literals), encoding="utf-8")
    expected = [unicodedata.normalize(form, "".join(chars))
                for chars in product(pieces, repeat=3)
                for form in ("NFC", "NFD", "NFKC", "NFKD")]
    assert run(work, source).splitlines() == expected
print("6,912 normalization comparisons, grapheme boundaries, column widths and Unicode examples passed")
