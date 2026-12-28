# SPDX-License-Identifier: GPL-3.0-only
"""Replayable frontend differential tests on small generated RustV programs."""
import argparse
from collections import deque
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import random
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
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


RECORD_IMPORTS = "use std csv;\nuse std json;\n"
# Each replacement leaves the other fields well formed. Check that all
# drivers reject this input for the intended reason, even if they agree.
BAD_FIELDS = [
    ('alias("label") int value', "duplicate input name"),
    ('alias("value") int value', "duplicate input name"),
    ('alias("雪") alias("雪") int value', "duplicate input name"),
    ('alias("") int value', "nonempty string literal"),
    ("alias(true) int value", "nonempty string literal"),
    ("default() int value", "needs a constant"),
    ("default(3) default(4) int value", "duplicate default"),
    ("default(f()) int value", "needs a constant default"),
    ("default(3) bool value", "expected `bool`"),
    ("default(false) option<text> value", "expected `text`"),
]


def generate_record(seed):
    rng = random.Random(seed)
    kind = rng.choice(["csv", "json", "json sparse"])
    strict = rng.choice(["", " strict"])
    generic, extra = rng.choice([("", []), ("<T>", ["T data"]),
                                 ("<T: json, U>", ["T data", "U tag"])])
    names = rng.sample(["raw", "雪", "π,old", 'a\\"b', "🫖", "x" * 128], rng.randrange(4))
    aliases = "".join(f'alias("{name}") ' for name in names)
    number = rng.choice(["0", "0xff", "1 << 3", "1_024", "18446744073709551615"])
    label = rng.choice(['""', '"🌿"', r'"A\nB"', r'"a\"b"'])
    flag = rng.choice(["false", "true", "1 < 2"])
    value = f"{aliases}default({number}) int value"
    error = None
    if seed % 11:
        value, error = rng.choice(BAD_FIELDS)
    fields = [value, f"default({label}) option<text> label", f"default({flag}) bool ready", *extra]
    rng.shuffle(fields)
    body = f"{kind}{strict} struct Entry{generic}(\n    " + ",\n    ".join(fields) + "\n);\n"
    return f"// 🫖 seed {seed}\n{RECORD_IMPORTS}{body}", error


# The expected counts describe the public signatures independently of
# the compiler's generated signature table. Each type below is one slot,
# including commas inside callbacks, arrays, tuples and nested applications.
ARGUMENT_TYPES = [
    "int", "text", "list<list<bool>>", "(text, int)", "map<int, list<(int, text)>>",
    "fn(int, int) -> bool", "array<u8, 4>", "option<result<int, text>>",
]
ARGUMENT_CALLS = [
    ("", "some", 1), ("", "none", 1), ("", "ok", 1), ("", "err", 1),
    ("csv", "encode", 1), ("csv", "decode_with", 1),
    ("json", "decode", 1), ("json", "decode_at", 1), ("json", "decode_bytes", 1),
    ("json", "decode_lines", 1), ("json", "from_value", 1), ("json", "next_record", 1),
    ("json", "read_zstd", 1), ("json", "store_zstd", 1), ("json", "encode_record", 1),
    ("http", "read_json", 1), ("seq", "map", 2), ("seq", "try_map", 3),
]
ARGUMENT_CONTROLS = [
    ("", "some::<list<int>>([1, 2])"), ("", "none::<(text, int)>()"),
    ("", "err::<list<int>>(\"bad\")"), ("", "ok::<int, text>(1)"),
    ("json", 'decode::<list<(text, int)>>("[]")'), ("json", "decode::<map<int, text>>"),
    ("json", 'decode_bytes::<list<list<int>>>(b"[]")'),
    ("seq", "map::<int, int>([1, 2], |x| x + 1)"),
]


def typed_arguments(rng):
    """A well-typed constructor with nested commas and closing brackets."""
    # Direct fn parameters are borrowed callbacks. Contain a function
    # value in a tuple so both parameters are ordinary storable values.
    types = [f"({kind}, bool)" if kind.startswith("fn(") else kind for kind in ARGUMENT_TYPES]
    first, second = rng.choices(types, k=2)
    for _ in range(rng.randrange(3)):
        first = rng.choice([f"option<{first}>", f"list<{first}>", f"({first}, {second})",
                            f"array<{first}, {rng.choice([1, 2, 4, 16])}>"])
    constructor = rng.choice(["some", "none", "ok", "err"])
    if constructor in ("some", "none"):
        args = first
        value = "primary" if constructor == "some" else ""
        out = f"option<{first}>"
    else:
        args = f"{first}, {second}"
        value = "primary" if constructor == "ok" else "secondary"
        out = f"result<{args}>"
    comma = rng.choice(["", ","])
    params = f"{first} primary, {second} secondary"
    return params, f"let typed: {out} = {constructor}::<{args}{comma}>({value});"


def generate_arguments(seed):
    rng = random.Random(seed)
    error = None
    if seed % 11 == 0:
        module, expression = rng.choice(ARGUMENT_CONTROLS)
    else:
        module, name, count = rng.choice(ARGUMENT_CALLS)
        result = name in {"ok", "err"}
        sizes = [0, 1, 2, 3, 4, 7, 8, 15, 16, 31, 32, 63, 64, 65, 128]
        actual = rng.choice([n for n in sizes if n != count and not (result and n == 2)])
        arguments = ", ".join(rng.choices(ARGUMENT_TYPES, k=actual))
        if actual and rng.choice([True, False]):
            arguments += ","
        expression = f"{name}::<{arguments}>"
        if not module or rng.choice([True, False]):
            expression += "()"
        if not actual:
            error = "expected at least one type argument"
        elif result:
            error = f"{name} expects 1 or 2 type arguments, got {actual}"
        else:
            if not module:
                label = name
            elif module == "csv":
                label = "typed CSV"
            elif module == "http" or name in {"decode", "decode_at", "decode_bytes",
                                               "decode_lines", "from_value", "next_record"}:
                label = "JSON decoding"
            else:
                label = f"{module}.{name}"
            suffix = "" if count == 1 else "s"
            error = f"{label} expects {count} type argument{suffix}, got {actual}"
    header = ""
    if module:
        alias = rng.choice([module, "api"])
        rename = "" if alias == module else " as api"
        header = f"use std {module}{rename};\n"
        expression = f"{alias}.{expression}"
    # Preserve every original arity error and the valid control preceding
    # the generated binding. Vary the argument shapes only on valid inputs.
    if error is None:
        params, binding = typed_arguments(rng)
        return (f'// 🫖 seed {seed}\n{header}fn sample({params}) {{ let word = "雪"; '
                f'let item = {expression}; {binding} }}\n'), error
    return f'// 🫖 seed {seed}\n{header}fn sample() {{ let word = "雪"; let item = {expression}; }}\n', error


def generate_float(seed):
    """Keep a valid control every eleven seeds, including rounding ties."""
    rng = random.Random(seed)
    wide = rng.choice([False, True])
    kind = "f64" if wide else "f32"
    suffix = kind if wide else rng.choice(["", "f32"])
    sign = rng.choice(["", "-"])
    edits = 0 if seed % 11 == 0 else rng.randrange(5)
    samples = ["0.0", "0e-999", "1e-4", "1e-5", "1e15", "1e16", "1_2.5_0E-1",
               "1.000000059604644775390625", "1.000000059604644775390626"]
    if wide:
        samples.extend(["5e-324", "2.4703282292062327e-324", "1.7976931348623157e308",
                        "1.00000000000000011102230246251565404236316680908203125"])
    else:
        samples.extend(["1e-45", "1.17549435e-38", "3.4028234663852886e38"])
    if not edits and rng.choice([False, True]):
        number = rng.choice(samples)
    else:
        # Fewer than ten integral digits and a bounded exponent guarantee
        # a finite value before mutation. Keep long tails for sticky bits.
        exponent = rng.randint(-330, 298) if wide else rng.randint(-50, 28)
        places = rng.choice([1, 2, 4, 7, 9, 17, 25, 50, 100, 800])
        fraction = "".join(rng.choices("0123456789", k=places))
        number = f"{rng.randrange(1_000_000_000)}.{fraction}{rng.choice('eE')}{exponent:+d}"
    token = number + suffix
    for _ in range(edits):
        at = rng.randrange(len(token) + 1)
        fragment = rng.choice(["", "_", "__", ".", "e", "E-", "e+9999999", "f64", "f32",
                               "0", "9", "00", "1", "f", "0x", "0b", "i64", "π", "９"])
        token = token[:at] + fragment + token[at + rng.randrange(3):]
    return f"// 🫖 seed {seed}\nfn sample() -> {kind} {{ {sign}{token} }}\n", edits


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


