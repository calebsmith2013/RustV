# SPDX-License-Identifier: GPL-3.0-only
"""Compare std crc with an independent CRC model and system tools.

The Python model shifts each message bit through the register as the
Rocksoft model describes, without lookup tables. Its parameters and check
values come from the CRC RevEng catalogue; the model must reproduce every
check value before it is trusted. zlib, binascii.crc_hqx, gzip, xz, bzip2
and POSIX cksum supply further CRCs computed by separate implementations.
Random custom models cover widths 1 through 64 and every reflection mix.
"""
from pathlib import Path
import binascii
import bz2
import random
import shutil
import subprocess
import tempfile
import zlib

from module_examples import STAGES, SUFFIX

CLIENT = r'''
use std crc;
use std encoding;
use std io;

fn data(text value) -> result<bytes> { if value == "-" { ok(b"") } else { encoding.unhex(value) } }

fn named(text value) -> result<crc.Model> { option_ok_or(crc.model(value), f"no model {value}") }

fn row(text line) -> result<text> {
    let f = text_split(line, "|");
    if f[0] == "sum" { return ok(f"{crc.checksum(named(f[1])?, data(f[2])?)}"); }
    if f[0] == "upd" { return ok(f"{crc.update(named(f[1])?, parse_int(f[2])?, data(f[3])?)}"); }
    if f[0] == "cmb" { return ok(f"{crc.combine(named(f[1])?, parse_int(f[2])?, parse_int(f[3])?, parse_int(f[4])?)}"); }
    if f[0] == "app" {
        return match crc.append(named(f[1])?, data(f[2])?) { ok(out) { ok(encoding.hex(out)) } err(reason) { ok("error") } };
    }
    if f[0] == "ver" { return ok(f"{crc.verify(named(f[1])?, data(f[2])?)}"); }
    if f[0] == "idn" { return ok(text_join(crc.identify(data(f[1])?, parse_int(f[2])?), ",")); }
    if f[0] == "cus" {
        let spec = crc.Params(parse_int(f[1])?, parse_int(f[2])?, parse_int(f[3])?, f[4] == "1", f[5] == "1", parse_int(f[6])?);
        let m = crc.custom("custom", spec)?;
        let value = crc.checksum(m, data(f[7])?);
        return ok(f"{value},{crc.update(m, value, data(f[8])?)}");
    }
    err(f"unknown request {f[0]}")
}

fn main() -> result<unit> {
    loop {
        let some(line) = io.read_line()? else { break; };
        match row(line) {
            ok(out) { print(out); }
            err(problem) { print(f"error: {problem}"); }
        }
    }
    ok(())
}
'''

