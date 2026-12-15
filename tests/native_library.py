"""Link RustV static archives from strict C and C++ hosts, with no Rust project."""
import argparse
from pathlib import Path
import os
import re
import resource
import shlex
import shutil
import signal
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--sdk", type=Path)
sdk = parser.parse_args().sdk
compilers = ([sdk.resolve() / "rustv1"] if sdk else
             [ROOT / "build" / f"rustv{stage}" for stage in range(3)])
example = (sdk.resolve() if sdk else ROOT) / "examples/embedded"

RECORDS = """
copy struct Segment(Point a, Point b, int count, i64 step, f64 time, bool active);
copy struct Point(f32 x, f32 y);
copy struct Box(f32 x, f32 y, f32 w, f32 h);
copy struct Unused(option<int> id);
fn bump(int count) -> int { return (count << 2) | 1; }
"""
FUNCTIONS = """
use std math;
use native;

fn window(native.F32View first, native.F32Buffer output, bool use_output) -> native.F32View {
    if use_output { return native.f32_slice(native.f32_view(output), 1, 2); }
    return first;
}
export fn arrays(native.F32View x, native.F32Buffer y, native.F64View a, native.F64Buffer b,
                 native.U32View ids, native.U32Buffer picked) -> bool {
    let big = 0xffffffffffffffff;
    let dest = native.f32_region(y, 1, 2);
    let live = window(x, y, true);
    if native.f32_length(live) != 2 || native.f32_length(window(x, y, false)) != 2 { return false; }
    if native.f64_length(a) != 1 || native.u32_length(ids) != 2 { return false; }
    if native.f32_length(native.f32_slice(x, 1, big)) != 0 ||
       native.u32_length(native.u32_slice(ids, big, 1)) != 0 { return false; }
    if native.f32_get(live, big) != 0.0 || native.u32_get(ids, 2) != 0 ||
       native.f64_get(a, 1) != 0.0f64 { return false; }
    if native.f32_set(dest, 2, 1.0) || native.f64_set(b, big, 1.0f64) ||
       native.u32_set(picked, 0, 0x100000000) || native.u32_set(picked, 1, 0) { return false; }
    let id = native.u32_get(ids, 1);
    if !native.f32_set(dest, 0, native.f32_get(x, id)) ||
       !native.f32_set(y, 2, native.f32_get(live, 0) + native.f32_get(x, 0)) { return false; }
    if !native.f64_set(native.f64_region(b, 0, 1), 0, native.f64_get(a, 0) * 2.0f64) { return false; }
    if !native.u32_set(native.u32_region(picked, 0, 1), 0, native.u32_get(ids, 0)) { return false; }
    return native.u32_get(native.u32_view(picked), 0) == 0xffffffff &&
        native.f64_get(native.f64_slice(native.f64_view(b), 0, 1), 0) == 2.0000000000000004f64;
}
export fn empty_arrays(native.F64View input, native.F64Buffer output) -> bool {
    let key: option<int> = none();
    let parsed: result<int, int> = ok(0);
    if is_some(key) || !is_none(key) || !is_ok(parsed) || is_err(parsed) { return false; }
    return native.f64_length(input) == 0 && native.f64_get(input, 0) == 0.0f64 &&
        !native.f64_set(output, 0, 2.0f64) && native.f64_length(native.f64_view(output)) == 0;
}

export fn move(Segment line, f32 dx, f32 dy) -> Segment {
    let mut next = line;
    next.a.x += dx;
    next.a.y += dy;
    next.count = bump(line.count);
    next.step -= 1i64;
    next.active = !line.active;
    next.time = math.sqrt64(line.time);
    return next;
}
export fn distance(Point p) -> f32 { return math.hypot(p.x, p.y); }
export fn blend(f32 a, f32 b) -> f32 {
    return math.pow(a, b) + math.rem_euclid(-1.0, 3.0) + sqrt(4.0);
}
export fn double_log(f64 a) -> f64 { return math.ln64(a); }
export fn common_log(f64 a) -> f64 { return math.log10_64(a); }
export fn small_change(f32 a) -> f32 { return math.exp_m1(math.ln_1p(a)); }
export fn small_change64(f64 a) -> f64 { return math.exp_m1_64(math.ln_1p64(a)); }
export fn hyperbolic_sine(f64 a) -> f64 { return math.sinh64(a); }
export fn real_turn(f64 angle) -> i64 {
    let a = math.radians64(angle);
    let y = math.sin64(a);
    let x = math.cos64(a);
    if !math.is_nan(math.from_bits(0x7fc00001)) || !math.is_nan64(math.from_bits64(0xfff8000000000000)) ||
       !math.is_infinite(math.from_bits(0xff800000)) || !math.is_infinite64(math.from_bits64(0x7ff0000000000000)) {
        return -4i64;
    }
    if !math.finite64(a) || math.bits64(math.pi64()) != 0x400921fb54442d18 { return -1i64; }
    if math.hypot64(3.0f64, 4.0f64) != 5.0f64 { return -2i64; }
    if math.ceil64(-2.5f64) - math.floor64(-2.5f64) != 1.0f64 { return -3i64; }
    return math.trunc_i64(math.round64(math.degrees64(math.atan2_64(y, x))));
}
export fn checked(int a) -> int { return a + 1; }
export fn ratio(i64 a, i64 b) -> i64 { return a / b; }
export fn wrap(int a) -> int { return math.wrapping_add(a, 1); }
export fn rotate_sum(i64 a, i64 b, int shift) -> i64 {
    let (sum, overflow) = math.overflowing_add(a, b);
    math.rotate_left(if overflow { math.saturating_add(a, b) } else { sum }, shift)
}
export fn nothing() {}

fn lo(f32 a, f32 b) -> f32 { return if b < a { b } else { a }; }
fn hi(f32 a, f32 b) -> f32 { return if b > a { b } else { a }; }
export fn touch(Box a, Box b) -> bool {
    let w = lo(a.x + a.w, b.x + b.w) - hi(a.x, b.x);
    let h = lo(a.y + a.h, b.y + b.h) - hi(a.y, b.y);
    return !(w < 0.0 || h < 0.0);
}

fn key_table(bool caps) -> native.View {
    if caps { return b"ABc"; }
    return hex"616263";
}
export fn filter(bool identity) -> native.View {
    if identity { return native.table_f32(0.0, 1.0, 0.0); }
    return native.table_f32(-0.0, -1.25, 0.0625,);
}
export fn words(int row) -> native.View {
    if row == 0 { return key_table(true); }
    if row == 1 { return native.slice(native.table_u16(0x1234, 0xab_cd, 0), 2, 2); }
    if row == 2 { return native.table_i16(-32768, 4i64, 32_767); }
    if row == 3 { return native.table_u32(0xfffe0000); }
    if row == 4 { return native.table_u64(0xffffffffffffffff); }
    if row == 5 { return native.table_i64(-9223372036854775808i64); }
    if row == 6 { return native.table_i32(-0x80000000); }
    if row == 7 { return native.table_f64(-1.0, 1.0000000000000002f64); }
    if row == 8 { return native.table_u8(255, 0b10, 0o14); }
    if row == 9 { return native.table_i8(-128, 127); }
    return b"";
}
fn choose(native.View first, native.View second, bool other) -> native.View {
    return if other { second } else { native.slice(first, 0, 3) };
}
fn writable(native.View source, native.Buffer out) -> native.Buffer {
    return native.region(out, 0, native.length(source));
}
export fn scalar_bytes(native.Buffer output) -> bool {
    if math.half_bits(1.0) != 0x3c00 || math.half_bits(math.from_bits(0x33000001)) != 1 ||
       math.half_bits(65520.0) != 0x7c00 || math.bits(math.from_half_bits(0x18000)) != 0x80000000 ||
       math.bfloat_bits(math.from_bits(0x3f808000)) != 0x3f80 ||
       math.from_bfloat_bits(0x13f80) != 1.0 { return false; }
    let input = b"Aé雪🕯";
    let last = 0xffffffffffffffff;
    if native.utf8_width(input, 0) != 1 || native.utf8_width(input, 1) != 2 ||
       native.utf8_width(input, 3) != 3 || native.utf8_width(input, 6) != 4 ||
       native.utf8_width(input, 10) != 0 || native.utf8_width(input, last) != 0 ||
       native.utf8_codepoint(input, 6) != some(0x1f56f) ||
       native.utf8_codepoint(hex"00", 0) != some(0) ||
       is_some(native.utf8_codepoint(input, 2)) { return false; }
    if native.utf8_previous(input, 10) != some(6) ||
       native.utf8_previous(input, 6) != some(3) ||
       is_some(native.utf8_previous(input, 9)) || is_some(native.utf8_previous(input, 0)) ||
       is_some(native.utf8_previous(input, last)) { return false; }
    if native.utf8_count(input) != some(4) || native.utf8_count(b"") != some(0) ||
       is_some(native.utf8_count(hex"c080")) || is_some(native.utf8_count(hex"eda080")) ||
       is_some(native.utf8_count(hex"f0808080")) || is_some(native.utf8_count(hex"f4908080")) ||
       is_some(native.utf8_count(hex"e08080")) || is_some(native.utf8_count(hex"e29c")) ||
       is_some(native.utf8_count(hex"61ff")) { return false; }
    let live = native.view(output);
    if native.utf8_to_utf16_index(input, 10) != some(5) ||
       native.utf8_to_utf16_index(input, 6) != some(3) ||
       native.utf16_to_utf8_index(input, 5) != some(10) ||
       native.utf16_to_utf8_index(input, 0) != some(0) ||
       is_some(native.utf8_to_utf16_index(input, 7)) ||
       is_some(native.utf16_to_utf8_index(input, 4)) ||
       is_some(native.utf16_to_utf8_index(input, last)) ||
       is_some(native.utf8_to_utf16_index(input, last)) { return false; }
    let wide = hex"41003dd86fdd";
    if native.utf16_count(wide, true) != some(2) ||
       native.utf16_width(wide, 2, true) != 4 ||
       native.utf16_codepoint(wide, 2, true) != some(0x1f56f) ||
       native.utf16_codepoint(hex"d83ddd6f", 0, false) != some(0x1f56f) ||
       native.utf16_previous(wide, 6, true) != some(2) ||
       is_some(native.utf16_previous(wide, 4, true)) ||
       is_some(native.utf16_previous(wide, 0, true)) ||
       is_some(native.utf16_previous(wide, last, true)) ||
       is_some(native.utf16_codepoint(wide, last, true)) ||
       is_some(native.utf16_codepoint(wide, 4, true)) ||
       is_some(native.utf16_count(hex"ff", true)) ||
       is_some(native.utf16_count(hex"dc00", false)) ||
       is_some(native.utf16_count(hex"d8000041", false)) ||
       native.utf16_width(hex"00d8", 0, true) != 0 { return false; }
    if native.put_utf16(output, 1, 0x96ea, false) != 2 ||
       native.put_utf16(output, 0, 0x1f56f, true) != 0 ||
       native.put_utf16(output, 1, 0xdc00, false) != 0 ||
       native.put_utf16(output, 1, 0x100000041, true) != 0 ||
       native.put_utf16(output, last, 0x41, false) != 0 ||
       native.utf16_codepoint(live, 1, false) != some(0x96ea) { return false; }
    if native.put_utf8(output, 0, 0x96ea) != 3 || native.utf8_codepoint(live, 0) != some(0x96ea) ||
       native.put_utf8(output, 0, 0x1f56f) != 0 || native.put_utf8(output, 2, 0x80) != 0 ||
       native.put_utf8(output, last, 65) != 0 || native.put_utf8(output, 0, 0xdc00) != 0 ||
       native.put_utf8(output, 0, 0x100000041) != 0 { return false; }
    return native.equal(live, b"雪");
}
export fn name_matches(native.View data, native.Buffer output) -> bool {
    if !native.equal(choose(data, key_table(false), false), key_table(true)) { return false; }
    if !native.equal(choose(data, key_table(false), true), b"abc") { return false; }
    if native.equal(data, b"abc") || native.equal_ascii_case(data, b"b") { return false; }
    if !native.equal_ascii_case(data, b"abc") || !native.equal(data, hex"414263") { return false; }
    if !native.copy(writable(data, output), 0, b"雪", 0, 3) { return false; }
    if !native.equal(native.view(output), hex"e99baa") { return false; }
    return native.equal(b"", hex"") && !native.equal_ascii_case(b"Ü", b"ü")
        && native.equal(hex"410062", hex"410062")
        && !native.equal_ascii_case(hex"610062", hex"410063");
}
export fn network_sample(native.View data) -> f32 {
    let word = native.u32(data, 0);
    return math.from_bits(if native.little_endian() { math.swap_bytes32(word) } else { word });
}
export fn transfer(native.View data, native.Buffer output, int offset) -> int {
    if native.length(data) != native.capacity(output) { return 0; }
    let source = native.i32(data, offset);
    if !native.put_i32(output, offset, source + 3i64) { return 0; }
    return native.u32(native.view(output), offset);
}

export fn extremes(native.View v, native.Buffer b) -> bool {
    if native.length(v) != 0 || native.capacity(b) != 0 { return false; }
    if native.u64(v, 0) != 0 || native.i8(v, 1) != 0i64 || native.f64(v, 9) != 0.0f64 { return false; }
    if native.copy(b, 0, v, 0, 1) || native.swap(b, 0, 0, 1) || native.fill_u8(b, 0, 1, 0) { return false; }
    if !native.copy(b, 0, v, 0, 0) || !native.swap(b, 0, 0, 0) || !native.fill_u8(b, 0, 0, 0) { return false; }
    return !native.put_f32(b, 0, 1.0) && !native.put_u8(b, 0, 1);
}

export fn bulk(native.Buffer b) -> bool {
    let target = native.region(b, 1, 32);
    let data = native.slice(native.view(b), 1, 32);
    if native.capacity(target) != 32 || native.length(data) != 32 { return false; }
    if native.length(native.slice(data, 0, 33)) != 0 || native.capacity(native.region(b, ~0, 2)) != 0 { return false; }
    if !native.fill_u8(target, 0, 32, 0xff) || !native.fill_u16(target, 0, 2, 0x1234) ||
       !native.fill_u24(target, 4, 2, 0xaa556677) || !native.fill_u32(target, 10, 2, 0x10203040) ||
       !native.fill_u64(target, 18, 1, 0x123456789abcdef0) { return false; }
    if native.fill_u24(target, 30, 1, 0) || native.fill_u64(target, 0, ~0, 0) ||
       native.fill_u32(target, 0, 0x4000000000000000, 0) ||
       native.copy(target, 30, data, 0, 4) || native.copy(target, 0, data, 30, 4) ||
       native.swap(target, 1, 2, 3) || native.swap(target, 0, 31, 2) { return false; }
    return native.copy(target, 1, data, 0, 5) && native.copy(target, 23, data, 24, 8) &&
        native.swap(target, 3, 18, 8) && native.swap(target, 2, 2, 8) && native.fill_u8(target, 32, 0, 0);
}
"""
for suffix, value in [("u8", "255"), ("i8", "-128i64"), ("u16", "65535"),
                      ("i16", "-32768i64"), ("u32", "0xff00ff11"),
                      ("i32", "-100000i64"), ("u64", "0xfedcba9876543210"),
                      ("i64", "-85555555555i64"), ("f32", "0.125"), ("f64", "81.25f64")]:
    FUNCTIONS += f"""
export fn test_{suffix}(native.Buffer b) -> bool {{
    let v = native.view(b);
    return native.put_{suffix}(b, 1, {value}) && native.{suffix}(v, 1) == {value}
        && !native.put_{suffix}(b, 9, {value}) && native.{suffix}(v, 9) != {value};
}}
"""
FUNCTIONS += """
copy struct Swap(int mask, bool odd);

fn translate(int word, Swap settings) -> option<int> {
    if settings.odd && word & 1 == 0 { return none(); }
    return some(word ^ settings.mask);
}
fn adjust(int word, int n) -> int {
    return word + n;
}
export fn remap(native.View src, int read, native.Buffer dst, int write, bool odd) -> bool {
    return native.map_words(src, read, dst, write, Swap(0x0135f09dcab7025a, odd), translate);
}
fn merge(int word, int old, Swap settings) -> option<int> {
    if settings.odd && word & 1 == 0 { return none(); }
    return some((word ^ settings.mask) ^ old);
}
export fn combine(native.View src, int read, native.Buffer dst, int write) -> bool {
    return native.combine_words(src, read, dst, write, Swap(0x6e825f71614bb093, true), merge);
}
fn add_pair(int word, int old, int n) -> int {
    return word + old + n;
}
export fn accumulate(native.Buffer dst) -> bool {
    return native.combine_words(native.slice(native.view(dst), 0, 4), 1,
                                native.region(dst, 1, 4), 1, 1, add_pair);
}
export fn overlap(native.Buffer dst) -> bool {
    return native.map_words(native.slice(native.view(dst), 0, 4), 1,
                            native.region(dst, 1, 4), 1, 1, adjust);
}
export fn packed(native.Buffer b) -> bool {
    let v = native.view(b);
    if !native.put_u24(b, 1, 0xaa345678) || !native.put_i24(b, 4, -8388608i64) ||
       !native.put_i24(b, 7, -1i64) { return false; }
    if native.put_i24(b, 8, 0i64) || native.put_u24(b, ~0, 1) ||
       native.u24(v, 8) != 0 || native.i24(v, ~0) != 0i64 { return false; }
    return native.u24(v, 1) == 0x345678 && native.i24(v, 1) == 0x345678i64 &&
           native.u24(v, 4) == 0x800000 && native.i24(v, 4) == -8388608i64 &&
           native.u24(v, 7) == 0xffffff && native.i24(v, 7) == -1i64;
}
"""
HOST = """
#include "demo.h"
#include "demo.h"
#include <assert.h>
#include <math.h>
#include <string.h>
int main(int argc, char **argv) {
    {
        const float row[] = {1.5f, -4.0f};
        float result[] = {99.0f, 0.0f, 0.0f, 88.0f};
        const double scale[] = {1.0000000000000002};
        double scaled[] = {0, 77};
        const uint32_t ids[] = {UINT32_MAX, 1};
        uint32_t out[] = {42, 66};
        RustV_F32View x = {row, 2};
        RustV_F32Buffer y = {result, 4};
        RustV_F64View a = {scale, 1};
        RustV_F64Buffer b = {scaled, 1};
        RustV_U32View labels = {ids, 2};
        RustV_U32Buffer picked = {out, 1};
        assert(rv_arrays(x, y, a, b, labels, picked));
        assert(result[0] == 99 && result[1] == -4 && result[2] == -2.5f && result[3] == 88);
        assert(scaled[0] == 2.0000000000000004 && scaled[1] == 77);
        assert(out[0] == UINT32_MAX && out[1] == 66);
        a.count = b.count = 0;
        assert(rv_empty_arrays(a, b));
        a.count = b.count = UINT64_MAX;
        assert(rv_empty_arrays(a, b));
        a.data = NULL;
        b.data = NULL;
        a.count = b.count = 4;
        assert(rv_empty_arrays(a, b));
    }
    if (argc > 1) {
        if (argv[1][0] == 'a') return (int)rv_checked(UINT64_MAX);
        return (int)rv_ratio(7, 0);
    }
    uint8_t input[154], mapped[154], want[154];
    const uint16_t one = 1;
    const bool little = *(const uint8_t *)&one == 1;
    for (int i = 0; i < 154; ++i) input[i] = (uint8_t)(i * 37 + (i / 3) * 82);
    for (int read = 1; read <= 8; ++read) {
        for (int write = 1; write <= 8; ++write) {
            RustV_View src = {input + 1, 19u * read};
            RustV_Buffer dst = {mapped + 1, 19u * write};
            memset(mapped, 0xa5, sizeof(mapped));
            memset(want, 0xa5, sizeof(want));
            for (int i = 0; i < 19; ++i) {
                uint64_t word = 0;
                memcpy((uint8_t *)&word + (little ? 0 : 8 - read), input + 1 + i * read, read);
                if (!(word & 1)) continue;
                word ^= UINT64_C(0x0135f09dcab7025a);
                memcpy(want + 1 + i * write, (uint8_t *)&word + (little ? 0 : 8 - write), write);
            }
            assert(rv_remap(src, read, dst, write, true));
            assert(!memcmp(mapped, want, sizeof(want)));
            assert(!rv_remap(src, 0, dst, write, false));
            assert(!rv_remap(src, read, dst, 9, false));
            assert(!rv_remap(src, UINT64_MAX, dst, write, false));
            assert(!rv_remap(src, read, dst, UINT64_MAX, false));
            --dst.size;
            assert(!rv_remap(src, read, dst, write, false));
            ++dst.size;
            --src.size;
            assert(!rv_remap(src, read, dst, write, false));
            assert(!memcmp(mapped, want, sizeof(want)));
            assert(!rv_combine(src, read, dst, write));
            ++src.size;
            assert(!rv_combine(src, read, dst, 0));
            assert(!rv_combine(src, 9, dst, write));
            assert(!rv_combine(src, read, dst, UINT64_MAX));
            --dst.size;
            assert(!rv_combine(src, read, dst, write));
            ++dst.size;
            assert(!memcmp(mapped, want, sizeof(want)));
            for (int i = 0; i < 19; ++i) {
                uint64_t word = 0, before = 0;
                uint8_t *item = want + 1 + i * write;
                memcpy((uint8_t *)&word + (little ? 0 : 8 - read), input + 1 + i * read, read);
                if (!(word & 1)) continue;
                memcpy((uint8_t *)&before + (little ? 0 : 8 - write), item, write);
                word ^= before ^ UINT64_C(0x6e825f71614bb093);
                memcpy(item, (uint8_t *)&word + (little ? 0 : 8 - write), write);
            }
            assert(rv_combine(src, read, dst, write));
            assert(!memcmp(mapped, want, sizeof(want)));
        }
    }
    uint8_t alias[] = {5, 0, 0, 0, 0, 99};
    RustV_Buffer inplace = {alias, 5};
    assert(rv_overlap(inplace) && alias[1] == 6 && alias[4] == 9 && alias[5] == 99);
    assert(rv_accumulate(inplace) && alias[1] == 12 && alias[4] == 39 && alias[5] == 99);
    RustV_View empty = {NULL, 0};
    RustV_Buffer nulls = {NULL, 0};
    assert(rv_remap(empty, 4, nulls, 3, false));
    assert(rv_combine(empty, 4, nulls, 3));
    empty.size = nulls.size = 8;
    assert(!rv_remap(empty, 4, nulls, 4, false));
    assert(!rv_combine(empty, 4, nulls, 4));
    empty.data = input;
    nulls.data = mapped;
    empty.size = nulls.size = UINT64_MAX;
    assert(!rv_remap(empty, 1, nulls, 1, false));
    uint8_t output_name[3] = {0};
    const RustV_View filter = rv_filter(false);
    assert(rv_filter(true).size == 3 * sizeof(float));
    assert(filter.size == 3 * sizeof(float));
    const float *weights = (const float *)filter.data;
    assert(signbit(weights[0]) && weights[1] == -1.25f && weights[2] == 0.0625f);
    assert(rv_filter(false).data == filter.data);
    assert(rv_words(0).size == 3 && memcmp(rv_words(0).data, "ABc", 3) == 0);
    assert(*(const uint16_t*)rv_words(1).data == 0xabcd);
    assert(*(const int16_t*)rv_words(2).data == INT16_MIN);
    assert(*(const uint32_t*)rv_words(3).data == 0xfffe0000);
    assert(*(const uint64_t*)rv_words(4).data == UINT64_MAX);
    assert(*(const int64_t*)rv_words(5).data == INT64_MIN);
    assert(*(const int32_t*)rv_words(6).data == INT32_MIN);
    assert(((const double*)rv_words(7).data)[1] > 1.0);
    assert(rv_words(8).data[2] == 12);
    assert(rv_words(9).data[0] == 128);
    assert(rv_words(10).size == 0);
    RustV_View input_name = {(const uint8_t*)"ABc",3};
    RustV_Buffer buffer_name = {output_name,3};
    assert(rv_scalar_bytes(buffer_name));
    assert(rv_name_matches(input_name, buffer_name));
    assert(output_name[1] == 0x9b);
    rv_Segment s = {{3,4},{2,-1},9,0,25.0,false};
    rv_Segment t = rv_move(s,3.0f,4.0f);
    assert(!s.p_active && s.p_a.p_x == 3.0f);
    assert(t.p_step == -1 && t.p_count == 37 && t.p_active && t.p_time == 5.0);
    assert(rv_distance(t.p_a) == 10.0f && t.p_b.p_y == -1.0f);
    assert(rv_ratio(-5, 2) == -2 && rv_blend(3.0f, 2.0f) == 13.0f);
    assert(rv_wrap(UINT64_MAX) == 0 && rv_double_log(1) == 0);
    assert(rv_rotate_sum(INT64_MAX, 1, 1) == -2);
    assert(rv_rotate_sum(INT64_MIN, -1, 65) == 1);
    assert(rv_rotate_sum(1, 2, UINT64_MAX) == INT64_MIN + 1);
    assert(rv_common_log(100.0) == 2.0);
    assert(rv_small_change(1e-9f) == 1e-9f);
    assert(rv_small_change64(1e-20) == 1e-20);
    assert(fabs(rv_hyperbolic_sine(1.0) - sinh(1.0)) < 1e-12);
    assert(rv_real_turn(-137.0) == -137 && rv_real_turn(390.0) == 30);
    rv_nothing();
    const rv_Box a = {0, 0, 1, 1}, point = {1, 1, 0, 0}, out = {2, 1, 0, 0};
    volatile int yes = rv_touch(a, point);
    volatile int no = rv_touch(a, out);
    assert(yes == 1 && no == 0);
    uint8_t bytes[10] = {55, 0, 0, 0, 0, 0, 0, 0, 0, 33};
    const int32_t start = -1;
    memcpy(bytes+1, &start, sizeof(start));
    RustV_View v = {bytes, 9};
    RustV_Buffer b = {bytes, 9};
    const uint8_t network[] = {0x3f, 0x80, 0x00, 0x00};
    const RustV_View sample = {network, sizeof(network)};
    assert(rv_network_sample(sample) == 1.0f);
    assert(rv_transfer(v, b, 1) == 2 && rv_transfer(v, b, 1) == 5);
    assert(rv_transfer(v, b, 6) == 0 && rv_transfer(v, b, UINT64_MAX) == 0);
    assert(rv_test_i8(b) && rv_test_i16(b) && rv_test_i32(b) && rv_test_i64(b));
    assert(rv_test_u8(b) && rv_test_u16(b) && rv_test_u32(b) && rv_test_u64(b));
    assert(rv_test_f32(b) && rv_test_f64(b));
    assert(bytes[0] == 55 && bytes[9] == 33);
    uint8_t row[34] = {0}, expected[34] = {0}, tmp[8];
    RustV_Buffer span = {row, 34};
    const uint16_t short_value = 0x1234;
    const uint32_t rgb = 0x00556677, word = 0x10203040;
    const uint64_t wide = UINT64_C(0x123456789abcdef0);
    const uint8_t *triple = (const uint8_t *)&rgb + (*(const uint8_t *)&rgb == 0);
    uint8_t packed[11] = {42};
    packed[10] = 89;
    RustV_Buffer three = {packed, 10};
    const uint32_t rgb24 = 0x00345678;
    assert(rv_packed(three) && packed[0] == 42 && packed[10] == 89);
    assert(!memcmp(packed + 1, (const uint8_t *)&rgb24 + (*(const uint8_t *)&rgb24 == 0), 3));
    memset(expected + 1, 0xff, 32);
    for (int i = 0; i < 2; i++) {
        memcpy(expected + 1 + 2*i, &short_value, 2);
        memcpy(expected + 5 + 3*i, triple, 3);
        memcpy(expected + 11 + 4*i, &word, 4);
    }
    memcpy(expected + 19, &wide, 8);
    memmove(expected + 2, expected + 1, 5);
    memmove(expected + 24, expected + 25, 8);
    memcpy(tmp, expected + 4, 8);
    memcpy(expected + 4, expected + 19, 8);
    memcpy(expected + 19, tmp, 8);
    assert(rv_bulk(span) && memcmp(row, expected, 34) == 0);
    v.size = b.size = UINT64_MAX;
    assert(rv_extremes(v,b));
    v.data = NULL;
    b.data = NULL;
    v.size = b.size = 100;
    assert(rv_extremes(v,b));
    return 0;
}
"""
RUST_HOST = """
#![forbid(unsafe_code)]
include!("slices.rs");
fn main() {
    use rustv::*;
    let mut result = [99.0, 0.0, 0.0, 88.0];
    let mut scaled = [0.0, 77.0];
    let mut picked = [42, 66];
    assert!(rv_arrays(&[1.5, -4.0], &mut result, &[1.0000000000000002], &mut scaled[..1],
                      &[u32::MAX, 1], &mut picked[..1]));
    assert_eq!(result, [99.0, -4.0, -2.5, 88.0]);
    assert_eq!(scaled, [2.0000000000000004, 77.0]);
    assert_eq!(picked, [u32::MAX, 66]);
    assert!(rv_empty_arrays(&[], &mut []));
    let mut alias = [5, 0, 0, 0, 0, 99];
    assert!(rv_overlap(&mut alias[..5]));
    assert_eq!(alias, [5, 6, 7, 8, 9, 99]);
    assert!(rv_accumulate(&mut alias[..5]));
    assert_eq!(alias, [5, 12, 20, 29, 39, 99]);
    assert!(rv_combine(&[], 3, &mut [], 1));
    let mut lights = [10; 4];
    assert!(rv_fade(&mut lights));
    assert_eq!(lights, [5, 37, 69, 132]);
    let mut stripe = [0; 6];
    assert!(rv_stripe(&mut stripe));
    assert_eq!(stripe, [0xffffu16, 0, 0xf800].map(u16::to_ne_bytes).concat().as_slice());
    assert!(rv_remap(&[], 8, &mut [], 3, true));
    for read in 1..=8 {
        for write in 1..=8 {
            let src: Vec<u8> = (0..19 * read).map(|i| (i * 87 + i / 5) as u8).collect();
            let mut dst = vec![0xee; 19 * write];
            let mut expected = dst.clone();
            let low = |n| if cfg!(target_endian = "little") { 0..n } else { 8 - n..8 };
            for (input, item) in src.chunks(read).zip(expected.chunks_mut(write)) {
                let mut bytes = [0; 8];
                bytes[low(read)].copy_from_slice(input);
                let value = u64::from_ne_bytes(bytes);
                if value & 1 == 1 {
                    item.copy_from_slice(&(value ^ 0x0135f09dcab7025a).to_ne_bytes()[low(write)]);
                }
            }
            assert!(rv_remap(&src, read as u64, &mut dst, write as u64, true));
            assert!(!rv_remap(&src[1..], read as u64, &mut dst, write as u64, false));
            assert!(!rv_remap(&src, read as u64, &mut dst[1..], write as u64, false));
            assert_eq!(dst, expected);
            assert!(!rv_combine(&src, read as u64, &mut dst, 0));
            assert!(!rv_combine(&src, 9, &mut dst, write as u64));
            assert!(!rv_combine(&src[1..], read as u64, &mut dst, write as u64));
            assert!(!rv_combine(&src, read as u64, &mut dst[1..], write as u64));
            assert_eq!(dst, expected);
            for (input, item) in src.chunks(read).zip(expected.chunks_mut(write)) {
                let mut bytes = [0; 8];
                bytes[low(read)].copy_from_slice(input);
                let value = u64::from_ne_bytes(bytes);
                if value & 1 == 1 {
                    let mut old = [0; 8];
                    old[low(write)].copy_from_slice(item);
                    let result = value ^ 0x6e825f71614bb093 ^ u64::from_ne_bytes(old);
                    item.copy_from_slice(&result.to_ne_bytes()[low(write)]);
                }
            }
            assert!(rv_combine(&src, read as u64, &mut dst, write as u64));
            assert_eq!(dst, expected);
        }
    }
    let weights: &'static [u8] = rv_filter(false);
    assert!(core::ptr::eq(weights, rv_filter(false)));
    assert_eq!(rv_filter(true)[4..8], 1f32.to_ne_bytes());
    assert_eq!(weights[0..4], (-0.0f32).to_ne_bytes());
    assert_eq!(weights[4..8], (-1.25f32).to_ne_bytes());
    assert_eq!(rv_words(0), b"ABc");
    assert_eq!(rv_words(1), 0xabcdu16.to_ne_bytes());
    assert_eq!(rv_words(2)[4..], i16::MAX.to_ne_bytes());
    assert_eq!(rv_words(3), 0xfffe0000u32.to_ne_bytes());
    assert_eq!(rv_words(4), u64::MAX.to_ne_bytes());
    assert_eq!(rv_words(5), i64::MIN.to_ne_bytes());
    assert_eq!(rv_words(6), i32::MIN.to_ne_bytes());
    assert_eq!(rv_words(7)[8..], (1.0+f64::EPSILON).to_ne_bytes());
    assert_eq!(rv_words(8), [255, 2, 12]);
    assert_eq!(rv_words(9), [128, 127]);
    assert!(rv_words(10).is_empty());
    assert!(rv_scalar_bytes(&mut [0; 3]));
    assert!(rv_name_matches(b"ABc", &mut [0; 3]));
    assert!(!rv_name_matches(b"abc", &mut [0; 3]));
    let line = rv_Segment(rv_Point(3.0, 4.0), rv_Point(2.0, -1.0), 9, 0, 25.0, false);
    let moved = rv_move(line, 3.0, 4.0);
    assert_eq!(rv_distance(moved.p_a), 10.0);
    assert_eq!(moved.p_count, 37);
    assert!(moved.p_active && !line.p_active);
    assert_eq!(rv_network_sample(&[0x3f, 0x80, 0, 0]), 1.0);
    assert!(rv_extremes(&[], &mut []));
    let input = [0u8; 9];
    let mut output = [91u8; 9];
    assert_eq!(rv_transfer(&input, &mut output, 1), 3);
    assert_eq!(rv_transfer(&input, &mut output, u64::MAX), 0);
    assert_eq!(output[0], 91);
    assert_eq!(output[5], 91);
    assert!(rv_test_i8(&mut output) && rv_test_i16(&mut output));
    assert!(rv_test_i32(&mut output) && rv_test_i64(&mut output));
    assert!(rv_test_u8(&mut output) && rv_test_u16(&mut output));
    assert!(rv_test_u32(&mut output) && rv_test_u64(&mut output));
    assert!(rv_test_f32(&mut output) && rv_test_f64(&mut output));
    let mut triple = [0u8; 10];
    assert!(rv_packed(&mut triple));
    let rgb24 = 0x00345678u32.to_ne_bytes();
    let at = usize::from(cfg!(target_endian = "big"));
    assert_eq!(triple[1..4], rgb24[at..at + 3]);
    let mut row = [0u8; 34];
    assert!(rv_bulk(&mut row));
    let mut expected = vec![0];
    expected.extend(0x1234u16.to_ne_bytes().repeat(2));
    let triple = 0x00556677u32.to_ne_bytes();
    let first = usize::from(cfg!(target_endian = "big"));
    expected.extend(triple[first..first + 3].repeat(2));
    expected.extend(0x10203040u32.to_ne_bytes().repeat(2));
    expected.extend(0x123456789abcdef0u64.to_ne_bytes());
    expected.resize(33, 255);
    expected.push(0);
    expected.copy_within(1..6, 2);
    expected.copy_within(25..33, 24);
    for i in 0..8 { expected.swap(4 + i, 19 + i); }
    assert_eq!(row.as_slice(), expected);
}
"""
ERRORS = [
    ("fn private() {}", "export fn"),
    ("export fn bad<T>(T value) -> T { return value; }", "exported native functions cannot have type parameters"),
    ("export fn bad(text t) {}", "unsupported native type"),
    ("export fn bad() -> list<int> { return [1]; }", "unsupported native type"),
    ("export fn bad(unit t) {}", "unsupported native type"),
    ("struct Bad(int x); export fn bad(Bad b) {}", "copy struct"),
    ("copy struct A(B b); copy struct B(A a); export fn bad(A a) {}", "recursive"),
    ("copy struct A(); export fn bad(A a) {}", "empty native record"),
    ("copy struct A(int x, f32 x); export fn bad(A a) {}", "duplicate field"),
    ("copy struct A(bytes data); export fn bad(A a) {}", "unsupported native type"),
    ("export fn twice() {} export fn twice() {}", "duplicate native name"),
    ("export fn Same() {} copy struct Same(int y);", "duplicate native name"),
    ("use host; export fn bad() {}", "native libraries support"),
    ("use std text; export fn bad() {}", "native libraries support"),
    ("use std math as m; export fn bad() { let t = m.fixed64(1.0f64, 2); }",
     "math.fixed64 requires text allocation"),
    ("use rust thing; export fn bad() {}", "native libraries support"),
    ("use native; export fn bad(native.View v) -> native.View { return v; }", "unsupported native type"),
    ("use native; export fn bad(native.Buffer b) -> native.View { return native.view(b); }", "borrowed inputs"),
    ("use native; export fn bad() -> native.Buffer { return b\"x\"; }", "expected `native.Buffer`, found `native.View`"),
    ("use native; export fn bad(native.Buffer b) -> native.Buffer { return b; }", "unsupported native type"),
    ("use native; copy struct Bad(native.View data); export fn bad(Bad b) -> native.View { return b.data; }", "unsupported native type"),
    ("use native; export fn bad() -> native.View { return native.table_i16(-32769); }", "out of range"),
    ("use native; export fn bad() -> native.View { return native.table_u32(0x100000000); }", "out of range"),
    ("use native; export fn bad() -> native.View { return native.table_u8(-1); }", "u8 integer"),
    ("use native; export fn bad() -> native.View { return native.table_f32(0.5f64); }", "f32 decimal"),
    ("use native; export fn bad() -> native.View { return native.table_f32(); }", "at least one"),
    ("use native; export fn bad() -> native.View { return native.table_int(0); }", "unknown native table"),
    ("use native; export fn bad(int n) -> native.View { return native.table_u8(n); }", "numeric literals"),
    ("use native; copy struct Bad(native.Buffer data); export fn bad(Bad b) {}", "unsupported native type"),
    ("use native; copy struct Bad(native.F32View data); export fn bad(Bad b) {}", "unsupported native type"),
    ("use native; export fn bad(native.F32View v) -> native.F32View { return v; }", "unsupported native type"),
    ("use native; export fn bad(native.F64Buffer b) -> native.View { return b\"\"; }", "borrowed inputs"),
    ("use native; use native; export fn bad() {}", "duplicate native import"),
]


