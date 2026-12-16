# SPDX-License-Identifier: GPL-3.0-only
"""Mutate a three-file RustV program, keeping the last valid revision."""
import random

import compiler_fuzz


# Repeated entries weight common, well-typed edits. The first choice in
# each row makes a valid starting project. Change names across imports,
# signatures, constants and default arguments as well as inside bodies.
OPTIONS = (
    ("2", "3", "4", "2 + 2", "3 - 2", "5 / 0", "false", "1 + 3", ""),
    ("int", "int", "text", "int", "int", "u32", "bool", "int", "(int, text)"),
    ("11", "11", "11", "11", '"word"', "11", "false", "none()"),
    ("cfg.SIZE", "cfg.SIZE + 1", "cfg.SIZE * 2", "cfg.SIZE", "(cfg.SIZE >> 1)", "cfg.SIZE - 2", "6", "cfg.SIZE"),
    ("0", "0", "1", "2", "3", "1 + 1", "d.N - 1", "d.N", "cfg.SIZE / 2"),
    ("sample()[LIMIT]", "sample()[0]", "array_len::<_, d.N>(sample())", "array_len(sample())",
     "d.assemble()[LIMIT]", "cfg.SIZE", "cfg.SIZE + LIMIT"),
    ("", "", "", "", "struct Holder(Row values);", "struct K(array<int, LIMIT> x);", "struct Boxed(d.Cell item);"),
    ("print(headline());", "print(headline());", 'print(f"{decoded()} {LIMIT}");',
     "let saved: fn() -> int = decoded; print(int_text(saved()));", "print(int_text(d.unrelated()));"),
    ("cfg.Index", "cfg.Index", "int", "cfg.Index", "text", "cfg.Index", "cfg.Index"),
)


def sources(values):
    base, elem, initial, count, bound, expr, structure, call, alias = values
    config = f"""module config;
pub const SIZE = {base};
pub type Index = {elem};
pub fn extra() -> int {{ 7 }}
"""
    data = f"""module data;
use local config as cfg;
pub const N = {count};
pub type Cell = {alias};
pub type Chunk = array<Cell, N>;
pub fn assemble() -> Chunk {{ array[{initial}; N] }}
pub fn unrelated() -> int {{ cfg.extra() + 18 }}
"""
    app = f"""use local data as d;
use local config as cfg;
const LIMIT = {bound};
type Row = d.Chunk;
fn sample() -> Row {{ d.assemble() }}
fn decoded() -> int {{ {expr} }}
fn indexed(int pos = LIMIT) -> int {{ sample()[pos] }}
fn headline() -> text {{ f"{{decoded()}} {{indexed()}}" }}
{structure}
fn idle() -> int {{ d.unrelated() }}
fn main() {{ {call} }}
"""
    return config, data, app


def exercise(compare, paths, seed, cases):
    first = [row[0] for row in OPTIONS]
    previous = first
    accepted = reused = 0
    for index in range(cases):
        rng = random.Random(index + seed)
        # Regularly restart mutations from a known-good program, without
        # clearing the compiler's cache or discarding the previous edit.
        candidate = first.copy() if index % 31 == 0 else previous.copy()
        if index:
            for _ in range(rng.randint(1, 3)):
                slot = rng.randrange(len(OPTIONS))
                candidate[slot] = rng.choice(OPTIONS[slot])
        try:
            valid, reply = compare(dict(zip(paths, sources(candidate), strict=True)))
        except AssertionError as exc:
            raise AssertionError(f"Reproduce with --seed {seed} --cases {index + 1}\n"
                                 f"last valid {previous}\nedit {candidate}\n{exc}") from exc
        if valid:
            previous = candidate
        elif index == 0:
            raise AssertionError(("initial project", reply))
        accepted += valid
        reused += reply["reused"] > 0
    return accepted, reused


def mutations(compare, library, main, seed, count):
    """Alternate whole programs and declarations without clearing the editor state."""
    accepted = reused = 0
    for index in range(count):
        number = seed + index // 2
        declarations = index % 2 == 1
        source, edits = compiler_fuzz.generate(number, declarations)
        try:
            valid, reply = compare({library: "fn kept() -> int { 41 }\n", main: source})
            assert edits or valid, reply
        except AssertionError as exc:
            raise AssertionError(f"Replay with --seed {seed} --mutations {index + 1}\n"
                                 f"case {number}, declarations={declarations}\n{source}\n{exc}") from exc
        accepted += valid
        reused += reply["reused"] > 0
    return accepted, reused
