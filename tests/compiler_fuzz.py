# SPDX-License-Identifier: GPL-3.0-only
"""Replayable frontend differential tests on small generated RustV programs."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import random
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_DRIVERS = [ROOT / "build" / f"rustv{i}" for i in range(3)]
SAMPLES = [
    'let f = | x : int | | y | x + y ; let add = f ( 3 ) ; let y = add ( 2 ) ;',
    'let x = "later" ; defer print ( x ) ; defer { let y = 1 ; }',
    "let mut x = 5 ; let y = 2 ; x += y * 3 ; print ( int_text ( x ) ) ;",
    'let mut values = [ 1 , 2 , 3 ] ; values [ 1 ] <<= 2 ; let a = values [ 0 ] ;',
    'let m = map [ "x" => 2 ] ; let v = map_get ( m , "x" ) ;',
    'let f : fn ( int ) -> int = | x | x + 1 ; let y = f ( 2 ) ;',
    'let x = some ( 3 ) ; let y = match x { some ( v ) { v } none ( ) { 0 } } ;',
    'let x : list < list < int > > = [ [ ] ] ; let a = x [ 0 ] ;',
    'let mut n = 0 ; for i in 0 .. 4 { n += i ; } print ( f"🙂{n}" ) ;',
    'let x = if true { "雪" } else { "🍵" } ; print ( x ) ;',
    'let a = try option { let x = some ( 3 ) ? ; x } ;',
    'let pair = ( 3 , "a" ) ; let ( n , name ) = pair ; print ( name ) ;',
    'let n = loop { if true { break 3 ; } } ;',
    'let x = id ( id ( some ( "🫖" ) ) ) ;',
]
POOL = sorted(set(" ".join(SAMPLES).split()) | set("match return ? / , _ => <= > : - + = let ..= 0xff | ||".split()))


DECLARATIONS = [
    "trait Read { type Item ; fn read ( self ) -> Self :: Item ; } "
    "fn read < S : Read > ( S x ) -> S :: Item { x . read ( ) }",
    "trait Source { type A : eq ; } struct Row ( ) ; impl Source for Row { type A = int ; } "
    "fn foo < T : Source < A = int > > ( T item ) { }",
    "trait To < A , B > { fn to ( self , A x ) -> B ; } "
    "struct Row ( ) ; impl To < int , int > for Row { fn to ( self , int x ) -> int { x } }",
    "trait Measure < T : integer > { fn size ( self ) -> T ; } "
    "fn count < R , U : integer > ( R row ) -> U where R : Measure < U > { row . size ( ) }",
    "struct Wrap < T > ( T value ) where T : eq ; "
    "fn same < T > ( T a , T b ) -> bool where T : eq { a == b }",
    "const N = 1 + 1 ; type Row < T > = array < T , N > ; "
    "fn first < T > ( Row < T > a ) -> T { a [ 0 ] }",
    "const N = 4 ; fn count ( ) -> int { array_len :: < _ , ( N >> 1 ) > ( array [ 3 , 5 ] ) }",
    "fn repeat ( ) -> array < array < u16 , 2 > , 3 > { array [ array [ 0u16 ; 2 ] ; 3 ] }",
]
HEADER_POOL = sorted(set(POOL) | set(" ".join(DECLARATIONS).split()))


def generate(seed, declarations=False):
    rng = random.Random(seed)
    if declarations:
        prefix = []
        tokens = rng.choice(DECLARATIONS).split()
        words = HEADER_POOL
    else:
        body = rng.choice(SAMPLES).split()
        prefix = "fn id < T > ( T x ) -> T { x } fn main ( ) {".split()
        tokens = [*prefix, *body, "}"]
        words = POOL
    edits = 0 if seed % 11 == 0 else rng.randint(1, 5)
    for _ in range(edits):
        i = rng.randrange(0 if seed % 3 == 0 else len(prefix), len(tokens))
        j = min(len(tokens), i + rng.randrange(1, 4))
        choice = rng.randrange(6)
        if choice == 0:
            del tokens[i:j]
        elif choice == 1:
            tokens[i:j] = tokens[i:j] * 2
        elif choice == 2:
            tokens[i:j] = reversed(tokens[i:j])
        elif choice == 3:
            tokens.insert(i, rng.choice(words))
        elif choice == 4:
            tokens[i] = rng.choice(words)
        else:
            tokens[i] += rng.choice(["_", "?", "0", "=", '"', ">"])
        if len(tokens) <= len(prefix):
            break
    return "// 🫖 seed " + str(seed) + "\n" + " ".join(tokens) + "\n", edits


def exercise(root, drivers, seed, declarations=False):
    text, edits = generate(seed, declarations)
    raw = text.encode()
    path = root / f"case-{seed}.rv"
    path.write_bytes(raw)
    baseline = None
    try:
        for driver in drivers:
            proc = subprocess.run([driver, "check", "--fast", "--lib", "--json", path],
                                  capture_output=True, timeout=10, env=dict(os.environ, PATH=""))
            assert proc.returncode in (0, 1) and not proc.stderr, (driver, proc)
            response = json.loads(proc.stdout)
            rows = response["diagnostics"]
            assert response["ok"] == (not rows) == (proc.returncode == 0), response
            assert len(rows) <= 64 and (edits or not rows), rows
            for row in rows:
                at = row["location"]
                assert at and 0 <= at["start"] <= at["end"] <= len(raw), row
                prefix = raw[:at["start"]].decode()
                raw[at["start"]:at["end"]].decode()
                assert at["line"] == prefix.count("\n") + 1, row
                assert at["column"] == len(prefix.rsplit("\n", 1)[-1]) + 1, row
            assert baseline is None or baseline == response, (driver, baseline, response)
            baseline = response
    except Exception as exc:
        raise AssertionError(f"{text}{exc}") from exc
    finally:
        path.unlink()
    return text if response["ok"] else None


def check_native(root, driver, seed, text):
    # Never execute a generated program. The native type checker is an
    # independent check on programs accepted by every frontend stage.
    path = root / f"accepted-{seed}.rv"
    path.write_bytes(text.encode())
    try:
        result = subprocess.run([driver, "check", "--lib", path],
                                encoding="utf-8", errors="replace", capture_output=True, timeout=60)
        if result.returncode:
            raise AssertionError(f"{text}{driver} rejected an accepted case\n{result.stderr}")
    finally:
        path.unlink()


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--declarations", action="store_true", help="mutate headers, constraints and array sizes")
    cli.add_argument("--native", action="store_true",
                     help="also type-check each distinct accepted case with the last native driver")
    cli.add_argument("--seed", type=int, default=1000)
    cli.add_argument("--cases", type=int, default=192)
    cli.add_argument("--jobs", type=int, default=3)
    cli.add_argument("drivers", type=Path, nargs="*", default=DEFAULT_DRIVERS)
    args = cli.parse_args()
    if min(args.cases, args.jobs) < 1:
        cli.error("cases and jobs must be positive")
    with TemporaryDirectory(prefix="RustV compiler cases ") as tmp, ThreadPoolExecutor(args.jobs) as pool:
        seeds = range(args.seed, args.seed + args.cases)
        root = Path(tmp)
        results = pool.map(lambda seed: exercise(root, args.drivers, seed, args.declarations), seeds)
        total = 0
        distinct = {}
        for seed, text in zip(seeds, results):
            if text is None:
                continue
            total += 1
            if args.native:
                # The seed comment is the only difference between many
                # pristine samples. Keep the first seed for reproduction.
                distinct.setdefault(text.partition("\n")[2], (seed, text))
        for seed, text in distinct.values():
            check_native(root, args.drivers[-1], seed, text)
    cases = "case" if args.cases == 1 else "cases"
    stages = "stage" if len(args.drivers) == 1 else "stages"
    print(f"{args.cases} {cases} from seed {args.seed} across {len(args.drivers)} {stages}, "
          f"{total} accepted and {args.cases - total} rejected")
    if args.native:
        print(f"Native checks passed for {len(distinct)} distinct accepted inputs")


if __name__ == "__main__":
    main()