def link(work, program, archive, binary, language):
    cpp = language == "c++"
    tool = shlex.split(os.getenv("CXX" if cpp else "CC", language if cpp else "cc"))
    subprocess.run([*tool, "-std=c++17" if cpp else "-std=c99", "-pedantic-errors",
                    "-Wall", "-Wextra", "-Werror", "-I", work, "-x", language, program,
                    "-x", "none", archive, "-lm", "-o", binary], cwd=work, check=True)


def tests(work, compiler):
    env = ({"HOME": str(work), "PATH": "", "CARGO_HOME": str(work)} if sdk else None)

    def build(mode, files, output, message=None):
        run = subprocess.run([compiler, *mode.split(), *files, "-o", output], cwd=work,
                             capture_output=True, text=True, env=env, timeout=60)
        if message:
            assert run.returncode and message in run.stderr, (message, run.stderr)
        elif run.returncode:
            raise AssertionError(run.stderr)

    for mode, output in [("emit-header", "glide.h"), ("build-lib", "glide.a")]:
        build(mode, [example / "glide.rv"], output)
    link(work, example / "glide.c", "glide.a", "glide", "c")
    assert subprocess.check_output([work / "glide"]) == b"16 8\n26 13\n48 24\n70 35\n80 40\n"
    files = ["types.rv", "demo.rv", "mapping.rv", "mixing.rv"]
    header = work / "demo.h"
    build("emit-header", files, header)
    before = header.stat().st_mtime_ns
    build("emit-header", files[::-1], header)
    assert header.stat().st_mtime_ns == before
    assert "rv_bump" not in header.read_text() and "Unused" not in header.read_text()
    build("build-lib", files, "demo.a")
    build("emit-sync --slices", files, "slices.rs")
    slices = work / "slices.rs"
    previous = slices.stat().st_mtime_ns
    build("emit-sync --slices", files[::-1], "slices.rs")
    assert slices.stat().st_mtime_ns == previous
    (work / "rust_host.rs").write_text(RUST_HOST)
    for edition in (2018, 2021, 2024):
        subprocess.run(["rustc", f"--edition={edition}", "-Dwarnings",
                        "rust_host.rs", "-o", "slices"], cwd=work, check=True)
        subprocess.run([work / "slices"], check=True)
    if compiler.name == "rustv1" and shutil.which("clippy-driver"):
        subprocess.run(["clippy-driver", "--edition=2024", "--crate-type=lib",
                        "--emit=metadata", "-Dwarnings", "slices.rs"], cwd=work, check=True)
    # Exercise range expressions, checked conversions, callbacks and names
    # sharing prefixes with hosted operations. No allocator or runtime crate.
    (work / "freestanding.rv").write_text("""
use native;
use std math;
fn sqrt_count(int n) -> int { return math.wrapping_mul(n, 3); }
fn visit(int n, fn(int) -> int apply) -> int { return apply(n); }
export fn checksum(native.View input) -> int {
    let mut total = 0;
    for i in 0..native.length(input) {
        total = math.wrapping_add(total, visit(native.u8(input, i), sqrt_count));
    }
    let distance = option_unwrap_or(math.hypot_int(3, 4), 0);
    if option_unwrap_or(math.integer(42.0f64), 0) != 42 ||
       option_unwrap_or(math.integer(42.5f64), 0) != 0 ||
       option_unwrap_or(math.integer(18446744073709551616.0f64), 0) != 0 ||
       option_unwrap_or(math.truncate_u64(42.5f64), 0) != 42 { return 0; }
    return total + math.bits64(math.pi64()) + math.half_bits(1.0) + math.isqrt(distance);
}
""")
    build("emit-sync --slices", ["freestanding.rv"], "portable.rs")
    (work / "bare.rs").write_text('''#![no_std]
#![forbid(unsafe_code)]
include!("portable.rs");
pub fn check() -> u64 { rustv::rv_checksum(&[3, 4, 5]) }
''')
    for edition in (2018, 2021, 2024):
        subprocess.run(["rustc", f"--edition={edition}", "--crate-type=lib",
                        "-Dwarnings", "bare.rs"], cwd=work, check=True)
    (work / "bare_call.rs").write_text("""
fn main() {
    assert_eq!(bare::check(), 38 + core::f64::consts::PI.to_bits() + 0x3c00);
}
""")
    subprocess.run(["rustc", "--edition=2024", "--extern", "bare=libbare.rlib",
                    "bare_call.rs", "-o", "bare_call"], cwd=work, check=True)
    subprocess.run([work / "bare_call"], check=True)
    for language in ("c", "c++"):
        link(work, "main.c", "demo.a", "host", language)
        subprocess.run([work / "host"], check=True)
        for bad in ["addition", "division"]:
            assert subprocess.run([work / "host", bad]).returncode == -signal.SIGABRT
    for code, expected in ERRORS:
        (work / "wrong.rv").write_text(code)
        for mode in ("build-lib", "emit-header", "emit-sync --slices"):
            build(mode, ["wrong.rv"], "bad.out", expected)
            assert not (work / "bad.out").exists()
    build("emit-header", files, "types.rv", "aliases source")
    build("build", files, "bad.out", "use native requires")
    (work / "wrong.rv").write_text("export fn x() {}")
    build("build", ["wrong.rv"], "bad.out", "export fn requires")
    print(f"{compiler.name} verified C, C++, Rust and no_std interfaces and rejected invalid signatures")
    return header.read_bytes(), slices.read_bytes()


resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    (work / "types.rv").write_text(RECORDS)
    manual = (ROOT / "docs/native.md").read_text()
    snippets = re.findall(r"^```rustv\n([\s\S]*?)^```$", manual, re.M)
    for name, function in (("mapping", "stripe"), ("mixing", "fade")):
        code, = [text for text in snippets if f"export fn {function}(" in text]
        (work / f"{name}.rv").write_text(code)
    (work / "demo.rv").write_text(FUNCTIONS)
    (work / "main.c").write_text(HOST)
    assert len({tests(work, compiler) for compiler in compilers}) == 1
