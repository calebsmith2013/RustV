"""Read the unfiltered RGBA scanlines emitted by RustV. No image dependencies."""
import struct
import zlib


def png_content(data, width, height):
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    assert struct.unpack_from(">IIBB", data, 16) == (width, height, 8, 6)
    pos = 8
    payload = bytearray()
    metadata = []
    while pos < len(data):
        size, kind = struct.unpack_from(">I4s", data, pos)
        if kind == b"IDAT":
            payload.extend(data[pos + 8:pos + 8 + size])
        else:
            metadata.append((kind, data[pos + 8:pos + 8 + size]))
        assert zlib.crc32(data[pos + 4:pos + 8 + size]) == struct.unpack_from(">I", data, pos + 8 + size)[0]
        pos += size + 12
    assert pos == len(data) and metadata[-1] == (b"IEND", b"")
    pixels = zlib.decompress(payload)
    assert len(pixels) == height * (width * 4 + 1)
    return metadata, pixels


def rgba(data, width, height):
    _, rows = png_content(data, width, height)
    stride = 4 * width + 1
    assert not any(rows[::stride]), "expected unfiltered rows"
    return b"".join(rows[pos + 1:pos + stride] for pos in range(0, len(rows), stride))