# name, width, poly, init, refin, refout, xorout, check
CATALOGUE = [
    ("CRC-3/GSM", 3, 0x3, 0x0, False, False, 0x7, 0x4),
    ("CRC-3/ROHC", 3, 0x3, 0x7, True, True, 0x0, 0x6),
    ("CRC-4/G-704", 4, 0x3, 0x0, True, True, 0x0, 0x7),
    ("CRC-4/INTERLAKEN", 4, 0x3, 0xf, False, False, 0xf, 0xb),
    ("CRC-5/EPC-C1G2", 5, 0x09, 0x09, False, False, 0x00, 0x00),
    ("CRC-5/G-704", 5, 0x15, 0x00, True, True, 0x00, 0x07),
    ("CRC-5/USB", 5, 0x05, 0x1f, True, True, 0x1f, 0x19),
    ("CRC-6/CDMA2000-A", 6, 0x27, 0x3f, False, False, 0x00, 0x0d),
    ("CRC-6/CDMA2000-B", 6, 0x07, 0x3f, False, False, 0x00, 0x3b),
    ("CRC-6/DARC", 6, 0x19, 0x00, True, True, 0x00, 0x26),
    ("CRC-6/G-704", 6, 0x03, 0x00, True, True, 0x00, 0x06),
    ("CRC-6/GSM", 6, 0x2f, 0x00, False, False, 0x3f, 0x13),
    ("CRC-7/MMC", 7, 0x09, 0x00, False, False, 0x00, 0x75),
    ("CRC-7/ROHC", 7, 0x4f, 0x7f, True, True, 0x00, 0x53),
    ("CRC-7/UMTS", 7, 0x45, 0x00, False, False, 0x00, 0x61),
    ("CRC-8/AUTOSAR", 8, 0x2f, 0xff, False, False, 0xff, 0xdf),
    ("CRC-8/BLUETOOTH", 8, 0xa7, 0x00, True, True, 0x00, 0x26),
    ("CRC-8/CDMA2000", 8, 0x9b, 0xff, False, False, 0x00, 0xda),
    ("CRC-8/DARC", 8, 0x39, 0x00, True, True, 0x00, 0x15),
    ("CRC-8/DVB-S2", 8, 0xd5, 0x00, False, False, 0x00, 0xbc),
    ("CRC-8/GSM-A", 8, 0x1d, 0x00, False, False, 0x00, 0x37),
    ("CRC-8/GSM-B", 8, 0x49, 0x00, False, False, 0xff, 0x94),
    ("CRC-8/HITAG", 8, 0x1d, 0xff, False, False, 0x00, 0xb4),
    ("CRC-8/I-432-1", 8, 0x07, 0x00, False, False, 0x55, 0xa1),
    ("CRC-8/I-CODE", 8, 0x1d, 0xfd, False, False, 0x00, 0x7e),
    ("CRC-8/LTE", 8, 0x9b, 0x00, False, False, 0x00, 0xea),
    ("CRC-8/MAXIM-DOW", 8, 0x31, 0x00, True, True, 0x00, 0xa1),
    ("CRC-8/MIFARE-MAD", 8, 0x1d, 0xc7, False, False, 0x00, 0x99),
    ("CRC-8/NRSC-5", 8, 0x31, 0xff, False, False, 0x00, 0xf7),
    ("CRC-8/OPENSAFETY", 8, 0x2f, 0x00, False, False, 0x00, 0x3e),
    ("CRC-8/ROHC", 8, 0x07, 0xff, True, True, 0x00, 0xd0),
    ("CRC-8/SAE-J1850", 8, 0x1d, 0xff, False, False, 0xff, 0x4b),
    ("CRC-8/SMBUS", 8, 0x07, 0x00, False, False, 0x00, 0xf4),
    ("CRC-8/TECH-3250", 8, 0x1d, 0xff, True, True, 0x00, 0x97),
    ("CRC-8/WCDMA", 8, 0x9b, 0x00, True, True, 0x00, 0x25),
    ("CRC-10/ATM", 10, 0x233, 0x000, False, False, 0x000, 0x199),
    ("CRC-10/CDMA2000", 10, 0x3d9, 0x3ff, False, False, 0x000, 0x233),
    ("CRC-10/GSM", 10, 0x175, 0x000, False, False, 0x3ff, 0x12a),
    ("CRC-11/FLEXRAY", 11, 0x385, 0x01a, False, False, 0x000, 0x5a3),
    ("CRC-11/UMTS", 11, 0x307, 0x000, False, False, 0x000, 0x061),
    ("CRC-12/CDMA2000", 12, 0xf13, 0xfff, False, False, 0x000, 0xd4d),
    ("CRC-12/DECT", 12, 0x80f, 0x000, False, False, 0x000, 0xf5b),
    ("CRC-12/GSM", 12, 0xd31, 0x000, False, False, 0xfff, 0xb34),
    ("CRC-12/UMTS", 12, 0x80f, 0x000, False, True, 0x000, 0xdaf),
    ("CRC-13/BBC", 13, 0x1cf5, 0x0000, False, False, 0x0000, 0x04fa),
    ("CRC-14/DARC", 14, 0x0805, 0x0000, True, True, 0x0000, 0x082d),
    ("CRC-14/GSM", 14, 0x202d, 0x0000, False, False, 0x3fff, 0x30ae),
    ("CRC-15/CAN", 15, 0x4599, 0x0000, False, False, 0x0000, 0x059e),
    ("CRC-15/MPT1327", 15, 0x6815, 0x0000, False, False, 0x0001, 0x2566),
    ("CRC-16/ARC", 16, 0x8005, 0x0000, True, True, 0x0000, 0xbb3d),
    ("CRC-16/CDMA2000", 16, 0xc867, 0xffff, False, False, 0x0000, 0x4c06),
    ("CRC-16/CMS", 16, 0x8005, 0xffff, False, False, 0x0000, 0xaee7),
    ("CRC-16/DDS-110", 16, 0x8005, 0x800d, False, False, 0x0000, 0x9ecf),
    ("CRC-16/DECT-R", 16, 0x0589, 0x0000, False, False, 0x0001, 0x007e),
    ("CRC-16/DECT-X", 16, 0x0589, 0x0000, False, False, 0x0000, 0x007f),
    ("CRC-16/DNP", 16, 0x3d65, 0x0000, True, True, 0xffff, 0xea82),
    ("CRC-16/EN-13757", 16, 0x3d65, 0x0000, False, False, 0xffff, 0xc2b7),
    ("CRC-16/GENIBUS", 16, 0x1021, 0xffff, False, False, 0xffff, 0xd64e),
    ("CRC-16/GSM", 16, 0x1021, 0x0000, False, False, 0xffff, 0xce3c),
    ("CRC-16/IBM-3740", 16, 0x1021, 0xffff, False, False, 0x0000, 0x29b1),
    ("CRC-16/IBM-SDLC", 16, 0x1021, 0xffff, True, True, 0xffff, 0x906e),
    ("CRC-16/ISO-IEC-14443-3-A", 16, 0x1021, 0xc6c6, True, True, 0x0000, 0xbf05),
    ("CRC-16/KERMIT", 16, 0x1021, 0x0000, True, True, 0x0000, 0x2189),
    ("CRC-16/LJ1200", 16, 0x6f63, 0x0000, False, False, 0x0000, 0xbdf4),
    ("CRC-16/M17", 16, 0x5935, 0xffff, False, False, 0x0000, 0x772b),
    ("CRC-16/MAXIM-DOW", 16, 0x8005, 0x0000, True, True, 0xffff, 0x44c2),
    ("CRC-16/MCRF4XX", 16, 0x1021, 0xffff, True, True, 0x0000, 0x6f91),
    ("CRC-16/MODBUS", 16, 0x8005, 0xffff, True, True, 0x0000, 0x4b37),
    ("CRC-16/NRSC-5", 16, 0x080b, 0xffff, True, True, 0x0000, 0xa066),
    ("CRC-16/OPENSAFETY-A", 16, 0x5935, 0x0000, False, False, 0x0000, 0x5d38),
    ("CRC-16/OPENSAFETY-B", 16, 0x755b, 0x0000, False, False, 0x0000, 0x20fe),
    ("CRC-16/PROFIBUS", 16, 0x1dcf, 0xffff, False, False, 0xffff, 0xa819),
    ("CRC-16/RIELLO", 16, 0x1021, 0xb2aa, True, True, 0x0000, 0x63d0),
    ("CRC-16/SPI-FUJITSU", 16, 0x1021, 0x1d0f, False, False, 0x0000, 0xe5cc),
    ("CRC-16/T10-DIF", 16, 0x8bb7, 0x0000, False, False, 0x0000, 0xd0db),
    ("CRC-16/TELEDISK", 16, 0xa097, 0x0000, False, False, 0x0000, 0x0fb3),
    ("CRC-16/TMS37157", 16, 0x1021, 0x89ec, True, True, 0x0000, 0x26b1),
    ("CRC-16/UMTS", 16, 0x8005, 0x0000, False, False, 0x0000, 0xfee8),
    ("CRC-16/USB", 16, 0x8005, 0xffff, True, True, 0xffff, 0xb4c8),
    ("CRC-16/XMODEM", 16, 0x1021, 0x0000, False, False, 0x0000, 0x31c3),
    ("CRC-17/CAN-FD", 17, 0x1685b, 0x00000, False, False, 0x00000, 0x04f03),
    ("CRC-21/CAN-FD", 21, 0x102899, 0x000000, False, False, 0x000000, 0x0ed841),
    ("CRC-24/BLE", 24, 0x00065b, 0x555555, True, True, 0x000000, 0xc25a56),
    ("CRC-24/FLEXRAY-A", 24, 0x5d6dcb, 0xfedcba, False, False, 0x000000, 0x7979bd),
    ("CRC-24/FLEXRAY-B", 24, 0x5d6dcb, 0xabcdef, False, False, 0x000000, 0x1f23b8),
    ("CRC-24/INTERLAKEN", 24, 0x328b63, 0xffffff, False, False, 0xffffff, 0xb4f3e6),
    ("CRC-24/LTE-A", 24, 0x864cfb, 0x000000, False, False, 0x000000, 0xcde703),
    ("CRC-24/LTE-B", 24, 0x800063, 0x000000, False, False, 0x000000, 0x23ef52),
    ("CRC-24/OPENPGP", 24, 0x864cfb, 0xb704ce, False, False, 0x000000, 0x21cf02),
    ("CRC-24/OS-9", 24, 0x800063, 0xffffff, False, False, 0xffffff, 0x200fa5),
    ("CRC-30/CDMA", 30, 0x2030b9c7, 0x3fffffff, False, False, 0x3fffffff, 0x04c34abf),
    ("CRC-31/PHILIPS", 31, 0x04c11db7, 0x7fffffff, False, False, 0x7fffffff, 0x0ce9e46c),
    ("CRC-32/AIXM", 32, 0x814141ab, 0x00000000, False, False, 0x00000000, 0x3010bf7f),
    ("CRC-32/AUTOSAR", 32, 0xf4acfb13, 0xffffffff, True, True, 0xffffffff, 0x1697d06a),
    ("CRC-32/BASE91-D", 32, 0xa833982b, 0xffffffff, True, True, 0xffffffff, 0x87315576),
    ("CRC-32/BZIP2", 32, 0x04c11db7, 0xffffffff, False, False, 0xffffffff, 0xfc891918),
    ("CRC-32/CD-ROM-EDC", 32, 0x8001801b, 0x00000000, True, True, 0x00000000, 0x6ec2edc4),
    ("CRC-32/CKSUM", 32, 0x04c11db7, 0x00000000, False, False, 0xffffffff, 0x765e7680),
    ("CRC-32/ISCSI", 32, 0x1edc6f41, 0xffffffff, True, True, 0xffffffff, 0xe3069283),
    ("CRC-32/ISO-HDLC", 32, 0x04c11db7, 0xffffffff, True, True, 0xffffffff, 0xcbf43926),
    ("CRC-32/JAMCRC", 32, 0x04c11db7, 0xffffffff, True, True, 0x00000000, 0x340bc6d9),
    ("CRC-32/MEF", 32, 0x741b8cd7, 0xffffffff, True, True, 0x00000000, 0xd2c22f51),
    ("CRC-32/MPEG-2", 32, 0x04c11db7, 0xffffffff, False, False, 0x00000000, 0x0376e6e7),
    ("CRC-32/XFER", 32, 0x000000af, 0x00000000, False, False, 0x00000000, 0xbd0be338),
    ("CRC-40/GSM", 40, 0x0004820009, 0x0000000000, False, False, 0xffffffffff, 0xd4164fc646),
    ("CRC-64/ECMA-182", 64, 0x42f0e1eba9ea3693, 0x0000000000000000, False, False, 0x0000000000000000, 0x6c40df5f0b497347),
    ("CRC-64/GO-ISO", 64, 0x000000000000001b, 0xffffffffffffffff, True, True, 0xffffffffffffffff, 0xb90956c775a41001),
    ("CRC-64/MS", 64, 0x259c84cba6426349, 0xffffffffffffffff, True, True, 0x0000000000000000, 0x75d4b74f024eceea),
    ("CRC-64/NVME", 64, 0xad93d23594c93659, 0xffffffffffffffff, True, True, 0xffffffffffffffff, 0xae8b14860a799888),
    ("CRC-64/WE", 64, 0x42f0e1eba9ea3693, 0xffffffffffffffff, False, False, 0xffffffffffffffff, 0x62ec59e3f1a4f00a),
    ("CRC-64/XZ", 64, 0x42f0e1eba9ea3693, 0xffffffffffffffff, True, True, 0xffffffffffffffff, 0x995dc9bbdf1939fa),
]
MODELS = {m[0]: m for m in CATALOGUE}


