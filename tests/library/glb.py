"""Verify packed positions, including optional read-only game assets supplied as arguments."""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import zlib

root = Path(__file__).resolve().parents[2]


def pack(doc, blob):
    body = json.dumps(doc, ensure_ascii=True).encode()
    body += b" " * (-len(body) % 4)
    blob += bytes(-len(blob) % 4)
    return (struct.pack("<4sIIII", b"glTF", 2, 28+len(body)+len(blob), len(body), 0x4E4F534A)
            + body + struct.pack("<I4s", len(blob), b"BIN\0") + blob)


def verify(exe, path):
    raw = path.read_bytes()
    size = struct.unpack_from("<I", raw, 12)[0]
    doc = json.loads(raw[20:20+size])
    blob = memoryview(raw)[28+size:]
    primitive = doc["meshes"][0]["primitives"][0]
    accessor = doc["accessors"][primitive["attributes"]["POSITION"]]
    view = doc["bufferViews"][accessor["bufferView"]]
    offset = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    step = view.get("byteStride", 12)
    expected = b"".join(blob[offset+i*step:offset+i*step+12] for i in range(accessor["count"]))
    actual = subprocess.check_output([exe, path])
    assert actual == expected
    if "indices" in primitive:
        index = doc["accessors"][primitive["indices"]]
        view = doc["bufferViews"][index["bufferView"]]
        start = view.get("byteOffset", 0) + index.get("byteOffset", 0)
        fmt = {5121:"B",5123:"H",5125:"I"}[index["componentType"]]
        values = struct.unpack_from("<" + str(index["count"]) + fmt, blob, start)
    else:
        values = range(accessor["count"])
    indices = subprocess.check_output([exe, path, "--indices"])
    assert indices == struct.pack("<" + str(len(values)) + "I", *values)
    streams = []
    for key, channels, fallback in [("TEXCOORD_0",2,0.0),("TEXCOORD_1",2,0.0),("COLOR_0",4,1.0)]:
        if key not in primitive["attributes"]:
            streams.append([struct.pack("<"+"f"*channels,*([fallback]*channels))]*accessor["count"])
            continue
        a = doc["accessors"][primitive["attributes"][key]]
        view = doc["bufferViews"][a["bufferView"]]
        begin = view.get("byteOffset",0)+a.get("byteOffset",0)
        width,code,divisor = {5121:(1,"B",255),5123:(2,"H",65535),5126:(4,"f",1)}[a["componentType"]]
        n = int(a["type"][-1])
        stride = view.get("byteStride",n*width)
        stream = []
        for i in range(a["count"]):
            values = [v/divisor for v in struct.unpack_from("<"+code*n,blob,begin+i*stride)]
            stream.append(struct.pack("<"+"f"*channels,*(values+[fallback]*(channels-n))))
        streams.append(stream)
    expected_channels = b"".join(part for vertex in zip(*streams) for part in vertex)
    assert subprocess.check_output([exe,path,"--channels"]) == expected_channels
    print(f"{path.name}: {len(indices)//4} vertex indices matched in order")
    print(f"{path.name}: {len(actual)//12} vertex positions matched byte for byte")


subprocess.run(["make", "-s", "build/runtime_documents.rs", "build/runtime_glb_adapter.rs",
                "build/texture_pixels.rs", "build/runtime_texture_adapter.rs",
                "build/texture_png.rs", "build/runtime_png_adapter.rs",
                "build/tests/media/glb_positions.rs"], cwd=root, check=True)
