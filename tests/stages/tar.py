# SPDX-License-Identifier: GPL-3.0-only
"""Compare std tar with Python's tarfile and GNU tar on every compiler stage.

Python's tarfile writes ustar, GNU and pax archives with random members, and
GNU tar archives a real directory in each of its formats. The client prints
what std tar reads, follows every link and writes the archive again. The new
archive must read back the same in tarfile, match tarfile's ustar bytes when
ustar can hold the members, and extract with GNU tar.
"""
import io
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import tarfile
import tempfile

from module_examples import STAGES, SUFFIX, run

CLIENT = r'''
use std encoding;
use std io;
use std tar;

fn main() -> result<unit> {
    loop {
        let some(row) = io.read_line()? else { break; };
        match tar.parse(encoding.unhex(row)?) {
            ok(archive) {
                let mut parts = ["ok"];
                for e in tar.entries(archive) {
                    let content = if let ok(data) = tar.read(archive, e.name) { encoding.hex(data) } else { "-" };
                    push(parts, text_join([e.kind, e.name, f"{e.mode}", f"{e.uid}", f"{e.gid}", f"{e.size}",
                        f"{e.modified}", e.link, e.user, e.group, f"{e.major}", f"{e.minor}", content], "\t"));
                }
                push(parts, "C " + text_join(tar.children(archive, "/"), "\t"));
                push(parts, "E " + encoding.hex(tar.encode(tar.members(archive))?));
                print(text_join(parts, "|"));
            }
            err(problem) { print("error"); }
        }
    }
    ok(())
}
'''

KINDS = {tarfile.REGTYPE: "file", tarfile.AREGTYPE: "file", tarfile.CONTTYPE: "file",
         tarfile.LNKTYPE: "hardlink", tarfile.SYMTYPE: "symlink", tarfile.CHRTYPE: "character",
         tarfile.BLKTYPE: "block", tarfile.DIRTYPE: "directory", tarfile.FIFOTYPE: "fifo"}
FLAGS = {"file": tarfile.REGTYPE, "hardlink": tarfile.LNKTYPE, "symlink": tarfile.SYMTYPE,
         "character": tarfile.CHRTYPE, "block": tarfile.BLKTYPE, "directory": tarfile.DIRTYPE,
         "fifo": tarfile.FIFOTYPE}


def clean(name):
    parts = [p for p in name.split("/") if p not in ("", ".")]
    assert ".." not in parts and not name.startswith("/"), name
    return "/".join(parts)


def members(data):
    """(entry fields, data) for each member, read by tarfile."""
    out = []
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        for m in archive.getmembers():
            name = clean(m.name)
            kind = KINDS[m.type]
            if name == "" and kind == "directory":
                continue
            device = kind in ("character", "block")
            link = clean(m.linkname) if kind == "hardlink" else m.linkname if kind == "symlink" else ""
            body = archive.extractfile(m).read() if kind == "file" else b""
            out.append(((kind, name, m.mode & 0o7777, m.uid, m.gid, len(body), int(m.mtime), link,
                         m.uname, m.gname, m.devmajor if device else 0, m.devminor if device else 0), body))
    return out


def resolve(items, name, hops=0):
    """Independent link resolution: the last member with a name wins, symbolic
    links are followed in every component and hard links by member name."""
    index = {fields[1]: (fields, body) for fields, body in items}
    while True:
        parts, done, i = [p for p in name.split("/") if p not in ("", ".")], [], 0
        while i < len(parts):
            if parts[i] == "..":
                if not done:
                    return None
                done.pop()
                i += 1
                continue
            done.append(parts[i])
            entry = index.get("/".join(done))
            if entry and entry[0][0] == "symlink":
                hops += 1
                if hops > 32:
                    return None
                target = entry[0][7]
                base = "" if target.startswith("/") else "/".join(done[:-1])
                parts = [p for p in (base + "/" + target + "/" + "/".join(parts[i + 1:])).split("/") if p not in ("", ".")]
                done, i = [], 0
                continue
            i += 1
        entry = index.get("/".join(done))
        if entry is None:
            return None
        if entry[0][0] == "file":
            return entry[1]
        if entry[0][0] != "hardlink":
            return None
        hops += 1
        if hops > 32:
            return None
        name = entry[0][7]


def children(items):
    out = []
    for fields, _ in items:
        first = fields[1].split("/")[0]
        if first not in out:
            out.append(first)
    return out


def model(items):
    rows = ["ok"]
    for fields, body in items:
        content = resolve(items, fields[1])
        rows.append("\t".join(str(f) for f in fields) + "\t" + ("-" if content is None else content.hex()))
    rows.append("C " + "\t".join(children(items)))
    return rows


def ustar(items):
    """tarfile's ustar bytes for the members, or None when ustar cannot hold them."""
    buffer = io.BytesIO()
    try:
        with tarfile.open(fileobj=buffer, mode="w", format=tarfile.USTAR_FORMAT, encoding="utf-8") as archive:
            for (kind, name, mode, uid, gid, size, mtime, link, user, group, major, minor), body in items:
                info = tarfile.TarInfo(name)
                info.type, info.mode, info.uid, info.gid, info.size, info.mtime = FLAGS[kind], mode, uid, gid, size, mtime
                info.linkname, info.uname, info.gname, info.devmajor, info.devminor = link, user, group, major, minor
                archive.addfile(info, io.BytesIO(body) if kind == "file" else None)
    except ValueError:
        return None
    # tarfile silently truncates user and group names longer than 32 bytes.
    return buffer.getvalue() if members(buffer.getvalue()) == items else None