def reflect(value, width):
    return int(format(value, f"0{width}b")[::-1], 2)


def register(model, start, data):
    """Shift each message bit through an unreflected register."""
    _, width, poly, _, refin, _, _, _ = model
    top, mask, reg = 1 << (width - 1), (1 << width) - 1, start
    for byte in data:
        if refin:
            byte = reflect(byte, 8)
        for i in range(7, -1, -1):
            feedback = bool(reg & top) ^ ((byte >> i) & 1)
            reg = (reg << 1) & mask
            if feedback:
                reg ^= poly
    return reg


def finish(model, reg):
    return (reflect(reg, model[1]) if model[5] else reg) ^ model[6]


def unfinish(model, value):
    reg = (value ^ model[6]) & ((1 << model[1]) - 1)
    return reflect(reg, model[1]) if model[5] else reg


def crc(model, data):
    return finish(model, register(model, model[3], data))


def update(model, previous, data):
    return finish(model, register(model, unfinish(model, previous), data))


def tail(model, value):
    size = model[1] // 8
    return value.to_bytes(size, "little" if model[5] else "big")


def octets(rng, limit):
    return rng.randbytes(rng.randrange(limit + 1))


def hx(data):
    return data.hex() or "-"


def external(rng, folder):
    """CRCs from other implementations, as (model, data, value, source)."""
    out = []
    for _ in range(200):
        data = octets(rng, 400)
        out.append(("CRC-32/ISO-HDLC", data, zlib.crc32(data), "zlib"))
        for name, init, flip in (("CRC-16/XMODEM", 0, 0), ("CRC-16/IBM-3740", 0xffff, 0),
                                 ("CRC-16/SPI-FUJITSU", 0x1d0f, 0), ("CRC-16/GSM", 0, 0xffff),
                                 ("CRC-16/GENIBUS", 0xffff, 0xffff)):
            out.append((name, data, binascii.crc_hqx(data, init) ^ flip, "binascii"))
    for _ in range(20):
        data = octets(rng, 3000)
        packed = subprocess.run(["gzip", "-c", "-n"], input=data, capture_output=True, check=True).stdout
        out.append(("CRC-32/ISO-HDLC", data, int.from_bytes(packed[-8:-4], "little"), "gzip"))
        if data:
            # A one-block bzip2 stream stores the block CRC after the magic.
            block = bz2.compress(data)
            out.append(("CRC-32/BZIP2", data, int.from_bytes(block[10:14], "big"), "bzip2"))
        length = len(data).to_bytes(8, "little").rstrip(b"\0")
        printed = subprocess.run(["cksum"], input=data, capture_output=True, check=True).stdout.split()
        out.append(("CRC-32/CKSUM", data + length, int(printed[0]), "cksum"))
    if shutil.which("xz"):
        for _ in range(10):
            data = octets(rng, 3000)
            for check, name in (("crc32", "CRC-32/ISO-HDLC"), ("crc64", "CRC-64/XZ")):
                path = folder / "sample.xz"
                path.write_bytes(subprocess.run(["xz", "-c", f"--check={check}"], input=data,
                                                capture_output=True, check=True).stdout)
                listing = subprocess.run(["xz", "--robot", "-lvv", path], capture_output=True, check=True,
                                         encoding="utf-8").stdout.splitlines()
                blocks = [line.split("\t") for line in listing if line.startswith("block\t")]
                if not data:
                    continue
                assert len(blocks) == 1, listing
                out.append((name, data, int(blocks[0][10], 16), "xz"))
    return out