with tempfile.TemporaryDirectory(dir=root / "build") as folder:
    folder = Path(folder)
    exe = folder/"positions"
    subprocess.run(["rustc", "--edition=2021", root/"build/tests/media/glb_positions.rs", "-o", exe],
                   env=dict(os.environ, RUSTV_CORE_DIR=str(root / "build")), check=True)
    blob = bytes(8) + struct.pack("<fffIfff", -4.5, 10, 21.5, 999, 30, 42, -1)
    doc = {"asset":{"version":"2.0"}, "buffers":[{"byteLength":len(blob)}],
           "bufferViews":[{"buffer":0,"byteOffset":4,"byteLength":32,"byteStride":16}],
           "accessors":[{"bufferView":0,"byteOffset":4,"componentType":5126,"count":2,"type":"VEC3"}],
           "meshes":[{"name":"Spool 🧵","primitives":[{"attributes":{"POSITION":0}}]}]}
    sample = folder/"strided.glb"
    sample.write_bytes(pack(doc, blob))
    verify(exe, sample)
    for arg in sys.argv[1:]:
        verify(exe, Path(arg))
    doc["accessors"][0]["count"] += 1
    sample.write_bytes(pack(doc, blob))
    result = subprocess.run([exe, sample], capture_output=True)
    assert result.returncode == 1 and b"invalid GLB accessor range" in result.stderr
    doc["accessors"][0]["count"] = 2
    primitive = doc["meshes"][0]["primitives"][0]
    primitive["indices"] = 1
    for component, fmt in [(5121, "B"), (5123, "H"), (5125, "I")]:
        indices = struct.pack("<3"+fmt, 1, 0, 1)
        doc["bufferViews"][1:] = [{"buffer":0, "byteOffset":len(blob), "byteLength":len(indices)}]
        doc["accessors"][1:] = [{"bufferView":1, "componentType":component, "count":3, "type":"SCALAR"}]
        doc["buffers"][0]["byteLength"] = len(blob) + len(indices)
        sample.write_bytes(pack(doc, blob + indices))
        verify(exe, sample)
        sample.write_bytes(pack(doc, blob + struct.pack("<3"+fmt, 0, 1, 2)))
        result = subprocess.run([exe, sample], capture_output=True)
        assert result.returncode == 1 and b"vertex index out of range" in result.stderr
    del primitive["indices"]
    doc["bufferViews"] = doc["bufferViews"][:1]
    doc["accessors"] = doc["accessors"][:1]
    payload = bytearray(blob)
    for key, component, fmt, rows in [
        ("TEXCOORD_0",5121,"2B",[(3,255),(0,82)]),
        ("TEXCOORD_1",5123,"2H",[(65535,4096),(64,1234)]),
        ("COLOR_0",5121,"3B",[(1,2,3),(255,128,0)]),
    ]:
        offset = len(payload)
        for row in rows:
            payload.extend(struct.pack("<"+fmt,*row).ljust(4,b"\0"))
        idx = len(doc["accessors"])
        primitive["attributes"][key] = idx
        doc["bufferViews"].append({"buffer":0,"byteOffset":offset,"byteLength":8,"byteStride":4})
        doc["accessors"].append({"count":2,"bufferView":idx,"type":"VEC"+fmt[0],
                                 "componentType":component,"normalized":True})
    doc["buffers"][0]["byteLength"] = len(payload)
    sample.write_bytes(pack(doc,payload))
    verify(exe,sample)
    doc["accessors"][-1]["count"] = 1
    sample.write_bytes(pack(doc,payload))
    result = subprocess.run([exe,sample],capture_output=True)
    assert result.returncode == 1 and b"COLOR_0 count differs" in result.stderr

    def rejected(raw, issue):
        sample.write_bytes(raw)
        result = subprocess.run([exe, sample], capture_output=True, timeout=20)
        assert result.returncode == 1 and issue.encode() in result.stderr, (issue, result)

    # Every byte range is bounded by the declared buffer, including PNGs.
    doc["accessors"][-1]["count"] = 2
    doc["accessors"][0]["count"] = 2**64 - 1
    rejected(pack(doc, payload), "invalid GLB accessor range" if sys.maxsize > 2**32 else "expected unsigned integer")
    doc["accessors"][0]["count"] = 2**64
    rejected(pack(doc, payload), "expected unsigned integer")
    doc["accessors"][0]["count"] = 2
    damaged = bytearray(pack(doc, payload))
    damaged[20] = 0xff
    rejected(damaged, "invalid JSON UTF-8")
    damaged[16:20] = b"BIN\0"
    rejected(damaged, "invalid GLB chunk order")
    damaged[16:20] = b"EXT0"
    rejected(damaged, "expected GLB JSON first")
    damaged[12:16] = struct.pack("<I", 0xfffffffc)
    rejected(damaged, "invalid GLB chunk length")

    def chunk(kind, content):
        crc = zlib.crc32(kind + content)
        return struct.pack(">I", len(content)) + kind + content + struct.pack(">I", crc)

    pixel = b"\x00\x40\xff\x81"
    png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 6, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(b"\0" + pixel)) + chunk(b"IEND", b""))
    view = len(doc["bufferViews"])
    doc["bufferViews"].append({"buffer": 0, "byteOffset": len(payload), "byteLength": len(png)})
    payload.extend(png)
    doc["buffers"][0]["byteLength"] = len(payload)
    primitive["material"] = 0
    doc["materials"] = [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0, "texCoord": 1}}}]
    doc["textures"] = [{"source": 0}]
    doc["images"] = [{"bufferView": view, "mimeType": "image/png"}]
    sample.write_bytes(pack(doc, payload))
    assert subprocess.check_output([exe, sample, "--base-image"]) == pixel
    assert subprocess.check_output([exe, sample, "--uv-set"]) == b"1\n"
    doc["bufferViews"][view]["byteLength"] += 1
    rejected(pack(doc, payload), "invalid image buffer range")
    doc["bufferViews"][view]["byteLength"] -= 1
    doc["textures"][0]["source"] = 1
    rejected(pack(doc, payload), "missing base-color image")