def random_archive(rng, style):
    words = ["etc", "bin", "init.d", "lib", "modules", "fonts", "ü", "a" * 60, "b" * 99, "c" * 120, "x"]
    fmt = [tarfile.USTAR_FORMAT, tarfile.GNU_FORMAT, tarfile.PAX_FORMAT][style]
    buffer = io.BytesIO()
    names = []
    with tarfile.open(fileobj=buffer, mode="w", format=fmt, encoding="utf-8") as archive:
        for _ in range(rng.randrange(0, 12)):
            depth = rng.randrange(1, 5)
            name = "/".join(rng.choice(words[:6] if style == 0 else words) for _ in range(depth))
            if rng.random() < 0.2:
                name = "./" + name
            kind = rng.choice(["file", "file", "file", "directory", "symlink", "hardlink", "character", "fifo"])
            if kind == "hardlink" and not names:
                kind = "file"
            info = tarfile.TarInfo(name)
            info.type = FLAGS[kind]
            info.mode = rng.choice([0o644, 0o755, 0o4755, 0o600])
            info.uid = rng.choice([0, 1000, 65534] + ([3000000] if style else []))
            info.gid = rng.choice([0, 100, 65534])
            info.mtime = rng.choice([0, 1700000000, 2 ** 33 - 1] + ([2 ** 34] if style else []))
            info.uname = rng.choice(["", "root", "user"] + (["u" * 40] if style else []))
            info.gname = rng.choice(["", "wheel"])
            body = b""
            if kind == "file":
                body = bytes(rng.randrange(256) for _ in range(rng.choice([0, 1, 511, 512, 513, rng.randrange(2000)])))
                info.size = len(body)
            elif kind == "symlink":
                info.linkname = rng.choice(["../" + rng.choice(names or ["etc"]), "/" + rng.choice(names or ["bin"]),
                                            rng.choice(names or ["x"]).split("/")[-1], "missing", "l" * 130 if style else "l"])
            elif kind == "hardlink":
                info.linkname = rng.choice(names)
            elif kind == "character":
                info.devmajor, info.devminor = rng.randrange(256), rng.randrange(256)
            try:
                archive.addfile(info, io.BytesIO(body) if kind == "file" else None)
            except ValueError:
                continue
            names.append(clean(name))
    return buffer.getvalue()


def gnu_archives(folder):
    tree = folder / "tree"
    (tree / "etc" / "init.d").mkdir(parents=True)
    (tree / "bin").mkdir()
    (tree / "etc" / "motd").write_bytes(b"hello\n")
    (tree / "etc" / "init.d" / "rcS").write_bytes(b"#!/bin/sh\nmount -a\n")
    os.symlink("../etc/motd", tree / "bin" / "motd")
    os.link(tree / "etc" / "motd", tree / "etc" / "issue")
    (tree / "empty").write_bytes(b"")
    (tree / "big").write_bytes(bytes(range(256)) * 9)
    deep = tree / ("d" * 60) / ("e" * 60)
    deep.mkdir(parents=True)
    (deep / ("f" * 90)).write_bytes(b"deep\n")
    out = []
    for fmt in ("gnu", "oldgnu", "posix", "ustar", "v7"):
        target = folder / f"{fmt}.tar"
        # V7 has no prefix field, so it gets the short paths only.
        paths = ["./etc", "./bin", "./big", "./empty"] if fmt == "v7" else ["."]
        subprocess.run(["tar", f"--format={fmt}", "--sort=name", "-cf", target, "-C", tree] + paths, check=True)
        out.append((fmt, target.read_bytes()))
    shutil.rmtree(tree)
    (folder / "tree").mkdir()
    return out