def test(folder):
    for model in CATALOGUE:
        assert crc(model, b"123456789") == model[7], model[0]
    rng = random.Random(0x04c11db7)
    rows, expected = [], []

    def ask(row, answer):
        rows.append(row)
        expected.append(answer)

    sources = {}
    for name, data, value, source in external(rng, folder):
        assert crc(MODELS[name], data) == value, (source, name, data.hex())
        sources[source] = sources.get(source, 0) + 1
        ask(f"sum|{name}|{hx(data)}", str(value))
    for model in CATALOGUE:
        name, width = model[0], model[1]
        for _ in range(12):
            a, b = octets(rng, 90), octets(rng, 90)
            first, second, whole = crc(model, a), crc(model, b), crc(model, a + b)
            ask(f"sum|{name}|{hx(a + b)}", str(whole))
            ask(f"upd|{name}|{first}|{hx(b)}", str(whole))
            ask(f"cmb|{name}|{first}|{second}|{len(b)}", str(whole))
            # update starts from any width-bit value.
            start = rng.getrandbits(width)
            ask(f"upd|{name}|{start}|{hx(b)}", str(update(model, start, b)))
        for _ in range(3):
            data = octets(rng, 40)
            if width % 8:
                ask(f"app|{name}|{hx(data)}", "error")
                ask(f"ver|{name}|{hx(data)}", "false")
                continue
            framed = data + tail(model, crc(model, data))
            ask(f"app|{name}|{hx(data)}", framed.hex())
            ask(f"ver|{name}|{hx(framed)}", "true")
            broken = bytearray(framed)
            broken[rng.randrange(len(broken))] ^= 1 << rng.randrange(8)
            ask(f"ver|{name}|{hx(bytes(broken))}", "false")
    # Long messages combine as zlib and binascii compute them.
    for _ in range(4):
        a, b = rng.randbytes(rng.randrange(1 << 22)), rng.randbytes(rng.randrange(1 << 23))
        ask(f"cmb|CRC-32/ISO-HDLC|{zlib.crc32(a)}|{zlib.crc32(b)}|{len(b)}", str(zlib.crc32(a + b)))
        ask(f"cmb|CRC-16/XMODEM|{binascii.crc_hqx(a, 0)}|{binascii.crc_hqx(b, 0)}|{len(b)}",
            str(binascii.crc_hqx(a + b, 0)))
    customs = 0
    for _ in range(1500):
        width = rng.choice([rng.randrange(1, 65), 8, 16, 32, 64])
        model = ("custom", width, rng.getrandbits(width), rng.getrandbits(width), rng.random() < 0.5,
                 rng.random() < 0.5, rng.getrandbits(width), 0)
        a, b = octets(rng, 60), octets(rng, 20)
        value = crc(model, a)
        flags = f"{int(model[4])}|{int(model[5])}"
        ask(f"cus|{width}|{model[2]}|{model[3]}|{flags}|{model[6]}|{hx(a)}|{hx(b)}",
            f"{value},{update(model, value, b)}")
        customs += 1
    for _ in range(40):
        data = octets(rng, 24)
        value = crc(rng.choice(CATALOGUE), data) if rng.random() < 0.8 else rng.getrandbits(16)
        names = [m[0] for m in CATALOGUE if crc(m, data) == value]
        ask(f"idn|{hx(data)}|{value}", ",".join(names))
    source = folder / "crc.rv"
    program = folder / ("crc" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    request = "".join(row + "\n" for row in rows)
    for driver in STAGES:
        subprocess.run([driver, "build", "-O", source, "-o", program], check=True, timeout=300)
        output = subprocess.check_output([program], input=request, encoding="utf-8", timeout=600).splitlines()
        assert len(output) == len(rows), (driver.name, len(output), len(rows))
        for row, line, answer in zip(rows, output, expected):
            assert line == answer, (driver.name, row[:200], line, answer)
        print(driver.name, len(rows), "requests matched:", len(CATALOGUE), "catalogue models,", customs,
              "custom models,", ", ".join(f"{count} {name}" for name, count in sorted(sources.items())))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
