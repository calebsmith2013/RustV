# SPDX-License-Identifier: GPL-3.0-only
"""Compare diff.merge and diff.merge_labeled with GNU diff3 on every compiler stage.

diff3 builds its three-way chunks from `diff --horizon-lines=100 MINE OLDER`
and `diff --horizon-lines=100 YOURS OLDER`. When every line within a file is
distinct, those two-way alignments are forced, so the merges must agree byte
for byte. Inputs with repeated lines are compared whenever GNU diff reports
the same two-way changes as std diff; the others are counted and skipped.
"""
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
import tempfile

from module_examples import STAGES, SUFFIX

CLIENT = r'''
use std diff;
use std encoding;
use std io;

fn changes(list<text> a, list<text> b) -> text {
    let mut parts = list<text>();
    for e in diff.edits(a, b) {
        if e.tag != "equal" { push(parts, f"{e.old_start},{e.old_end},{e.new_start},{e.new_end}"); }
    }
    text_join(parts, ";")
}

fn row(text base, text ours, text theirs) -> result<text> {
    let b = diff.split(base);
    let o = diff.split(ours);
    let t = diff.split(theirs);
    let chunks = diff.three_way(b, o, t);
    let tags = text_join([for c in chunks { c.tag }], ",");
    let plain = diff.merge_labeled(base, ours, theirs, "ours", "base", "theirs", false);
    let full = diff.merge_labeled(base, ours, theirs, "ours", "base", "theirs", true);
    let short = diff.merge(base, ours, theirs);
    let mut resolved = list<text>();
    for favor in ["ours", "theirs", "union"] {
        push(resolved, encoding.hex(encoding.bytes(text_join(diff.resolve(b, o, t, favor)?, ""))));
    }
    let clean = match diff.resolve(b, o, t, "none") { ok(lines) { encoding.hex(encoding.bytes(text_join(lines, ""))) } err(reason) { reason } };
    ok(text_join([tags, f"{plain.conflicts} {full.conflicts} {diff.conflicts(chunks)}",
        encoding.hex(encoding.bytes(plain.merged)), encoding.hex(encoding.bytes(full.merged)),
        f"{short == plain}", text_join(resolved, " "), clean, changes(b, o), changes(b, t)], "|"))
}

fn main() -> result<unit> {
    loop {
        let some(line) = io.read_line()? else { break; };
        let fields = text_split(line, " ");
        let mut parts = list<text>();
        for k in 0..3 { push(parts, encoding.text(encoding.unhex(fields[k])?)?); }
        print(row(parts[0], parts[1], parts[2])?);
    }
    ok(())
}
'''


def unique_case(rng, counter):
    """Edit distinct base lines; new lines are fresh, sometimes shared by both sides."""
    base = [f"b{i}\n" for i in range(rng.randrange(0, 14))]

    def fresh():
        counter[0] += 1
        return f"n{counter[0]}\n"

    shared = {}

    def edit(side):
        out = []
        for i in range(len(base) + 1):
            roll = rng.random()
            if roll < 0.12:
                if i not in shared or rng.random() < 0.5:
                    shared[i] = [fresh() for _ in range(rng.randrange(1, 3))]
                out += shared[i]
            if i < len(base) and rng.random() > 0.15:
                out.append(base[i])
        return out

    return base, edit(0), edit(1)


def repeated_case(rng):
    alphabet = [f"{c}\n" for c in "abcd"]
    base = [rng.choice(alphabet) for _ in range(rng.randrange(0, 12))]

    def mutate():
        out = list(base)
        for _ in range(rng.randrange(0, 4)):
            at = rng.randrange(len(out) + 1)
            kind = rng.randrange(3)
            if kind == 0:
                out.insert(at, rng.choice(alphabet + ["x\n", "y\n"]))
            elif out and at < len(out):
                if kind == 1:
                    del out[at]
                else:
                    out[at] = rng.choice(alphabet + ["z\n"])
        return out

    ours = mutate()
    theirs = mutate() if rng.random() < 0.8 else list(ours)
    return base, ours, theirs


def gnu_changes(folder, other, older):
    """GNU diff of OTHER against OLDER, as diff3 runs it, in std diff coordinates."""
    (folder / "x").write_text("".join(other))
    (folder / "y").write_text("".join(older))
    out = subprocess.run(["diff", "--horizon-lines=100", "--", folder / "x", folder / "y"],
                         capture_output=True, text=True).stdout
    found = []
    for line in out.splitlines():
        m = re.fullmatch(r"(\d+)(?:,(\d+))?([acd])(\d+)(?:,(\d+))?", line)
        if not m:
            continue
        l1, l2, kind, r1, r2 = m.groups()
        l1, r1 = int(l1), int(r1)
        l2 = int(l2) if l2 else l1
        r2 = int(r2) if r2 else r1
        # Swap the sides: GNU compared OTHER with OLDER, std diff compares base with the other.
        other_range = (l1, l1) if kind == "a" else (l1 - 1, l2)
        older_range = (r1, r1) if kind == "d" else (r1 - 1, r2)
        found.append(f"{older_range[0]},{older_range[1]},{other_range[0]},{other_range[1]}")
    return ";".join(found)