def invalid(rng):
    def archive(*infos):
        buffer = io.BytesIO()
        with tarfile.open(fileobj=buffer, mode="w", format=tarfile.USTAR_FORMAT) as t:
            for info, body in infos:
                t.addfile(info, io.BytesIO(body) if body is not None else None)
        return bytearray(buffer.getvalue())

    def info(name, kind=tarfile.REGTYPE, size=0, link=""):
        i = tarfile.TarInfo(name)
        i.type, i.size, i.linkname = kind, size, link
        return i

    def checksum(block):
        block[148:156] = b"        "
        block[148:155] = b"%06o\0" % sum(block[:512])
        return block

    good = archive((info("a", size=3), b"abc"))
    bad = bytearray(good)
    bad[148] ^= 1
    yield bytes(bad)                                                  # checksum
    yield bytes(good[:514])                                           # truncated data
    for name in ("/abs", "a/../../b", "..", "..\\outside", "safe\\..\\outside",
                 "C:outside", "./C:/outside"):
        yield bytes(_rename(good, name, checksum))                    # unsafe names
    for key in ("path", "linkpath", "uname", "gname"):
        pax = io.BytesIO()
        with tarfile.open(fileobj=pax, mode="w", format=tarfile.PAX_FORMAT) as writer:
            entry = info("safe", tarfile.SYMTYPE if key == "linkpath" else tarfile.REGTYPE,
                         0 if key == "linkpath" else 1, "target")
            entry.pax_headers = {key: "safe\0hidden"}
            writer.addfile(entry, None if key == "linkpath" else io.BytesIO(b"x"))
        yield pax.getvalue()                                           # NUL in a pax text field
    for flag in (b"S", b"V", b"Z"):
        block = bytearray(good)
        block[156:157] = flag
        yield bytes(checksum(block))                                  # unsupported types
    block = bytearray(good)
    block[156:157] = b"5"
    yield bytes(checksum(block))                                      # a directory with data
    block = bytearray(good)
    block[124:136] = b"0000000000x\0"
    yield bytes(checksum(block))                                      # bad octal digit
    block = bytearray(good)
    block[124:136] = b"\xff" * 12
    yield bytes(checksum(block))                                      # negative base-256
    yield bytes(archive((info("s", tarfile.SYMTYPE), None)))          # symlink without a target
    pax = b"30 path=" + b"p" * 20 + b"\n"
    yield bytes(archive((info("././@PaxHeader", tarfile.XHDTYPE, len(pax)), pax), (info("a", size=3), b"abc")))
    pax = b"x path=a\n"
    yield bytes(archive((info("././@PaxHeader", tarfile.XHDTYPE, len(pax)), pax), (info("a", size=3), b"abc")))
    pax = b"28 GNU.sparse.major=1\n"
    yield bytes(archive((info("././@PaxHeader", tarfile.XHDTYPE, len(pax)), pax), (info("a", size=3), b"abc")))


def _rename(good, name, checksum):
    block = bytearray(good)
    block[0:100] = name.encode().ljust(100, b"\0")
    return checksum(block)


def test(folder):
    rng = random.Random(0x7573746172)
    source = folder / "tar.rv"
    program = folder / ("tar" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    cases = [random_archive(rng, k % 3) for k in range(240)]
    native = gnu_archives(folder)
    cases += [data for _, data in native]
    bad = list(invalid(rng))
    rows = "".join(data.hex() + "\n" for data in cases + bad)
    for driver in STAGES:
        subprocess.run([driver, "build", source, "-o", program], check=True, timeout=300)
        output = subprocess.check_output([program], input=rows, encoding="utf-8", timeout=300).splitlines()
        assert len(output) == len(cases) + len(bad), (driver.name, len(output))
        exact = 0
        for data, line in zip(cases, output):
            parts = line.split("|")
            items = members(data)
            assert parts[:-1] == model(items), (driver.name, data[:600].hex(), model(items), parts[:-1])
            written = bytes.fromhex(parts[-1][2:])
            assert members(written) == items, (driver.name, data[:600].hex())
            if len(items) and exact < 40:
                listing = folder / "listing.tar"
                listing.write_bytes(written)
                names = subprocess.check_output(["tar", "-tf", listing], encoding="utf-8").splitlines()
                assert len(names) == len(items), (driver.name, names, items)
            reference = ustar(items)
            if reference is not None:
                assert reference[:len(written)] == written and not reference[len(written):].strip(b"\0"), \
                    (driver.name, data[:600].hex())
                exact += 1
        for data, line in zip(bad, output[len(cases):]):
            assert line == "error", (driver.name, data[:600].hex(), line)
        # GNU tar extracts what std tar writes for its own archives.
        for (fmt, data), line in zip(native, output[len(cases) - len(native):len(cases)]):
            written = folder / "written.tar"
            written.write_bytes(bytes.fromhex(line.split("|")[-1][2:]))
            target = folder / "tree"
            shutil.rmtree(target)
            target.mkdir()
            subprocess.run(["tar", "-xf", written, "-C", target], check=True)
            assert (target / "etc" / "issue").read_bytes() == b"hello\n", fmt
            assert os.readlink(target / "bin" / "motd") == "../etc/motd", fmt
            assert (target / "big").read_bytes() == bytes(range(256)) * 9, fmt
        print(driver.name, len(cases), "archives matched,", exact, "byte for byte,",
              "GNU formats", ", ".join(fmt for fmt, _ in native), "and", len(bad), "invalid archives were rejected")


def guide(folder):
    """Every example in the guide prints the output shown after it."""
    doc = (Path(__file__).resolve().parents[2] / "docs/api/tar.md").read_text(encoding="utf-8")
    pairs = re.findall(r"^```rustv\n(.*?)^```\n\n```text\n(.*?)^```$", doc, re.M | re.S)
    assert len(pairs) == 2, len(pairs)
    source = folder / "guide.rv"
    for example, expected in pairs:
        source.write_text(example, encoding="utf-8")
        for driver in STAGES:
            assert run(folder, source, driver) == expected, (driver.name, example)
    print(len(pairs), "guide examples matched on", len(STAGES), "stages")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
        guide(Path(tmp).resolve())