# Check ordinary client code alongside two source units of the same module.
# Its constructor and method can use the field that is hidden from clients.
def field_modules(root):
    types = root / "records.rv"
    methods = root / "methods.rv"
    types.write_text("""module market;
pub struct Quote<T>(private T price, int units);
pub struct Open<T>(T price, int units);
pub fn quote<T>(T value, int units) -> Quote<T> { Quote(value, units) }
""", encoding="utf-8")
    methods.write_text("""module market;
impl<T> Quote<T> {
    pub fn read(self) -> T { self.price }
    pub fn change(self, T p) -> Quote<T> { Quote::{ price: p, ..self } }
}
""", encoding="utf-8")
    return (types, methods)


def generate_constructors(seed):
    rng = random.Random(seed)
    ty, item = rng.choice([
        ("int", str(rng.getrandbits(64))), ("bool", "false"), ("text", '"月 🐛"'),
        ("list<int>", "[1,2,3]"), ("option<list<int>>", "some([1,2])"),
        ("(text,int)", '("🌊",42)'),
    ])
    explicit = f"::<{ty}>" if rng.getrandbits(1) else ""
    count = rng.choice([0, 1, 65536, 2**64 - 1])
    head = (f"// constructor seed {seed}\n"
            "enum Entry<T> { One(T), Pair(T,T), Clear, Named { T value, int count }, "
            "Names { int title, int table } }\n"
            f"fn sample(Entry<{ty}> x) {{ let mark = \"雪 🌱\"; ")
    start = f"let y: Entry<{ty}> = "
    ctor = f"Entry{explicit}::"
    owner = f"@Entry@{explicit}::"
    # The marker indicates the whole erroneous token, including the owner
    # of a constructor that is missing its payload. Keep two similarly
    # spelled fields to distinguish a tie from an already supplied name.
    cases = [
        (start + ctor + "Clear;", "", ""),
        (start + ctor + f"One({item});", "", ""),
        (start + ctor + f"Pair({item},{item},);", "", ""),
        (start + ctor + f"Named::{{count:{count},value:{item}}};", "", ""),
        (start + ctor + "Names::{title:2,table:1};", "", ""),
        ("if let Entry::Named::{value: v,..} = x {}", "", ""),
        ("if let Entry::Names::{title, table} = x {}", "", ""),
        ("if let Entry::Pair(_,_) = x {}", "", ""),
        ("if let Entry::One(_) | Entry::Clear = x {}", "", ""),
        (start + ctor + "@Clear@();", "Entry::Clear has no payload", ""),
        (start + owner + "Clear::{};", "Entry::Clear has no payload", ""),
        (start + ctor + "@One@();", "Entry::One expects 1 argument, got 0", ""),
        (start + ctor + f"@One@({item},{item});", "Entry::One expects 1 argument, got 2", ""),
        (start + ctor + f"@Pair@({item});", "Entry::Pair expects 2 arguments, got 1", ""),
        (start + owner + "Pair;", "Entry::Pair expects 2 arguments in parentheses", ""),
        (start + ctor + "@Named@(1,2);", "Entry::Named expects named fields", ""),
        (start + owner + "Named::{};", "missing field count in Entry::Named", ""),
        (start + owner + f"Named::{{count:{count}}};", "missing field value in Entry::Named", ""),
        (start + ctor + "Named::{@zebra@:1,apple:2};", "unknown field zebra in Entry::Named", ""),
        (start + ctor + f"Named::{{@vaule@:{item},count:{count}}};",
         "unknown field vaule in Entry::Named", "value"),
        (start + ctor + "Names::{@tible@:1};", "unknown field tible in Entry::Names", ""),
        (start + ctor + "Names::{@tible@:1,title:3};", "unknown field tible in Entry::Names", "table"),
        (start + ctor + "Names::{title:1,@title@:2};", "duplicate field title", ""),
        ("if let @Entry@::Clear(_) = x {}", "Entry::Clear has no payload", ""),
        ("if let @Entry@::One::{value} = x {}", "Entry::One expects 1 argument in parentheses", ""),
        ("if let @Entry@::Pair(_,_,_) = x {}", "Entry::Pair expects 2 arguments, got 3", ""),
        ("if let @Entry@::Named::{value} = x {}", "missing field count in Entry::Named", ""),
        ("if let Entry::Named::{@coun@,..} = x {}", "unknown field coun in Entry::Named", "count"),
        ("if let Entry::Names::{table,@tible@,..} = x {}", "unknown field tible in Entry::Names", "title"),
        ("if let Entry::Names::{table,title,@tible@} = x {}", "unknown field tible in Entry::Names", ""),
    ]
    # A guarded arm can fail, even if the guard happens to be literal true.
    variants = ["One(_)", "Pair(_,_)", "Clear", "Named::{..}", "Names::{..}"]
    rng.shuffle(variants)
    name = variants[0].split("(")[0].split(":")[0]
    arms = " ".join(f"Entry::{v} {{}}" for v in variants[1:])
    guard = f"Entry::{variants[0]} if true {{}}"
    message = f"match needs an unconditional arm for Entry::{name} or a final _ arm"
    cases.extend([
        (f"match x {{ {arms} Entry::{variants[0]} {{}} }}", "", ""),
        (f"match x {{ {arms} {guard} _ {{}} }}", "", ""),
        (f"@match@ x {{ {arms} }}", message, ""),
        (f"@match@ x {{ {guard} {arms} }}", message, ""),
    ])
    source, message, hint = cases[seed % len(cases)]
    return marked_case(head, source, message, hint)


def marked_program(source, message="", help_lines=(), code=None):
    if not message:
        return source, None
    prefix, token, suffix = source.split("@")
    offset = len(prefix.encode())
    expected = (code, message, list(help_lines), offset, offset + len(token.encode()))
    return prefix + token + suffix, expected


def marked_case(head, source, message="", hint="", code=None):
    help_lines = [f"did you mean `{hint}`?"] if hint else []
    return marked_program(head + source + " }\n", message, help_lines, code)


def pattern_partition(rng, family):
    """Give a complete, disjoint set of patterns and one distinguishable member."""
    bits = ["false", "true"]
    if family == "list<int>":
        size = rng.randrange(5)
        rows = ["[" + ", ".join(["_"] * i) + "]" for i in range(size + 1)]
        # Include the unbounded suffix, but leave an exact length as the candidate gap.
        return rows + ["[" + ", ".join(["_"] * (size + 1) + [".."]) + "]"], rows[-1]
    if family in ("int", "i64", "u8"):
        low, high, suffix = {"int": (0, 2**64 - 1, ""), "i64": (-2**63, 2**63 - 1, "i64"),
                             "u8": (0, 255, "u8")}[family]
        point = rng.choice([low, low + 1, 0, high - 1, high, rng.randint(low, high)])
        value = f"{point}{suffix}"
        rows = [value]
        if point > low:
            rows.append(f"{low}{suffix}..{value}")
        if point < high:
            rows.append(f"{point + 1}{suffix}..={high}{suffix}")
        return rows, value
    rows = {
        "bool": bits,
        "option<bool>": ["none()", "some(false)", "some(true)"],
        "result<bool, bool>": [f"{tag}({b})" for tag in ["ok", "err"] for b in bits],
        "(bool, bool)": [f"({x}, {y})" for x in bits for y in bits],
        "Signal": ["Signal::Off", "Signal::Set(false)", "Signal::Set(true)"],
        "Flags": [f"Flags::{{enabled: {x}, open: {y}}}" for x in bits for y in bits],
        "option<(bool, bool)>": ["none()"] + [f"some(({x}, {y}))" for x in bits for y in bits],
        "result<option<bool>, bool>": ["ok(none())", "ok(some(false))", "ok(some(true))",
                                       "err(false)", "err(true)"],
    }[family]
    return rows, rng.choice(rows)


