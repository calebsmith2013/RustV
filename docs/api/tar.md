# Read and write tar archives in memory

Import `use std tar;` to read a tar archive held in memory and to write one. A plain ustar archive is a common initial RAM disk for hobby kernels: a loader such as GRUB or Limine places it in memory as a module, and the kernel walks its 512-byte headers without a decompressor. Use this module to check such an image, to look up files the way the kernel will and to build reproducible images in tests. The [module is written in RustV](../../core/tar/tar.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly. To write a Zstandard-compressed archive straight to disk, use [`std archive`](archive.md) instead.

Reading accepts POSIX ustar and pax archives, GNU archives with long-name records and base-256 numbers, and old V7 archives, as written by GNU tar, bsdtar and Python's `tarfile`. Writing produces ustar headers. A name longer than 100 bytes is split at a slash into the 155-byte prefix field when possible. A pax extended header is added only for a value that ustar cannot hold, such as a longer name or link target, a user or group name over 32 bytes, an ID of 2,097,152 or more or a time after the year 2242. The archive ends with two zero blocks and is not padded to a 10 KiB record.

## Read an initial RAM disk

Member names are relative paths without `.` or empty components. `find`, `read` and `children` also accept a leading `/` and `./`, so a kernel's absolute paths work directly. The example writes the archive first so it runs anywhere. In a real tool, read the file with [`fs.read_bounded`](fs.md#compare-whole-file-reads).

```rustv
use std tar;
use std bytes;
use std encoding;

fn main() -> result<unit> {
    let image = tar.encode([tar.directory("etc"), tar.file("etc/hostname", b"rustv"),
        tar.file("bin/busybox", hex"7f454c46"), tar.symlink("bin/sh", "busybox"),
        tar.symlink("etc/mtab", "/proc/mounts"), tar.file("lib/modules/virtio_blk.ko", b"module")])?;

    let initrd = tar.parse(image)?;
    for e in tar.entries(initrd) {
        print(f"{e.kind} {e.name} {e.size}");
    }
    print(encoding.text(tar.read(initrd, "/etc/hostname")?)?);
    let shell = tar.read(initrd, "bin/sh")?;
    print(f"/bin/sh leads to {bytes.len(shell)} bytes");
    print(text_join(tar.children(initrd, "/"), " "));
    print(text_join(tar.children(initrd, "lib"), " "));
    let mtab = option_ok_or(tar.find(initrd, "etc/mtab"), "no mtab")?;
    let outside = tar.read(initrd, "etc/mtab");
    print(f"{mtab.name} -> {mtab.link}, readable: {!is_err(outside)}");
    ok(())
}
```

```text
directory etc 0
file etc/hostname 5
file bin/busybox 4
symlink bin/sh 0
symlink etc/mtab 0
file lib/modules/virtio_blk.ko 6
rustv
/bin/sh leads to 4 bytes
etc bin lib
lib/modules
etc/mtab -> /proc/mounts, readable: false
```

The link to `/proc/mounts` points outside the archive, so `read` returns an error while `find` still reports the link itself.

### `tar.parse`

`parse(bytes data) -> result<tar.Archive>` checks every header checksum, number and name and keeps the archive bytes for `read`. The archive ends at the first zero block, at the end of the data or at a final block shorter than 512 bytes. It rejects absolute names, names containing `..`, backslashes, drive prefixes, NUL bytes in member names, links, user names or group names, names or values that are not UTF-8, member data that runs past the end, directories and other non-files that claim data, links without a target, negative base-256 numbers, malformed pax records and sparse, volume-label and unknown member types. The root directory `./` is skipped.

### `tar.entries`

`entries(tar.Archive archive) -> list<tar.Entry>` lists every member in archive order, including repeated names.

### `tar.read`

`read(tar.Archive archive, text name) -> result<bytes>` returns the data of a file. When a name occurs more than once, the last member wins, as when tar extracts the archive. Symbolic links are followed in every component, relative to the directory that holds the link or from the archive root for an absolute target, and hard links by member name, up to 32 links in total. A missing member, a directory, a device, a link loop or a target that leaves the archive root is an error.

### `tar.children`

`children(tar.Archive archive, text directory) -> list<text>` lists the members directly inside a directory in archive order. Directories that only appear as part of longer names are included. Use `/` or an empty name for the root.

### `tar.find`

`find(tar.Archive archive, text name) -> option<tar.Entry>` returns the last member with the name without following links.

## Write a reproducible archive

`encode` writes members in the order given. Times, owners and modes come from each entry, so the same members always produce the same bytes. `file`, `directory` and `symlink` fill in common modes, owner 0 and time 0.

```rustv
use std tar;
use std bytes;

fn main() -> result<unit> {
    let script = b"#!/bin/sh\nexec /bin/sh\n";
    let init = tar.Member(tar.Entry("init", "file", 493, 0, 0, bytes.len(script), 0, "", "root", "root", 0, 0), script);
    let console = tar.Member(tar.Entry("dev/console", "character", 384, 0, 0, 0, 0, "", "root", "root", 5, 1), b"");
    let image = tar.encode([tar.directory("dev"), console, init, tar.directory("bin"),
        tar.file("bin/busybox", hex"7f454c46"), tar.symlink("bin/sh", "busybox")])?;
    print(f"{bytes.len(image)} bytes");

    let again = tar.encode(tar.members(tar.parse(image)?))?;
    print(f"unchanged after reading: {again == image}");
    let escape = tar.encode([tar.file("../escape", b"")]);
    print(f"parent directory rejected: {is_err(escape)}");
    ok(())
}
```

```text
5120 bytes
unchanged after reading: true
parent directory rejected: true
```

GNU tar lists the image with `tar -tvf` and unpacks it, though creating the console device needs root.

### `tar.encode`

`encode(list<tar.Member> members) -> result<bytes>` writes an archive of at most 128 MiB. Directory names get a trailing slash in the header. It rejects empty, absolute, parent-directory, backslash-separated or drive-prefixed names, NUL bytes in any text, mode bits above `0o7777`, a file whose size differs from its data, a non-file with data, a link without a target or a target on a non-link, device numbers on a non-device and unknown kinds. Rename members containing literal backslashes before encoding; `tar` reserves `/` as the separator on every host.

### `tar.file`

`file(text name, bytes data) -> tar.Member` makes a regular file with mode `0o644`.

### `tar.directory`

`directory(text name) -> tar.Member` makes a directory with mode `0o755`.

### `tar.symlink`

`symlink(text name, text target) -> tar.Member` makes a symbolic link with mode `0o777`. The target is stored as written.

### `tar.members`

`members(tar.Archive archive) -> list<tar.Member>` pairs every entry with its data, ready for `encode`.

### `tar.Member`

`Member(tar.Entry entry, bytes data)` is one member to write. Only files carry data.

### `tar.Entry`

`Entry(text name, text kind, int mode, int uid, int gid, int size, int modified, text link, text user, text group, int major, int minor)` describes a member. The kind is `file`, `directory`, `symlink`, `hardlink`, `character`, `block` or `fifo`. The mode holds the permission bits, `modified` counts seconds since the Unix epoch and `size` counts data bytes, which is 0 for anything but a file. A hard link names another member; a symbolic link stores any target text. Device numbers apply to character and block devices.
