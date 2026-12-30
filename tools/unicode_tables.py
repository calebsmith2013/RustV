# SPDX-License-Identifier: GPL-3.0-only
"""Regenerate RustV Unicode properties from a local copy of the Unicode Character Database.

Download https://www.unicode.org/Public/18.0.0/ucd/UCD.zip and pass its
path as the only argument to check the tables. Add --write to update them.
Normal builds embed the checked-in data and never run this generator.
"""
import argparse
import hashlib
from pathlib import Path
import struct
import zipfile

VERSION = "18.0.0"
SHA256 = "7b3e555514060b92290d154f53655c5eb0fa62b16eb04c03434ff72d1a66a0d8"
LIMIT = 0x110000
CORE = Path(__file__).resolve().parents[1] / "core"


def records(ucd, name):
    for line in ucd.read(name + ".txt").decode("utf-8").splitlines():
        body = line.partition("#")[0].strip()
        if not body:
            continue
        bounds, *fields = [s.strip() for s in body.split(";")]
        ends = bounds.split("..")
        yield range(int(ends[0], 16), int(ends[-1], 16) + 1), fields


def trie(data, size=1):
    """Index scalar bits 20..12, 11..6 and 5..0 with shared blocks.

    Directory entries are little-endian 16-bit offsets in units of 64
    bytes, so the format is identical on every target.
    """
    if len(data) != size * LIMIT:
        raise ValueError("invalid Unicode table size")
    directory = 2 * (LIMIT >> 12)
    result = bytearray((directory + 63) // 64 * 64)
    offsets = {}

    def intern(block):
        if block not in offsets:
            offsets[block] = len(result) // 64
            result.extend(block)
        return offsets[block]

    for index in range(LIMIT >> 12):
        start = index * size * 4096
        pages = [intern(data[i:i + 64 * size])
                 for i in range(start, start + size * 4096, size * 64)]
        branch = intern(struct.pack("<64H", *pages))
        struct.pack_into("<H", result, index * 2, branch)
    return result


def identifiers(ucd):
    # Pack four scalars per byte and share identical pages of 256 scalars.
    # A little-endian word per page gives its absolute offset in 64-byte units.
    masks = {"XID_Start": 2, "XID_Continue": 1}
    data = bytearray(LIMIT // 4)
    for points, fields in records(ucd, "DerivedCoreProperties"):
        if mask := masks.get(fields[0]):
            for cp in points:
                data[cp >> 2] |= mask << (2 * (cp & 3))
    result = bytearray((LIMIT // 256) * 2)
    offsets = {}
    for index in range(LIMIT // 256):
        page = bytes(data[index * 64:(index + 1) * 64])
        if page not in offsets:
            offsets[page] = len(result) // 64
            result.extend(page)
        struct.pack_into("<H", result, index * 2, offsets[page])
    return result


def graphemes(ucd):
    # Low four bits give Grapheme_Cluster_Break. Bits 4..5 give
    # Indic_Conjunct_Break, and bit 6 marks Extended_Pictographic.
    kinds = ("Other", "CR", "LF", "Control", "Extend", "ZWJ", "SpacingMark",
             "Prepend", "Regional_Indicator", "L", "V", "T", "LV", "LVT")
    data = bytearray(LIMIT)
    for points, (name,) in records(ucd, "auxiliary/GraphemeBreakProperty"):
        data[points.start:points.stop] = bytes([kinds.index(name)]) * len(points)
    for points, fields in records(ucd, "DerivedCoreProperties"):
        if fields[0] == "InCB":
            value = ("None", "Consonant", "Extend", "Linker").index(fields[1])
            for cp in points:
                data[cp] |= value << 4
    for points, (name,) in records(ucd, "emoji/emoji-data"):
        if name == "Extended_Pictographic":
            for cp in points:
                data[cp] |= 64
    return trie(bytes(data))


def words(ucd):
    # The first byte holds Word_Break and two flags. The second byte
    # holds Sentence_Break. Both APIs filter on Alphabetic or Number.
    word = ("Other", "CR", "LF", "Newline", "Extend", "Format", "ZWJ",
            "WSegSpace", "ALetter", "Hebrew_Letter", "Numeric", "Katakana",
            "ExtendNumLet", "Single_Quote", "Double_Quote", "MidNumLet",
            "MidLetter", "MidNum", "Regional_Indicator")
    sentence = ("Other", "CR", "LF", "Sep", "Extend", "Format", "Sp", "Lower",
                "Upper", "OLetter", "Numeric", "ATerm", "STerm", "Close", "SContinue")
    data = bytearray(2 * LIMIT)
    for index, (label, names) in enumerate((("Word", word), ("Sentence", sentence))):
        for points, (name,) in records(ucd, f"auxiliary/{label}BreakProperty"):
            for cp in points:
                data[cp * 2 + index] = names.index(name)
    for points, fields in records(ucd, "DerivedCoreProperties"):
        if fields[0] == "Alphabetic":
            for cp in points:
                data[cp * 2] |= 32
    for points, (kind,) in records(ucd, "extracted/DerivedGeneralCategory"):
        if kind.startswith("N"):
            for cp in points:
                data[cp * 2] |= 32
    for points, (kind,) in records(ucd, "emoji/emoji-data"):
        if kind == "Extended_Pictographic":
            for cp in points:
                data[cp * 2] |= 64
    return trie(bytes(data), 2)


def widths(ucd):
    # East Asian Width supplies the full-width forms and the ambiguous
    # characters. The SDK also treats ambiguous line breaks as wide in
    # CJK text, excluding letters and modifier symbols.
    wide = set()
    ambiguous = {0x387}
    for points, (kind,) in records(ucd, "EastAsianWidth"):
        if kind in ("F", "W"):
            wide.update(points)
        elif kind == "A":
            ambiguous.update(points)
    for points, (kind,) in records(ucd, "LineBreak"):
        if kind == "AI":
            ambiguous.update(points)
    for points, fields in records(ucd, "UnicodeData"):
        parts = fields[4].split()
        if len(parts) == 2 and parts[1] == "0338" and int(parts[0], 16) in ambiguous:
            ambiguous.add(points.start)
    marks = set()
    for points, (kind,) in records(ucd, "extracted/DerivedGeneralCategory"):
        if kind.startswith("L") or kind == "Sk":
            ambiguous.difference_update(points)
        if kind.startswith("M"):
            marks.update(points)

    # Zero-width selectors, combining marks, non-leading Hangul jamo and
    # prepended controls. Some visible fillers and Khmer symbols have
    # explicit widths in the RustV column model.
    zero = {0x605, 0x70f, 0x890, 0x891, 0x8e2, 0xa8fa}
    ignorable = set()
    for points, fields in records(ucd, "DerivedCoreProperties"):
        if fields[0] in ("Default_Ignorable_Code_Point", "Grapheme_Extend"):
            zero.update(points)
        if fields[0] == "Default_Ignorable_Code_Point":
            ignorable.update(points)
    for points, (kind,) in records(ucd, "HangulSyllableType"):
        if kind in ("V", "T"):
            zero.update(points)
    prepend = set()
    for points, (kind,) in records(ucd, "auxiliary/GraphemeBreakProperty"):
        if kind == "Prepend":
            prepend.update(points)
    for points, (kind,) in records(ucd, "PropList"):
        if kind == "Prepended_Concatenation_Mark":
            prepend.difference_update(points)
    zero.update(prepend)
    data = bytearray([5, 0]) * LIMIT
    for cp in ambiguous:
        data[cp * 2] = 9
    for cp in wide:
        data[cp * 2] = 10
    for cp in zero:
        data[cp * 2] = 0
    for cp in (0x2d7f, 0xff9e, 0xff9f):
        data[cp * 2] = 5
    for cp in (0x115f, 0x17a4):
        data[cp * 2] = 10
    data[0x17d8 * 2] = 15

    # Additional context inside a cluster can change the scalar width.
    for points, (kind,) in records(ucd, "emoji/emoji-data"):
        if kind in ("Emoji_Presentation", "Emoji_Modifier_Base"):
            for cp in points:
                data[cp * 2] |= 16 if kind == "Emoji_Presentation" else 32
    for line in ucd.read("emoji/emoji-variation-sequences.txt").decode("utf-8").splitlines():
        row = line.partition("#")[0].strip()
        if row:
            cp, selector = (int(item, 16) for item in row.split(";")[0].split())
            if selector == 0xfe0f:
                data[2 * cp] |= 64
            elif data[2 * cp] & 16 and not 0x1f200 <= cp <= 0x1f2ff:
                data[2 * cp] |= 128
    for cp in ignorable & marks:
        data[cp * 2 + 1] = 1
    for points, (kind,) in records(ucd, "extracted/DerivedCombiningClass"):
        if int(kind) > 1:
            for cp in points:
                data[cp * 2 + 1] |= 2
    return trie(bytes(data), 2)


def casing(ucd):
    # Properties used by default case conversion and identifier splitting.
    flags = {"Alphabetic": 1, "Lowercase": 2, "Uppercase": 4, "Cased": 8, "Case_Ignorable": 16}
    data = bytearray(2 * LIMIT)
    for points, fields in records(ucd, "DerivedCoreProperties"):
        if mask := flags.get(fields[0]):
            for cp in points:
                data[cp * 2] |= mask
    for points, (kind,) in records(ucd, "extracted/DerivedGeneralCategory"):
        if kind.startswith("N"):
            for cp in points:
                data[cp * 2] |= 1

    # Default full case mapping is independent of locale. SpecialCasing
    # overrides the simple mappings and supplies multi-scalar expansions.
    mapping = {}
    for points, fields in records(ucd, "UnicodeData"):
        cp = points.start
        if fields[11] or fields[12]:
            mapping[cp] = [(int(v, 16),) if v else (cp,) for v in (fields[12], fields[11])]
    for points, fields in records(ucd, "SpecialCasing"):
        if fields[3]:
            # Context-sensitive final sigma is handled while walking the text.
            if fields[3].split()[0] not in {"Final_Sigma", "tr", "az", "lt"}:
                raise ValueError(f"unknown case mapping condition {fields[3]}")
            continue
        mapping[points.start] = [tuple(int(v, 16) for v in item.split()) for item in (fields[0], fields[2])]

    # Share the same translations across whole ranges. Each mapping
    # has three 21-bit deltas for each direction. Mark an unused position
    # outside that range. Index zero means no mapping in either direction.
    slots = {}
    for cp, pair in sorted(mapping.items()):
        if pair == [(cp,), (cp,)]:
            continue
        entry = bytearray()
        for chars, limit in zip(pair, (2, 3)):
            if not 1 <= len(chars) <= limit:
                raise ValueError("invalid case mapping length")
            for ch in chars:
                entry.extend(((ch - cp) & 0x1fffff).to_bytes(3, "little"))
            entry.extend(b"\xff" * (3 * (3 - len(chars))))
        slot = slots.setdefault(bytes(entry), len(slots) + 1)
        struct.pack_into("<H", data, cp * 2, (slot << 5) | data[cp * 2])
    table = trie(bytes(data), 2)
    # The first unused bytes after the block directory point to the pool.
    struct.pack_into("<I", table, 2 * (LIMIT >> 12), len(table))
    for item in slots:
        table.extend(item)
    return table


def normalization(ucd):
    # Four bytes per scalar before compression. Store combining class,
    # quick-check bits (No in low nibble and Maybe in high nibble) and a
    # little-endian index into the variable-length mapping records.
    props = bytearray(4 * LIMIT)
    excluded = set()
    checks = ("NFC_QC", "NFD_QC", "NFKC_QC", "NFKD_QC")
    for points, fields in records(ucd, "DerivedNormalizationProps"):
        if fields[0] == "Full_Composition_Exclusion":
            excluded.update(points)
        elif fields[0] in checks:
            bit = checks.index(fields[0])
            flag = 1 << (bit + {"N": 0, "M": 4}[fields[1]])
            for cp in points:
                props[4 * cp + 1] |= flag
    mapping = {}
    pairs = {}
    for points, fields in records(ucd, "UnicodeData"):
        cp = points.start
        props[4 * cp] = int(fields[2])
        parts = fields[4].split()
        if not parts:
            continue
        compatibility = parts[0].startswith("<")
        if compatibility:
            parts.pop(0)
        codes = [int(p, 16) for p in parts]
        mapping[cp] = (compatibility, codes)
        if not compatibility and len(codes) == 2 and cp not in excluded:
            first, second = codes
            pairs.setdefault(first, []).append((second, cp))

    # Keep direct decompositions. RustV recursively expands them and
    # computes Hangul syllables arithmetically. Store each starter's
    # composition pairs in order of their second scalar.
    pool = bytearray([0, 0])
    for cp in sorted(mapping.keys() | pairs.keys()):
        struct.pack_into("<H", props, 4 * cp + 2, len(pool))
        compatibility, codes = mapping.get(cp, (False, []))
        followers = sorted(pairs.get(cp, ()))
        pool.extend((len(codes) | (128 if compatibility else 0), len(followers)))
        for code in codes:
            pool.extend(code.to_bytes(3, "little"))
        for second, result in followers:
            pool.extend(second.to_bytes(3, "little"))
            pool.extend(result.to_bytes(3, "little"))
    return trie(bytes(props), 4), pool


def tables(ucd):
    yield "graphemes", graphemes(ucd)
    yield "identifiers", identifiers(ucd)
    yield "words", words(ucd)
    yield "widths", widths(ucd)
    yield "case", casing(ucd)
    forms, mappings = normalization(ucd)
    yield "forms", forms
    yield "mappings", mappings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ucd", type=Path)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    if hashlib.sha256(args.ucd.read_bytes()).hexdigest() != SHA256:
        parser.error(f"expected Unicode {VERSION} UCD.zip (SHA-256 {SHA256})")
    with zipfile.ZipFile(args.ucd) as ucd:
        for name, table in tables(ucd):
            folder = "text" if name == "case" else "unicode"
            output = CORE / folder / f"unicode_{name}.bin"
            if args.write:
                output.write_bytes(table)
            elif not output.is_file() or output.read_bytes() != table:
                parser.error(f"outdated {output.name}")
            print(f"Unicode {VERSION} {name} ({len(table)} bytes)")


if __name__ == "__main__":
    main()