def generate_callbacks(seed):
    """Compare one valid capture or call with a neighboring invalid form."""
    # Keep identifiers, literals and Unicode column offsets stable across
    # the pair. All diagnostics describe the program before host lowering.
    pair = seed // 2
    rng = random.Random(pair)
    family = pair % 16
    state = rng.choice(["cursor", "prior_", "total", "slot"]) + str(rng.randrange(100))
    cb = rng.choice(["read_", "next_", "step_"]) + str(rng.randrange(100))
    number = str(rng.getrandbits(64))
    op = rng.choice(["^", "&", "|"])
    lead = (f"// callback seed {seed}\nuse std task;\n"
            "fn observe(fn(int) -> int f) -> int { f(5) }\n"
            "fn change(mut fn(int) -> int f) -> int { f(2) }\n")
    mark = rng.choice(['let mark = "雪"; ', 'let mark = "🪴";\n    ', 'let mark = "π 🌱"; '])

    def case(signature, good, bad, message, code=None):
        # The marker encloses the offending token, even if that token is
        # the delimiter where the compiler can first check the captures.
        source = good if seed % 2 == 0 else bad
        head = lead + f"fn sample{signature} {{ " + mark
        return marked_case(head, source, message if seed % 2 else "", code=code)

    scalar = f"(mut int {state}) -> int"
    reader = f"(fn(int) -> int {cb}) -> int"
    writer = f"(mut fn(int) -> int {cb}) -> int"
    immutable = f"cannot modify immutable binding {state}"
    borrowed = f"stored function cannot capture borrowed callback {cb}"
    readonly = f"cannot use mutable callback {cb} inside a read-only callback"
    if family == 0:
        return case(reader, f"observe(|x| {cb}(x {op} {number}))",
                    f"let saved = |x| {{ {cb}(x {op} {number}) @}}@; saved(5)", borrowed)
    if family == 1:
        return case(reader, f"let value = {cb}({number}); let saved = || value; saved()",
                    f"let saved = || {cb}({number}@)@; saved()", borrowed)
    if family == 2:
        return case(reader, f"observe({cb}) {op} {number}",
                    f"let saved: fn(int) -> int = @{cb}@; saved({number})",
                    f"call {cb} or pass it to a callback parameter")
    if family == 3:
        return case(writer, f"change({cb}) {op} {number}", f"observe(@{cb}@) {op} {number}",
                    f"mutable callback {cb} requires a mut fn parameter")
    if family == 4:
        return case(writer, f"change(|x| {cb}(x {op} {number}))",
                    f"observe(|x| @{cb}@(x {op} {number}))", readonly)
    if family == 5:
        return case(writer, f"change(|x| change(|y| {cb}(x {op} y)))",
                    f"observe(|x| change(|y| @{cb}@(x {op} y)))", readonly)
    if family == 6:
        return case(scalar, f"change(|x| {{ {state} {op}= x; {state} }})",
                    f"observe(|x| {{ @{state}@ {op}= x; {state} }})", immutable)
    if family == 7:
        return case(scalar, f"let saved = || {state}; {state} {op}= {number}; saved()",
                    f"let saved = || {{ @{state}@ {op}= {number}; {state} }}; saved()", immutable)
    if family == 8:
        init = f"let mut {state} = [{number}]; "
        return case("() -> int", init + f"change(|x| {{ push({state}, x); x }})",
                    init + f"observe(|x| {{ push(@{state}@, x); x }})", immutable)
    if family == 9:
        return case(f"(mut int {state}) -> result<list<int>>",
                    f"task.map_limit([{number}], 2, |x| {state} {op} x)",
                    f"task.map_limit([{number}], 2, |x| {{ @{state}@ {op}= x; {state} }})", immutable)
    if family == 10:
        return case(f"(fn(int) -> int {cb}) -> result<list<int>>",
                    f"let v = {cb}({number}); task.map_limit([v], 2, |x| x {op} v)",
                    f"task.map_limit([{number}], 2, |x| {{ {cb}(x) @}}@)", borrowed)
    if family == 11:
        item = rng.choice(["T", "list<T>", "option<T>", "result<T,text>", "array<T,3>", "(bool,T)"])
        decl = f"({item} {state}) -> fn() -> {item} {{ " + mark
        if seed % 2:
            return marked_case(lead + "fn sample<T>" + decl, f"|| @{state}@",
                               "declare `T: send` in the type parameters", code="E0277")
        return marked_case(lead + "fn sample<T: send>" + decl, f"|| {state}")
    if family == 12:
        return case(scalar, f"observe(|x| x {op} {state})", f"observe(|x,y@|@ x {op} y {op} {state})",
                    "inline callback must take 1 argument, got 2")
    if family == 13:
        return case(scalar, f"change(|x| x {op} {state})", f"change(@||@ {state})",
                    "inline callback must take 1 argument, got 0")
    if family == 14:
        return case(scalar, f"observe(|x| x {op} {state})", f"observe(|x| @x@ == {state})",
                    "expected `int`, found `bool`", "E0308")
    # Include calls on either side of the eight-field tuple boundary.
    arity = (pair // 16) % 10
    given = arity - 1 if arity and rng.getrandbits(1) else arity + 1
    names = [f"x{i}" for i in range(arity)]
    types = ",".join(["int"] * arity)
    body = f" {op} ".join([state, *names])
    keep = f"let saved: fn({types}) -> int = |{','.join(names)}| {body}; "
    unit = "argument" if arity == 1 else "arguments"
    return case(scalar, keep + "saved(" + ",".join([number] * arity) + ")",
                keep + "@saved@(" + ",".join([number] * given) + ")",
                f"function value expects {arity} {unit}, got {given}", "E0057")


def generate_projections(seed):
    """Pair a valid projection with an edit on the same nested tuple."""
    rng = random.Random(seed // 2)
    width = 2 + seed // 32 % 11
    index = rng.choice([0, width - 1, rng.randrange(width)])
    values = ", ".join(str(rng.getrandbits(64)) for _ in range(width))
    shape = "(" + ", ".join(["int"] * width) + ")"
    head = (f"// projection seed {seed}\nuse std seq;\n"
            "struct Packet<T>(T fields);\nfn keep<T>(T value) -> T { value }\n"
            f'fn sample() {{ let marker = "雪 🍵"; let data = ({values}); '
            "let mut packet = Packet(data); let pair = (false, packet); ")
    # Consecutive numeric projections must remain distinct from floats.
    base = rng.choice(["data", "packet.fields", "pair.1.fields"])
    read = f"{base}.{index}"
    mode = seed // 2 % 16
    if mode >= 12:
        # The type arguments must bind to pick, even after another dot.
        head = (f"// receiver seed {seed}\n"
                "trait Choose { fn pick<T>(self, T a, T b) -> T; }\n"
                "struct Switch(bool last);\nstruct Packet<T>(T fields);\n"
                "impl Choose for Switch { fn pick<U>(self, U a, U b) -> U { "
                "if self.last { b } else { a } } }\n"
                f'fn sample() {{ let marker = "雪 🍵"; let data = ({values}); '
                "let item = Packet(Switch(false)); let pair = (false, item); ")
        receiver = rng.choice(["item", "pair.1", "[pair][0].1"]) + ".fields"
        a, b = f"data.{index}", f"data.{width - 1}"
        if seed % 2 == 0:
            call = f"{receiver}.pick::<(int,int)>(({a},{b}),({b},{a}))"
            return marked_case(head, f"let value: int = {call}.{mode % 2};")
        if mode == 12:
            return marked_case(head, f"let value = {receiver}.@pick@::<int,int>({a},{b});",
                               "method pick expects 1 type argument, got 2", code="E0107")
        args = {13: [], 14: [a], 15: [a, b, a]}[mode]
        return marked_case(head, f"let value = {receiver}.@pick@::<int>({', '.join(args)});",
                           f"method pick expects 2 arguments, got {len(args)}", code="E0061")
    if seed % 2 == 0:
        controls = [
            f"let value: int = {base}.0;",
            f"let value: int = {base}.{width-1};",
            f"let value: int = keep::<int>({read});",
            f"let value: int = (data, false).0.{index};",
            f"let value: int = keep::<{shape}>(data).{index};",
            f"let value = f\"雪 {{{read}}}\";",
            f"packet.fields.{index} ^= {read};",
            f"let value = seq.map::<int,int>([{read}],|x| x);",
            f"let value = ({read}, {read}).1;",
            f"let value = f\"{{pair.1.fields.{index}}}\";",
            f"let value: int = {base} . {index};",
            f"let value = [data][0].{index};",
        ]
        return marked_case(head, controls[mode])
    if mode in (0, 1):
        bad = width if mode == 0 else 2**32 - 1
        return marked_case(head, f"let value = data.@{bad}@;",
                           f"no field `.{bad}` on `{shape}`", code="E0609")
    if mode < 7:
        bad = [str(2**32), str(2**64 + rng.randrange(256)), "0" + str(index),
               "1_" + str(index), "0" * rng.randint(2, 64)][mode - 2]
        field = f"{base}.@{bad}@"
        expr = f'f"雪 {{{field}}}"' if mode == 5 else field
        return marked_case(head, f"let value = {expr};",
                           f"invalid tuple index {bad}. Use decimal digits without leading zeros")
    if mode == 7:
        return marked_case(head, f"let value = {base}.@-@1;", "expected identifier, got -")
    if mode == 8:
        return marked_case(head, f"let value = {base}.@[@{index}];", "expected identifier, got [")
    if mode == 9:
        return marked_case(head, 'let value = f"雪 {' + base + '.@}@";',
                           "expected an identifier before the end of the interpolation field")
    if mode == 10:
        return marked_case(head, f"let value = @keep@::<int, int>({read});",
                           "keep expects 1 type argument, got 2")
    return marked_case(head, f"let value = {read}.@0@;", "no field `.0` on `int`", code="E0609")


def generate_pattern_bounds(seed):
    """Exercise the same partition with literals, constants and one bad endpoint."""
    group, mode = divmod(seed, 12)
    kind = ("i8", "u8", "i16", "u16", "i32", "u32", "i64", "int")[group % 8]
    signed = kind.startswith("i") and kind != "int"
    width = 64 if kind == "int" else int(kind[1:])
    low = -(1 << (width - 1)) if signed else 0
    high = (1 << width) - 1 + low
    suffix = "" if kind == "int" else kind
    rng = random.Random(group)
    point = rng.choice([low, low + 1, 0, high - 1, high, rng.randint(low, high)])

    def literal(value, mark=False):
        digits = rng.choice([str(abs(value)), hex(abs(value)), f"{abs(value):_}"])
        word = digits + suffix
        if mark:
            word = f"@{word}@"
        return ("-" if value < 0 else "") + word

    # Compare alternative spellings of the same complete interval.
    # Keep the minimum separate so negating HIGH is always representable.
    declarations = f"const LOW = {low}{suffix}; const HIGH = {high}{suffix};\n"
    head = (f"// pattern bounds seed {seed}\n{declarations}"
            f'fn sample({kind} value) -> int {{ let marker = "雪 β"; ')
    rest = []
    if point > low:
        rest.append("LOW.." + literal(point))
    if point < high:
        rest.append(literal(point + 1) + "..=HIGH")
    middle = literal(point)
    rows = rest + [middle]
    rng.shuffle(rows)
    arms = " ".join(f"{row} {{ {i} }}" for i, row in enumerate(rows))
    alternatives = " | ".join(rows)
    if mode == 0:
        return marked_case(head, "match value { " + arms + " }")
    if mode == 1:
        return marked_case(head, "match value { " + alternatives + " { 1 } }")
    if mode == 2:
        start = "-HIGH" if signed else literal(1)
        return marked_case(head, f"match value {{ LOW | {start}..=HIGH {{ 2 }} }}")
    if mode == 3:
        return marked_case(head, f"if let {alternatives} = value {{ 3 }} else {{ 4 }}")
    if mode == 4:
        return marked_case(head, f"match value {{ {middle} if false {{ 5 }} " + arms + " }")
    if mode == 5:
        return marked_case(head, f"match value {{ {literal(low)}..={literal(high)} {{ 6 }} }}")
    if mode == 6:
        pattern, reason = middle + ".." + literal(point, True), "empty integer range pattern"
    elif mode == 7:
        pattern, reason = "HIGH..=@LOW@", "empty integer range pattern"
    elif mode == 8:
        other = "0u16" if kind == "u8" else "0u8"
        pattern, reason = f"LOW..=@{other}@", "range bounds must have the same integer type"
    elif mode == 9:
        pattern, reason = "LOW..=" + literal(high + 1, True), f"{kind} exceeds native range"
    elif mode == 10:
        pattern, reason = "-@LOW@", "expected an integer bound, got LOW"
    else:
        # A guarded singleton cannot close the one remaining gap.
        arms = " ".join(f"{row} {{ 7 }}" for row in rest)
        return marked_case(head, "match value { " + arms + f" {middle} if true {{ 8 }} @}}@",
                           "integer match has a gap. Add a final _ arm or cover every value")
    return marked_case(head, f"match value {{ {pattern} {{ 9 }} _ {{ 0 }} }}", reason)


def generate_patterns(seed):
    """Tile a product, then remove, guard or restore exactly one cell."""
    # Four consecutive seeds compare the same partition before and after each edit.
    rng = random.Random(seed // 4)
    families = ["bool", "option<bool>", "result<bool, bool>", "(bool, bool)", "Signal", "Flags",
                "int", "i64", "u8", "list<int>", "option<(bool, bool)>", "result<option<bool>, bool>"]
    kind = families[seed // 4 % len(families)]
    declarations = {"Signal": "enum Signal { Off, Set(bool) }\n", "Flags": "struct Flags(bool open, bool enabled);\n"}
    domain, chosen = pattern_partition(rng, kind)
    width = rng.choice([1, 2, 3])
    slot = rng.randrange(width + 1)

    def product(item, fields):
        return "(" + ", ".join([*fields[:slot], item, *fields[slot:]]) + ")"

    # Enumerate the other fields directly, independent of the compiler's
    # interval representation. Only whole, disjoint rows may use '_'.
    vectors = [["true" if mask & (1 << j) else "false" for j in range(width)]
               for mask in range(1 << width)]
    omitted = rng.choice(vectors)
    hole = product(chosen, omitted)
    arms = []
    for item in domain:
        if item != chosen and rng.getrandbits(1):
            arms.append(product(item, ["_"] * width))
        else:
            arms.extend(product(item, fields) for fields in vectors if item != chosen or fields != omitted)
    rng.shuffle(arms)
    mode = seed % 4
    index = rng.randrange(len(arms) + 1)
    if mode == 0:
        arms.insert(index, hole)
    if mode in (2, 3):
        arms.insert(index, hole + " if true")
    if mode == 3:
        arms.append("_")
    head = (f"// pattern seed {seed}\n" + declarations.get(kind, "") +
            f"fn sample({product(kind, ['bool'] * width)} value) -> int {{ let marker = \"雪 🌱\"; ")
    message = (f"error[E0004]: pattern `{hole}` not covered. Add an unconditional arm for this case or a final _ arm"
               if mode in (1, 2) else "")
    token = "@match@" if message else "match"
    body = " ".join(f"{arm} {{ {i} }}" for i, arm in enumerate(arms))
    return marked_case(head, f"{token} value {{ {body} }}", message)


def generate_collections(seed):
    """Build ordered literals, comprehensions and spreads with known types and byte spans."""
    rng = random.Random(seed)
    n = rng.randrange(65536)
    word = rng.choice(['"雪"', '"🫖"', '"é"', '"a"', '"Ω"'])
    flag = rng.choice(["true", "false"])
    space = rng.choice([" ", "\n    ", "\t", "  "])
    head = f"// seed {seed}\nfn sample() {{ let label = {word};{space}let x = "
    tail = "; }\n"
    # Wrapping a floating point value in an ordered container cannot make
    # it a valid key. The same type is valid on the value side of a map.
    scalar = rng.choice(["f32", "f64"])
    bad = f"{n}{scalar}"
    good = str(n)
    bad_type, good_type = scalar, "int"
    for _ in range(rng.randrange(4)):
        value, ty = rng.choice([("some({})", "option<{}>"), ("[{}]", "list<{}>"),
                                ("({}, true)", "({}, bool)"), ("array[{};2]", "array<{}, 2>")])
        bad, good = value.format(bad), value.format(good)
        bad_type, good_type = ty.format(bad_type), ty.format(good_type)
    bound = f"expected a totally ordered type, found `{scalar}`"
    conflict = "expected `int`, found `bool`"
    forms = [
        (f"set[{good}, ..set[{good}], {good},]",),
        (f"map[{word} => {bad}, ..map[{word} => {bad}]]",),
        (f"map<{good_type}, _>[{good} => {bad}, {good} => {bad}]",),
        (f"set[for i in 0..{n % 16} if i > 0 {{ ({good}, i) }}]",),
        (f"map[for i, k in [{good}, {good}] {{ (k, (i, {bad})) }}]",),
        (f"list<{bad_type}>[{bad}; {n % 32}]",),
        (f"[{good}, ..[{good}], {good}]",),
        (f"map<{good_type}, {bad_type}>()",),
        (f"@set@[{bad}]", bound, "E0277"),
        (f"@map@[{bad} => {flag}]", bound, "E0277"),
        (f"@map@<_, int>[{bad} => {n}]", bound, "E0277"),
        (f"@set@<{bad_type}>[]", bound, "E0277"),
        (f"@map@<{bad_type}, text>()", bound, "E0277"),
        (f"@set@[for k in [{bad}] {{ k }}]", bound, "E0277"),
        (f"@map@[for i in 0..{n} {{ ({bad}, i) }}]", bound, "E0277"),
        (f"set[{n},{space}@{flag}@]", conflict, "E0308"),
        (f"map[{n} => {word},{space}@{flag}@ => {word}]", conflict, "E0308"),
        (f"map[{word} => {n},{space}{word} => @{flag}@]", conflict, "E0308"),
        (f"list<int>[{n};{space}@{flag}@]", conflict, "E0308"),
        (f"map<int,int>[for i in 0..{n} {{ @(@i,{flag}) }}]", conflict, "E0308"),
        (f"set[{n}, ..@set@[{flag}]]", conflict, "E0308"),
        (f"map[{word} => {n}, ..@set@[{n}]]", "expected `map<text, int>`, found `set<int>`", "E0308"),
        (f"[{n}, ..@set@[{n}]]", "expected `list<int>`, found `set<int>`", "E0308"),
        (f"set[{n}, ..@[@{n}]]", "expected `set<int>`, found `list<int>`", "E0308"),
        (f"map[for i in 0..{n} {{ @i@ }}]", "a map comprehension needs a (key, value) pair, found `int`", "E0308"),
        (f"map[@{word}@,{space}{n}]", "expected => between a map key and its value"),
        (f"map[{word} =>{space}@]@", "expected an expression before ]"),
        (f"map[{word} => {n}, @..@]", "expected a map expression after .."),
        (f"set[{n}, @..@]", "expected a set expression after .."),
        (f"[{n}, @..@]", "expected a list expression after .. in a list literal"),
        (f"set[for i in 0..{n} {{ i @}}@, {n}]", "expected ] after a set comprehension"),
        (f"map[for i in 0..{n} {{ (i, {n}) @}}@, {n} => {n}]", "expected ] after a map comprehension"),
    ]
    expression, *details = forms[seed % len(forms)]
    message = details[0] if details else ""
    return marked_program(head + expression + tail, message, code=details[1] if len(details) > 1 else None)


def generate_inference(seed):
    """Predict holes or type conflicts from the construction, before checking any stage."""
    rng = random.Random(seed)
    head = (f"// inference seed {seed}\n"
            "fn keep<T>(T x) -> T { x }\n"
            "fn empty<T>() -> list<T> { list<T>() }\n"
            "fn size<T, U>() -> int { 3 }\n"
            'fn sample() { let mark = "雪🌱"; ')
    mode, slot = seed % 3, (seed // 3) % 8
    name = rng.choice(("item", "bucket", "entry", "chosen"))
    kinds = [("int", str(rng.randrange(1000))), ("bool", rng.choice(("true", "false"))), ("text", '"é"')]
    kind, value = rng.choice(kinds)

    if mode == 2:
        # An unrelated hole must not displace a concrete disagreement.
        # The outer expression owns the span, the leaf types own the message.
        actual, token = rng.choice(kinds[:2])
        want = "int" if actual == "bool" else "bool"
        found = f"@{token}@"
        whole = want
        for _ in range(rng.randrange(6)):
            inner = found.replace("@", "")
            frame = rng.choice(("keep", "some", "list"))
            if frame == "list":
                found, whole = f"@[@{inner}]", f"list<{whole}>"
            else:
                found = f"@{frame}@({inner})"
                if frame == "some":
                    whole = f"option<{whole}>"
        if rng.randrange(2):
            head += "let loose = none(); "
        source = head + f"let {name}: {whole} = {found}; }}\n"
        return marked_program(source, f"expected `{want}`, found `{actual}`", code="E0308")

    if mode == 1 and (seed // 3) % 32 == 31:
        # Put a literal under an inferred call. Each needs one diagnostic,
        # even though the same unresolved slot occurs in the call as well.
        count = (63, 80, 64, 65)[(seed // 96) % 4]
        expected = []
        for index in range(count):
            variable = f"open_{index}"
            token, suffix, label = rng.choice((("none", "()", "option<_>"), ("[", "]", "list<_>")))
            head += f"let {variable} = keep("
            start = len(head.encode())
            head += token + suffix + ");\n    "
            message = f"cannot infer a complete type for `{label}`"
            hint = f"give `{variable}` a concrete type or supply explicit type arguments"
            expected.append(("E0282", message, [hint], start, start + len(token)))
        return head + "}\n", expected[:64]

    concrete = rng.choice(("int", "bool", "text"))
    give = f"give `{name}` a concrete type"
    call_help = "supply explicit type arguments with ::<...>"
    if slot == 6:
        # A generic argument absent from the result cannot be solved
        # with a local annotation. Only a type at the call can solve it.
        index = rng.randrange(2)
        args = [kind, concrete]
        leaf = args[index] if not mode else "_"
        args[index] = rng.choice((leaf, f"list<{leaf}>", f"option<{leaf}>"))
        source = f"let {name} = size::<{args[0]},{args[1]}@>@();"
        message, hint = f"cannot infer type argument {index + 1} at this call", call_help
    elif slot == 5:
        spelling = rng.choice(("@keep@", "@keep@::<_>"))
        source = f"let {name} = {spelling}; let alias = {name};"
        if not mode:
            source += f" let typed: fn({kind}) -> {kind} = alias;"
        message, hint = "cannot infer type argument 1 for this function value", give
    else:
        # Build expressions with exactly one unsolved type variable. A
        # later use through a chain of aliases either supplies it or is
        # omitted. Nesting changes the final type but not the error site.
        choices = [
            ("@none@()", f"option<{concrete}>", "option<_>"),
            ("@[@]", f"list<{concrete}>", "list<_>"),
            (f"@ok@({value})", f"result<{kind},{concrete}>", f"result<{kind}, _>"),
            (f"@err@({value})", f"result<{concrete},{kind}>",
             "result<_>" if kind == "text" else f"result<_, {kind}>"),
            ("@empty@()", f"list<{concrete}>", ""),
        ]
        expr, complete, hole = rng.choice(choices) if slot == 7 else choices[slot]
        for _ in range(rng.randrange(5)):
            wrapper = rng.choice(("keep", "some", "list", "tuple"))
            if wrapper == "keep":
                expr = f"keep({expr})"
            elif wrapper == "some":
                expr, complete = f"some({expr})", f"option<{complete}>"
            elif wrapper == "list":
                expr, complete = f"[{expr}]", f"list<{complete}>"
            else:
                expr, complete = f"({expr},true)", f"({complete},bool)"
        # list_len discards the element type, so annotating its result cannot help.
        hidden = mode == 1 and slot == 7
        if hidden:
            expr = f"list_len([{expr}])"
        source = f"let {name} = {expr};"
        last = name
        for index in range(rng.randrange(4)):
            source += f" let step_{index} = {last};"
            last = f"step_{index}"
        if not mode:
            source += f" let typed: {complete} = {last};"
        if hole:
            message = f"cannot infer a complete type for `{hole}`"
            hint = ("add a type annotation or explicit type arguments" if hidden
                    else give + " or supply explicit type arguments")
        else:
            message = "cannot infer type argument 1 at this call"
            hint = call_help if hidden else call_help + " or " + give
    program = head + source + " }\n"
    if not mode:
        return program.replace("@", ""), None
    return marked_program(program, message, [hint], "E0282")


def generate_calls(seed):
    rng = random.Random(seed)
    head = (f"// call seed {seed}\n"
            "struct Tag(int first, int second);\n"
            "fn combine(int first, int second, int third = first, int fourth = second) -> int {\n"
            "    first ^ second ^ third ^ fourth\n"
            "}\n"
            'fn sample() { let mark = "雪 🐦"; ')
    names = ["first", "second", "third", "fourth"]
    values = [str(rng.getrandbits(64)) for _ in names]
    labels = [f"{k}: {v}" for k, v in zip(names, values)]
    # Required slots are present in the control call. Optional arguments
    # can be omitted independently. Only shuffle the labeled suffix.
    count = rng.randrange(3)
    suffix = [labels[i] for i in range(count, 4) if i < 2 or rng.getrandbits(1)]
    rng.shuffle(suffix)
    control = ", ".join(values[:count] + suffix)
    i = rng.randrange(4)
    name, value = names[i], values[i]
    typo = ["frist", "secod", "thrid", "foruth"][i]
    duplicate = f"argument {name} was supplied more than once"
    last = ", ".join(values[:i+1])
    order = "positional arguments must come before named arguments"
    target = "named arguments need a function declared in RustV source or a standard module operation"
    missing = f"expected a value for argument {name}"
    wrong, kind = rng.choice([("mark", "text"), ('"☂"', "text"), ("true", "bool")])
    typed = labels.copy()
    typed[i] = f"{name}: @{wrong}@"
    cases = [
        (f"combine({control},);",),
        (f"combine(second: {value}, first: combine({control}));",),
        (f"combine({', '.join(reversed(labels))});",),
        (f"combine({labels[i]}, @{name}@: 0);", duplicate),
        (f"combine({last}, @{name}@: 1);", duplicate),
        (f"combine(@{typo}@: {value});", f"unknown parameter {typo}", name),
        (f"combine({control}, @xylophone@: 2);", "unknown parameter xylophone"),
        (f"combine({labels[i]}, @{value}@);", order),
        (f"combine({labels[i]}, @combine@(1,2));", order),
        (f"combine({name}:@)@;", missing),
        (f"combine({name}: @,@ first: {value});", missing),
        (f"combine({labels[1]}, {labels[3]}@)@;", "missing argument first"),
        (f"combine({values[0]}, {labels[2]},@)@;", "missing argument second"),
        (f"combine({', '.join(typed)});", f"expected `int`, found `{kind}`", "", "E0308"),
        (f"@combine@({', '.join(values)}, 0);", "combine expects 4 arguments, got 5"),
        (f"Tag(@first@: {value}, second: 0);", "use Record::{ field: value } for named record fields"),
        ('print(@message@: mark);', target),
        (f"let f: fn(int)->int = |x| {{ x }}; f(@{name}@: {value});", target),
        (f"combine(1, 2, @雪@: {value});", "unexpected character '雪'"),
    ]
    return marked_case(head, *cases[seed % len(cases)])


# Two files in one module share private declarations. A third file
# imports it with its own alias and exports a function of the same name.
def import_modules(root):
    exports = root / "pantry.rv"
    helpers = root / "helpers.rv"
    client = root / "stall.rv"
    exports.write_text("""module pantry;
pub const EXTRA: int = 4;
pub struct Parcel<T>(T value);
pub fn price(int value) -> int { discount(value) }
pub fn fetch<T>(Parcel<T> item) -> T { item.value }
fn reserve() -> int { 2 }
""", encoding="utf-8")
    helpers.write_text("""module pantry;
fn discount(int value) -> int { value + EXTRA }
""", encoding="utf-8")
    client.write_text("""module stall;
use local pantry as shelf;
pub fn price(int value) -> int { shelf.price(value) + 7 }
""", encoding="utf-8")
    return exports, helpers, client


def generate_imports(seed):
    rng = random.Random(seed)
    ns = rng.choice(["p", "shelf", "stock", "cart2", "shop_" + str(seed % 13)])
    value = str(rng.getrandbits(64))
    ty, literal = rng.choice([("int", value), ("text", '"雪"'), ("bool", "false"),
                              ("list<int>", f"[0, {value}]")])
    module = rng.choice(["", "module kitchen;\n"])
    use = f"use local pantry as {ns};\n"
    # The column counts scalars. The half-open range counts bytes,
    # including multibyte comments and strings before the marked token.
    lead = f"// imports 🌿 seed {seed}\n"
    text = "雪" + "🙂" * rng.randrange(4)
    marker = f"// {text}\n"
    main = module + use + 'fn sample() -> int { let mark = "' + text + '"; '
    private = ["add `pub` to its declaration to share it"]
    duplicate = f"duplicate or reserved module alias {ns}"
    eof = rng.choice(["", "\n", "  \n"])
    cases = [
        (main + f"{ns}.price(value: {value}) }}\n",),
        (module + use + f"fn sample() -> {ty} {{ {ns}.fetch({ns}.Parcel({literal})) }}\n",),
        (main + f"{ns}.EXTRA }}\n",),
        (module + use + "use local stall as shop;\n" +
         f"fn sample() -> int {{ {ns}.price(shop.price({value})) }}\n",),
        ("module pantry;\n" + f"fn sample() -> int {{ discount({value}) + reserve() }}\n",),
        (module + use + f"fn sample() -> int {{ let {ns} = {value}; {ns} }}\n",),
        (main + f"{ns}.@reserve@() }}\n", "pantry.reserve is private", private),
        (main + f"{ns}.@discount@({value}) }}\n", "pantry.discount is private", private),
        (main + f"{ns}.@prcie@({value}) }}\n", "unknown member of module pantry prcie",
         ["did you mean `price`?"]),
        # A near miss on a private function must not suggest that name.
        (main + f"{ns}.@reservx@() }}\n", "unknown member of module pantry reservx"),
        (main + f"{ns}.@price@() }}\n", "pantry.price expects 1 argument, got 0"),
        (main + f"{ns}.price(@true@) }}\n", "expected `int`, found `bool`", [], "E0308"),
        (main + f"@pantry@.price({value}) }}\n", "unknown value pantry"),
        (marker + f"use local @pantrz@ as {ns};\n", "unknown local module pantrz",
         ["did you mean `pantry`?"]),
        (use + marker + f"use local stall as @{ns}@;\n", duplicate),
        (use + marker + f"use std text as @{ns}@;\n", duplicate),
        (marker + "use" + eof + "@@", "unexpected end of file"),
        (marker + "use local" + eof + "@@", "expected a local module name"),
        (marker + "use local pantry" + eof + "@@", "expected ; after local import"),
        (marker + f"use local pantry as {ns}" + eof + "@@", "expected ; after local import"),
    ]
    program, *issue = cases[seed % len(cases)]
    return marked_program(lead + program, *issue)


def generate_fields(seed):
    rng = random.Random(seed)
    ns = rng.choice(["m", "catalog", "offers"])
    ty, value = rng.choice([
        ("int", str(rng.getrandbits(64))), ("bool", rng.choice(["true", "false"])),
        ("text", '"月 🐛"'), ("list<int>", "[0,1,2]"), ("option<int>", "some(42)"),
        ("(int,bool)", "(0,false)"),
    ])
    record = f"{ns}.Quote"
    ctor = f"{ns}.@Quote@"
    good = f"{ns}.Open"
    explicit = f"::<{ty}>" if rng.choice([False, True]) else ""
    units = rng.choice([0, 1, 255, 65536, 2**64-1])
    # Each cycle exercises the same operations with different payloads.
    # Mark the offending identifier before computing its UTF-8 offset.
    cases = [
        ("E0451", f"let bad = {ctor}::<{ty}>({value},0);"),
        ("E0451", f"let bad = {ctor}({value},0);"),
        ("E0451", f"let bad = {ctor}::{{units:0,price:{value}}};"),
        ("E0451", f"let bad = {ctor}::{{units:0,..q}};"),
        ("E0451", f"let bad = {ctor}::{{price:{value},..q}};"),
        ("E0451", f"let make: fn({ty},int) -> Row<{ty}> = {ctor};"),
        ("E0616", "let v = q.@price@;"),
        ("E0616", f"q.@price@ = {value};"),
        ("E0616", f"let mut a = [q]; a[0].@price@ = {value};"),
        ("E0616", f"let x = {good}(q,0).price.@price@;"),
        ("E0616", "let v = [q][0].@price@;"),
        ("E0616", f"let v = {ns}.quote({value},0).@price@;"),
        ("E0616", f"let f: fn(Row<{ty}>) -> {ty} = |x| x.@price@;"),
        ("E0616", f"let {record}::{{ @price@, .. }} = q;"),
        ("E0616", f"if let {record}::{{ @price@: p, .. }} = q {{ let x = p; }}"),
        ("E0616", f"for {record}::{{ @price@: p, .. }} in [q] {{ let x = p; }}"),
        ("E0616", f"let x = match q {{ {record}::{{ @price@: p, .. }} {{ p }} }};"),
        ("E0609", "let v = q.@missing@;"),
        (None, f"let v: {ty} = q.read();"),
        (None, f"let v = q.change({value}).read();"),
        (None, f"let {record}::{{ units, .. }} = q;"),
        (None, f"let mut a = [q]; a[0].units = {units};"),
        (None, f"let v = {good}{explicit}({value},0); let x: {ty} = v.price;"),
        (None, f"let mut v = {good}({value},0); v.price = {value};"),
        (None, f"let v = {good}({value},0); let x = {good}::{{units:{units},..v}};"),
        (None, f"let x = {good}(q,0).price.read();"),
        (None, f"let x = match q {{ {record}::{{ units, .. }} {{ units }} }};"),
    ]
    code, statement = cases[seed % len(cases)]
    source = (f"// 🫖 seed {seed}\nuse local market as {ns};\ntype Row<T> = {record}<T>;\n"
              f"fn sample() -> result<unit> {{\n"
              f"    let mut q: Row<{ty}> = {ns}.quote{explicit}({value},{units});\n"
              f'    let label = "値 📐"; {statement}\n    ok(())\n}}\n')
    if code is None:
        return source, None
    before, token, after = source.split("@")
    start = len(before.encode())
    return before + token + after, (code, start, start + len(token.encode()))


SHAPE_HEADER = """use std json as api;
use std graph as g;
struct Pair<A, B>(A first, B second);
struct Holder<T>(T value);
struct Numeric<X: integer, Y: integer>(X x, Y y);
type Wrap<T> = Holder<T>;
type Digits<A, B> = Numeric<A, B>;
"""
INTEGERS = ["int", "i64", "i8", "u8", "i16", "u16", "i32", "u32"]
# Pair each source type with its diagnostic spelling, including resolved
# module aliases. An invalid constrained argument must identify its own
# first token, even if the other argument has the very same spelling.
NONINTEGERS = ["text", "bytes", "bool", "f32", "f64", "array<u8, 2>", "list<int>",
               "(text, int)", "option<text>", "fn(text, bool) -> int", "Pair<int, text>", "api.Value"]


def shape_wrapper(rng, item):
    for _ in range(rng.randrange(5)):
        item = rng.choice([f"option<{item}>", f"({item}, text)", f"Pair<bool, {item}>",
                           f"array<{item}, {rng.choice([1, 2, 8])}>", f"list<{item}>", f"Wrap<{item}>",
                           f"result<{item}>", f"(fn(int, {item}) -> text, u8)"])
    return item


def generate_shapes(seed):
    """Declare a type, recording expected diagnostics before any driver runs."""
    rng = random.Random(seed)
    errors = []

    def marked(token, code, message):
        errors.append((code, message))
        return "\0" + token + "\0"

    def argument(word, message):
        first = "(" if word.startswith("(") else word.split("<")[0].split("(")[0].split(".")[0]
        return marked(first, "E0277", message) + word[len(first):]

    mode = seed % 12
    if mode < 4:
        number = rng.choice(INTEGERS)
        leaf = rng.choice(INTEGERS + NONINTEGERS)
        item = [f"Pair<{leaf}, api.Value>", f"Digits<{number}, {rng.choice(INTEGERS)}>",
                f"g.Graph<({number}, text)>", f"Holder<({leaf}, {leaf})>"][mode]
    elif mode < 7:
        if mode == 4:
            name, expected, code = rng.choice([("Holder", 1, None), ("Wrap", 1, None), ("Pair", 2, None)])
            prefix, label = "", name
        else:
            prefix, name, label, expected = (("g.", "Graph", "graph.Graph", 1) if mode == 5 else
                                             ("api.", "Value", "json.Value", 0))
            code = "E0107"
        actual = rng.choice([i for i in [0, 1, 2, 3, 4, 8, 16] if i != expected])
        args = [shape_wrapper(rng, rng.choice(NONINTEGERS)) for _ in range(actual)]
        suffix = "" if expected == 1 else "s"
        item = prefix + marked(name, code, f"{label} expects {expected} type argument{suffix}, got {actual}")
        if actual:
            item += "<" + ", ".join(args) + rng.choice([">", ",>"])
    elif mode < 10:
        bad = rng.choice(NONINTEGERS)
        pair = [bad, bad]
        if mode != 9:
            pair[mode - 7] = rng.choice(INTEGERS)
        display = bad.replace("api.Value", "json.Value")
        issue = f"the `integer` bound requires an integer type, found `{display}`"
        args = [argument(word, issue) if word == bad else word for word in pair]
        item = rng.choice(["Numeric", "Digits"]) + "<" + ", ".join(args) + ">"
    elif mode == 10:
        word, display = rng.choice([("f32", "f32"), ("f64", "f64"), ("api.Value", "json.Value"),
                                    ("(int, f64)", "f64"), ("fn(int) -> text", "fn(int) -> text")])
        key = argument(word, f"expected a totally ordered type, found `{display}`")
        item = rng.choice([f"set<{key}>", f"map<{key}, int>", f"g.Graph<{key}>"])
    else:
        name = "Absent" + str(rng.randrange(10000))
        item = "api." + marked(name, "E0412", f"unknown type `json.{name}`")
    item = shape_wrapper(rng, item)
    output = "{}" if errors else f"-> {item} {{ value }}"
    source = f"// 🌿 seed {seed}\n{SHAPE_HEADER}fn sample({item} value) {output}\n"
    pieces = source.split("\0")
    text = pieces[0]
    expected = []
    for (code, message), token, tail in zip(errors, pieces[1::2], pieces[2::2], strict=True):
        start = len(text.encode())
        expected.append((code, message, start, start + len(token.encode())))
        text += token + tail
    return text, expected or None


def exercise(root, drivers, seed, declarations=False, floats=False, records=False, arguments=False, modules=(),
             shapes=False, constructors=False, calls=False, imports=False, generator=None, timeout=10):
    expected = None
    if generator:
        text, expected = generator(seed)
        edits = expected is not None
    elif imports:
        text, expected = generate_imports(seed)
        edits = expected is not None
        if seed % 2:
            modules = tuple(reversed(modules))
    elif constructors or calls:
        text, expected = generate_calls(seed) if calls else generate_constructors(seed)
        edits = expected is not None
    elif shapes:
        text, expected = generate_shapes(seed)
        edits = expected is not None
    elif modules:
        text, expected = generate_fields(seed)
        edits = expected is not None
    elif records or arguments:
        text, expected = generate_record(seed) if records else generate_arguments(seed)
        edits = expected is not None
    else:
        text, edits = generate_float(seed) if floats else generate(seed, declarations)
    raw = text.encode()
    path = root / f"case-{seed}.rv"
    path.write_bytes(raw)
    baseline = None
    emitted = None
    output = path.with_suffix(".rs")
    try:
        for driver in drivers:
            proc = subprocess.run([driver, "check", "--fast", "--lib", "--json", path, *modules],
                                  capture_output=True, timeout=timeout, env=dict(os.environ, PATH=""))
            assert proc.returncode in (0, 1) and not proc.stderr, (driver, proc)
            response = json.loads(proc.stdout)
            rows = response["diagnostics"]
            assert response["ok"] == (not rows) == (proc.returncode == 0), response
            assert len(rows) <= 64 and (edits or not rows), rows
            if (constructors or calls or imports or generator) and expected:
                wanted = expected if isinstance(expected, list) else [expected]
                assert len(rows) == len(wanted), (driver, wanted, response)
                for issue, target in zip(rows, wanted):
                    at = issue["location"]
                    assert issue["severity"] == "error" and Path(at["path"]) == path, issue
                    actual = (issue["code"], issue["message"], issue["help"], at["start"], at["end"])
                    assert actual == target, (driver, target, actual)
            elif shapes and expected:
                actual = [(row["code"], row["message"], row["location"]["start"], row["location"]["end"])
                          for row in rows]
                assert actual == expected, (driver, expected, response)
            elif modules and expected:
                assert len(rows) == 1, (driver, expected, response)
                location = rows[0]["location"]
                assert Path(location["path"]) == path, (driver, path, response)
                actual = (rows[0]["code"], location["start"], location["end"])
                assert actual == expected, (driver, expected, response)
            elif arguments and expected:
                # Empty brackets fail at the opening '<'. An arity mismatch
                # is known only after the last complete argument was read.
                pos = raw.index(b"::<") + 2 if b"::<>" in raw else raw.rindex(b">")
                assert len(rows) == 1 and rows[0]["message"] == expected, (driver, expected, response)
                location = rows[0]["location"]
                assert (location["start"], location["end"]) == (pos, pos + 1), (driver, pos, response)
            elif expected:
                assert any(expected in row["message"] for row in rows), (driver, expected, response)
            for row in rows:
                at = row["location"]
                assert at and 0 <= at["start"] <= at["end"] <= len(raw), row
                prefix = raw[:at["start"]].decode()
                raw[at["start"]:at["end"]].decode()
                assert at["line"] == prefix.count("\n") + 1, row
                assert at["column"] == len(prefix.rsplit("\n", 1)[-1]) + 1, row
            assert baseline is None or baseline == response, (driver, baseline, response)
            baseline = response
            if response["ok"] and (floats or records or arguments or modules or shapes or constructors or calls
                                   or generator):
                # Compare lowering in addition to the frontend diagnostics.
                emit = ["emit-sync", "--inline"] if floats else ["emit-module"]
                subprocess.run([driver, *emit, path, *modules, "-o", output],
                               check=True, capture_output=True, timeout=timeout)
                code = output.read_bytes()
                output.unlink()
                assert emitted is None or emitted == code, (driver, emitted[-160:], code[-160:])
                emitted = code
    except Exception as exc:
        raise AssertionError(f"{text}{exc}") from exc
    finally:
        path.unlink()
        output.unlink(missing_ok=True)
    return text if response["ok"] else None


def check_native(root, driver, seed, text, modules=(), timeout=60):
    # Never execute a generated program. The native type checker is an
    # independent check on programs accepted by every frontend stage.
    path = root / f"accepted-{seed}.rv"
    path.write_bytes(text.encode())
    try:
        result = subprocess.run([driver, "check", "--lib", path, *modules],
                                encoding="utf-8", errors="replace", capture_output=True, timeout=timeout)
        if result.returncode:
            raise AssertionError(f"{text}{driver} rejected an accepted case\n{result.stderr}")
    finally:
        path.unlink()


def check_sample_groups(root, driver, programs, modules=(), timeout=60):
    # Only identical imports can be shared. In particular, "api" can
    # stand for different libraries in different generated programs.
    groups = {}
    for seed, source in programs:
        comment, _, rest = source.partition("\n")
        imports, marker, sample = rest.partition("fn sample")
        assert marker and sample.startswith(("(", "<")), source
        groups.setdefault(imports, []).append((seed, comment, sample))
    for imports, group in groups.items():
        for index in range(0, len(group), 16):
            batch = group[index:index + 16]
            body = imports + "".join(f"{comment}\nfn sample_{i}{sample}"
                                     for i, (_, comment, sample) in enumerate(batch))
            check_native(root, driver, batch[0][0], body, modules, timeout)


def case_results(pool, seeds, run, jobs):
    """Return results in seed order with at most two cases per worker in flight."""
    # Executor.map eagerly submits the entire range on older Python versions.
    # Keep only one more wave ready, even when a slow first case holds up reporting.
    pending = deque()
    seeds = iter(seeds)
    try:
        while True:
            while len(pending) < 2 * jobs:
                seed = next(seeds, None)
                if seed is None:
                    break
                pending.append((seed, pool.submit(run, seed)))
            if not pending:
                return
            seed, future = pending.popleft()
            yield seed, future.result()
    finally:
        for _, future in pending:
            future.cancel()


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    corpus = cli.add_mutually_exclusive_group()
    corpus.add_argument("--declarations", action="store_true", help="mutate headers, constraints and array sizes")
    corpus.add_argument("--floats", action="store_true", help="mutate numeric literals and compare emitted code")
    corpus.add_argument("--records", action="store_true", help="check record attributes and emitted schemas")
    corpus.add_argument("--arguments", action="store_true", help="check explicit type counts and aliases")
    corpus.add_argument("--imports", action="store_true", help="check local imports, aliases and private names")
    corpus.add_argument("--fields", action="store_true", help="check field privacy and diagnostic spans across modules")
    corpus.add_argument("--shapes", action="store_true", help="check nested generic declarations and bound locations")
    corpus.add_argument("--constructors", action="store_true", help="check variant payloads, field hints and matches")
    corpus.add_argument("--calls", action="store_true", help="check labels, default arguments and call diagnostics")
    for flag, generate, description in [
        ("--callbacks", generate_callbacks, "check closure captures, loans and call widths"),
        ("--projections", generate_projections, "check tuple fields, record paths and explicit type arguments"),
        ("--patterns", generate_patterns, "check product matches and exact missing cases"),
        ("--pattern-bounds", generate_pattern_bounds, "check integer endpoints and alternatives at every width"),
        ("--collections", generate_collections, "check collection keys, spreads and comprehensions"),
        ("--inference", generate_inference, "check inferred types, holes and diagnostic limits"),
    ]:
        corpus.add_argument(flag, dest="generator", action="store_const", const=generate, help=description)
    cli.add_argument("--native", action="store_true",
                     help="also type-check each distinct accepted case with the last native driver")
    cli.add_argument("--seed", type=int, default=1000)
    cli.add_argument("--cases", type=int, default=192)
    cli.add_argument("--jobs", type=int, default=3)
    cli.add_argument("--timeout", type=int, metavar="SECONDS",
                     help="limit each compiler command to 1–3600 seconds (default 10, native checks 60)")
    cli.add_argument("drivers", type=Path, nargs="*", default=DEFAULT_DRIVERS)
    args = cli.parse_args()
    if min(args.cases, args.jobs) < 1:
        cli.error("cases and jobs must be positive")
    if args.timeout is not None and not 1 <= args.timeout <= 3600:
        cli.error("timeout must be between 1 and 3600 seconds")
    native_timeout = args.timeout or 60
    with TemporaryDirectory(prefix="RustV compiler cases ") as tmp, ThreadPoolExecutor(args.jobs) as pool:
        seeds = range(args.seed, args.seed + args.cases)
        root = Path(tmp)
        modules = import_modules(root) if args.imports else field_modules(root) if args.fields else ()
        def run(seed):
            return exercise(root, args.drivers, seed, args.declarations, args.floats, args.records,
                            args.arguments, modules, args.shapes, args.constructors, args.calls,
                            args.imports, args.generator, timeout=args.timeout or 10)

        total = 0
        distinct = {}
        for seed, text in case_results(pool, seeds, run, args.jobs):
            if text is None:
                continue
            total += 1
            if args.native:
                # The seed comment is the only difference between many
                # pristine samples. Keep the first seed for reproduction.
                distinct.setdefault(text.partition("\n")[2], (seed, text))
        if args.arguments or modules or args.shapes or args.constructors or args.calls or args.generator:
            check_sample_groups(root, args.drivers[-1], distinct.values(), modules, native_timeout)
        elif args.floats or args.records:
            # Each case declares a single item. Use unique names within
            # a batch and retain all seed comments for replay.
            unique = list(distinct.values())
            size = 16 if args.records else 64
            for i in range(0, len(unique), size):
                group = unique[i:i + size]
                if args.records:
                    body = RECORD_IMPORTS + "".join(
                        text.replace(RECORD_IMPORTS, "", 1).replace("struct Entry", f"struct Entry_{j}", 1)
                        for j, (_, text) in enumerate(group))
                else:
                    body = "".join(text.replace("fn sample(", f"fn sample_{j}(", 1)
                                   for j, (_, text) in enumerate(group))
                check_native(root, args.drivers[-1], group[0][0], body, timeout=native_timeout)
        else:
            for seed, text in distinct.values():
                check_native(root, args.drivers[-1], seed, text, timeout=native_timeout)
    cases = "case" if args.cases == 1 else "cases"
    stages = "stage" if len(args.drivers) == 1 else "stages"
    print(f"{args.cases} {cases} from seed {args.seed} across {len(args.drivers)} {stages}, "
          f"{total} accepted and {args.cases - total} rejected")
    if args.native:
        print(f"Native checks passed for {len(distinct)} distinct accepted inputs")


if __name__ == "__main__":
    main()
