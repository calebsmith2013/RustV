#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d build/control-flow.XXXXXX)
trap 'rm -rf "$work"' EXIT
for compiler in build/rustv0 build/rustv1; do
    "$compiler" build tests/control_flow.rv -o "$work/program"
    "$work/program" > "$work/actual"
    printf '8\nprobe\ndone\njoined\n7\n' > "$work/expected"
    cmp "$work/actual" "$work/expected"
    "$compiler" build tests/lists.rv -o "$work/program"
    test "$("$work/program")" = "1"
    printf 'fn main() { print(int_text([1][1])); }\n' > "$work/bounds.rv"
    "$compiler" build "$work/bounds.rv" -o "$work/program"
    if "$work/program" > "$work/log" 2>&1; then exit 1; fi
    grep -q 'list index out of bounds' "$work/log"
    "$compiler" build tests/sorting.rv -o "$work/program"
    "$work/program" > "$work/actual"
    printf '3\n1\n2\n3\n1\n2\n' > "$work/expected"
    cmp "$work/actual" "$work/expected"
    "$compiler" build tests/utf8_ranges.rv -o "$work/program"
    "$work/program"
    printf 'fn main() { let invalid = "雪"[..1]; }\n' > "$work/bounds.rv"
    "$compiler" build "$work/bounds.rv" -o "$work/program"
    if "$work/program" > "$work/log" 2>&1; then exit 1; fi
    grep -q 'UTF-8 boundary' "$work/log"
    "$compiler" build tests/text_building.rv -o "$work/program"
    "$work/program"
    "$compiler" build tests/text_segments.rv -o "$work/program"
    "$work/program"
    "$compiler" build tests/byte_segments.rv -o "$work/program"
    "$work/program"
    for op in chunks chunks_exact windows; do
        printf 'use std bytes; fn main() { let invalid = bytes.%s(hex"", 0); }\n' "$op" > "$work/bounds.rv"
        "$compiler" build "$work/bounds.rv" -o "$work/program"
        if "$work/program" > "$work/log" 2>&1; then exit 1; fi
        grep -q 'byte segment width must be non-zero' "$work/log"
    done
    "$compiler" build tests/iteration.rv -o "$work/program"
    "$work/program"
    "$compiler" build tests/ranges.rv -o "$work/program"
    "$work/program"
    printf 'fn main() { let out = [1, 2][..=2]; }\n' > "$work/bounds.rv"
    "$compiler" build "$work/bounds.rv" -o "$work/program"
    if "$work/program" > "$work/log" 2>&1; then exit 1; fi
    grep -q 'list range out of bounds' "$work/log"
    "$compiler" build tests/options.rv -o "$work/program"
    "$work/program" > "$work/actual"
    printf 'a=2\nz=1\n0\nabsent\nabsent\nabsent\n' > "$work/expected"
    cmp "$work/actual" "$work/expected"
    "$compiler" build tests/updates.rv -o "$work/program"
    "$work/program"
    printf 'fn main() { // ignored
  print("雪"); missing = 1;
}
' > "$work/location.rv"
    if "$compiler" emit-module "$work/location.rv" -o "$work/module" 2>"$work/log"; then exit 1; fi
    grep -Fq "$work/location.rv:2:15:" "$work/log"
    printf 'fn main() {