def diff3(folder, base, ours, theirs, mode):
    for name, lines in (("ours", ours), ("base", base), ("theirs", theirs)):
        (folder / name).write_text("".join(lines))
    result = subprocess.run(["diff3", "-m", mode, "-L", "ours", "-L", "base", "-L", "theirs",
                             folder / "ours", folder / "base", folder / "theirs"], capture_output=True)
    assert result.returncode in (0, 1), result
    return result.stdout.decode(), result.returncode


def sections(merged):
    """Split a merge into resolved text, then (ours, theirs) conflict pairs."""
    out, side, ours, theirs = [], None, [], []
    for line in merged.splitlines(keepends=True):
        if line.startswith("<<<<<<< "):
            side, ours, theirs = "ours", [], []
        elif line == "=======\n" and side:
            side = "theirs"
        elif line.startswith(">>>>>>> ") and side:
            out.append((ours, theirs))
            side = None
        elif side == "ours":
            ours.append(line)
        elif side == "theirs":
            theirs.append(line)
        else:
            out.append(line)
    return out


def resolve(merged, favor):
    lines = []
    for item in sections(merged):
        if isinstance(item, tuple):
            lines += item[0] if favor == "ours" else item[1] if favor == "theirs" else item[0] + item[1]
        else:
            lines.append(item)
    return "".join(lines)


def test(folder):
    if not shutil.which("diff3"):
        print("GNU diff3 is not installed; skipping")
        return
    rng = random.Random(0x3D1FF)
    counter = [0]
    cases = [unique_case(rng, counter) for _ in range(700)] + [repeated_case(rng) for _ in range(700)]
    source = folder / "merge3.rv"
    program = folder / ("merge3" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    rows = "".join(" ".join("".join(part).encode().hex() for part in case) + "\n" for case in cases)
    expected = []
    for base, ours, theirs in cases:
        plain, status = diff3(folder, base, ours, theirs, "-E")
        full, _ = diff3(folder, base, ours, theirs, "-A")
        expected.append((plain, status, full, gnu_changes(folder, ours, base), gnu_changes(folder, theirs, base)))
    for driver in STAGES:
        subprocess.run([driver, "build", source, "-o", program], check=True, timeout=300)
        output = subprocess.check_output([program], input=rows, encoding="utf-8", timeout=300).splitlines()
        assert len(output) == len(cases), (driver.name, len(output))
        exact = shown = skipped = conflicts = 0
        for k, ((base, ours, theirs), (plain, status, full, gnu_ours, gnu_theirs), line) in enumerate(zip(cases, expected, output)):
            tags, counts, merged, with_base, short, resolved, clean, ours_changes, theirs_changes = line.split("|")
            got_plain = bytes.fromhex(merged).decode()
            got_full = bytes.fromhex(with_base).decode()
            plain_count, full_count, chunk_count = map(int, counts.split())
            assert plain_count == full_count == chunk_count, (driver.name, k, counts)
            assert short == "true", (driver.name, k)
            assert got_plain.count("<<<<<<< ours\n") == plain_count, (driver.name, k)
            for favor, value in zip(("ours", "theirs", "union"), resolved.split(" ")):
                assert bytes.fromhex(value).decode() == resolve(got_plain, favor), (driver.name, k, favor)
            if plain_count:
                assert clean == ("1 conflict" if plain_count == 1 else f"{plain_count} conflicts"), (driver.name, k, clean)
            else:
                assert bytes.fromhex(clean).decode() == got_plain, (driver.name, k)
            if k < 700:
                assert (ours_changes, theirs_changes) == (gnu_ours, gnu_theirs), (driver.name, k)
            elif (ours_changes, theirs_changes) != (gnu_ours, gnu_theirs):
                skipped += 1
                continue
            assert got_plain == plain, (driver.name, k, base, ours, theirs, got_plain, plain)
            assert (plain_count > 0) == (status == 1), (driver.name, k, status)
            exact += 1
            conflicts += plain_count > 0
            # diff3 -A also brackets identical changes, which merge_labeled merges.
            if "both" not in tags.split(","):
                assert got_full == full, (driver.name, k, base, ours, theirs, got_full, full)
                shown += 1
        print(driver.name, exact, "merges matched diff3 -m -E,", shown, "matched diff3 -m -A,",
              conflicts, "with conflicts;", skipped, "repeated-line inputs had different two-way alignments")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