' > "$work/location.rv"
    if "$compiler" emit-module "$work/location.rv" -o "$work/module" 2>"$work/log"; then exit 1; fi
    grep -Fq "$work/location.rv:2:1: unexpected end of file" "$work/log"
    printf 'fn main() {
  @
}
' > "$work/location.rv"
    if "$compiler" emit-module "$work/location.rv" -o "$work/module" 2>"$work/log"; then exit 1; fi
    grep -Fq "$work/location.rv:2:3:" "$work/log"
    frontend_error() {
        printf '%s\n' "$1" > "$work/invalid.rv"
        if "$compiler" emit-module "$work/invalid.rv" -o "$work/module" 2>"$work/log"; then
            echo "unexpectedly accepted: $1" >&2
            exit 1
        fi
        grep -Fq "$work/invalid.rv:$2" "$work/log"
    }
    frontend_error 'fn main() { let n = 1; n = 2; }' '1:24: cannot modify immutable binding n'
    frontend_error 'fn main() { let n = 1; n += 2; }' '1:24: cannot modify immutable binding n'
    frontend_error 'fn f(list<int> xs) { push(xs, 1); }' '1:27: cannot modify immutable binding xs'
    frontend_error 'fn main() { for x in [1] { x = 2; } }' '1:28: cannot modify immutable binding x'
    frontend_error 'fn main() { let mut n = 0; match some(1) { some(n) { n = 2; } none() {} } }' '1:54: cannot modify immutable binding n'
    frontend_error 'fn main() { while true { break; } continue; }' '1:35: continue outside a loop'
    frontend_error 'fn main() { if let some(n) = some(2) { n = 3; } }' '1:40: cannot modify immutable binding n'
    frontend_error 'fn main() { if let some(n) = some(2) {} else { print(int_text(n)); } }' '1:63: unknown value n'
    frontend_error 'fn main() { while let some(n) = some(2) { break; } print(int_text(n)); }' '1:67: unknown value n'
    frontend_error 'fn main() { if let other(n) = some(2) {} }' '1:20: unknown variant pattern other'
    frontend_error 'fn main() { if let some(n) = n {} }' '1:30: unknown value n'
    frontend_error 'fn main() { let n = if let some(v) = some(2) { 1 } else { v }; }' '1:59: unknown value v'
    frontend_error 'fn main() { if let none(n) = some(2) {} }' '1:25: expected ), got n'
    for token in 0o 0o8 0b102 0x1G 0x_; do
        frontend_error "fn main() { let n = $token; }" '1:21: invalid digits in integer literal'
    done
    frontend_error 'fn main() { let n = 0x10000000000000000; }' '1:21: int exceeds native range'
    for invalid in 'let scalar = "雪"[0];' 'let slice = hex"ff"[false..];' \
        'let s = "x"; text_append(s, "y");' 'let mut s = ""; text_append(s, 1);' \
        'let mut n = 3; text_clear(n);' 'let s = ""; text_clear(s);' \
        'let rows = [2,1]; list_sort(rows);' 'let mut rows = [Pair(1)]; list_sort(rows);' \
        'let ordered = sorted_by([2,1],int_text,false);' 'let ordered = sorted_by([2,1],int_text,1,2);' \
        'for k in 1.. {}' 'for k in false..true {}' 'for k, v in 0..2 {}' \
        'let v = [1,2][0..=];' 'let v = [1,2][false..];' 'let v = [1,2][..1..2];' \
        'for k, k in map<int,int>() {}' 'for k, v in 42 {}' 'for k, v in [1] { k = 3; }' 'for k, v in b"x" { v = 0; }' \
        'for k, v in map<int,int>() { v = 3; }' 'for k, v in map<int,int>() {} print(int_text(k));' \
        'let x = [1]; list_extend(x, [2]);' 'let mut x = [1]; list_extend(x, [false]);' \
        'let mut x = [1]; list_truncate(x, false);' \
        'if let some(n) = 1 {}' 'if let err(e) = some(2) {}' \
        'let n = if let some(v) = some(2) { v } else { true };' \
        'let p = Bag([1]); push(p.items, 2);' 'let mut p = Bag([1]); push(p.items, false);' 'push(Bag([1]).items, 2);' 'let p = Pair(1); p.x = 2;' 'let mut p = Pair(1); p.y = 2;' 'let mut p = Pair(1); p.x = "two";' 'let a = [1]; list_pop(a);' 'let mut s = "abc"; list_pop(s);' 'let a = [1]; list_replace(a,0,2);' 'let mut a = [1]; list_replace(a,0,"x");' 'let m = map<int,text>(); map_take(m,0);' 'let mut m = map<int,text>(); map_take(m,"x");' 'let m = map<text,int>(); put(m, "x", 0);' 'let mut m = map<text,int>(); put(m, 0, 1);' 'match some(1) { some(n) {} }' 'match some(1) { ok(n) {} none() {} }' 'match some(1) { none() {} none() {} }' 'let n = list_get([1],0)?;' 'let x = [1, "mixed"];' 'let x = [1]; push(x, 2);' 'let mut x = list<int>(); push(x, true);' 'let x = [1][false];'  'let x = !3;' 'break;' 'continue;' 'if true { let x = 1; } print(int_text(x));' 'let x = true | false;'; do
        printf 'struct Bag(list<int> items); struct Pair(int x); fn main() { %s }\n' "$invalid" > "$work/invalid.rv"
        if "$compiler" build "$work/invalid.rv" -o "$work/program" > "$work/log" 2>&1; then
            echo "unexpectedly accepted: $invalid" >&2
            exit 1
        fi
    done
done
