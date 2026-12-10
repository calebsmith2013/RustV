import asyncio


async def rv_print(message):
    await asyncio.to_thread(print, message, flush=True)


async def rv_sleep(milliseconds):
    await asyncio.sleep(milliseconds / 1000)


async def rv_serve(port, message):
    if not 1 <= port <= 65535:
        raise ValueError("serve expects a port between 1 and 65535")
    payload = message.encode()

    async def handle(reader, writer):
        try:
            async with asyncio.timeout(5):
                head = await reader.readuntil(b"\r\n\r\n")
                first = head.split(b"\r\n", 1)[0].split(b" ")
                if len(first) == 3 and first[0] == b"GET" and first[2] in (b"HTTP/1.0", b"HTTP/1.1"):
                    status, body = b"200 OK", payload
                else:
                    status, body = b"400 Bad Request", b"Bad request"
                writer.write(b"HTTP/1.1 " + status + b"\r\nConnection: close\r\n"
                             b"Content-Type: text/plain; charset=utf-8\r\nContent-Length: "
                             + str(len(body)).encode() + b"\r\n\r\n" + body)
                await writer.drain()
        except (TimeoutError, ConnectionError, asyncio.IncompleteReadError, asyncio.LimitOverrunError):
            pass
        finally:
            writer.close()

    async with await asyncio.start_server(handle, "127.0.0.1", port, limit=8192) as server:
        await server.serve_forever()


async def rv_int_text(value):
    return str(value)


async def rv_image_width(image):
    return image[0]


async def rv_image_height(image):
    return image[1]


async def rv_image_pixel(image, x, y):
    width, height, pixels = image
    if not (0 <= x < width and 0 <= y < height):
        raise ValueError("pixel coordinates outside image")
    offset = 4 * (y * width + x)
    return int.from_bytes(pixels[offset:offset + 4], "big")


async def rv_load_png(path):
    return await asyncio.to_thread(_read_png, path)


def _read_png(path):
    import struct
    import zlib

    def exact(stream, size):
        data = stream.read(size)
        if len(data) != size:
            raise ValueError("truncated PNG")
        return data

    with open(path, "rb") as stream:
        if exact(stream, 8) != b"\x89PNG\r\n\x1a\n":
            raise ValueError("invalid PNG signature")
        compressed = bytearray()
        width = 0
        started = ended = False
        remaining = 128 << 20
        transparent = None
        palette = b""
        while True:
            length, name = struct.unpack(">I4s", exact(stream, 8))
            remaining -= length + 12
            if remaining < 0:
                raise ValueError("PNG exceeds source limit")
            data = exact(stream, length)
            if zlib.crc32(data, zlib.crc32(name)) != int.from_bytes(exact(stream, 4), "big"):
                raise ValueError("invalid PNG checksum")
            if name == b"IHDR":
                if width or length != 13:
                    raise ValueError("invalid PNG header")
                width, height, depth, color, method, filtering, interlace = struct.unpack(">IIBBBBB", data)
                if not width or not height or width * height > 16_777_216:
                    raise ValueError("invalid or oversized PNG dimensions")
                if depth != 8 or color not in (0, 2, 3, 4, 6) or method or filtering or interlace:
                    raise ValueError("expected 8-bit non-interlaced PNG")
                channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color]
            elif not width:
                raise ValueError("missing PNG header")
            elif name == b"IDAT":
                if ended or color == 3 and not palette:
                    raise ValueError("invalid PNG image data order")
                started = True
                compressed.extend(data)
            elif name == b"IEND":
                if length or not started:
                    raise ValueError("invalid PNG ending")
                break
            elif name == b"PLTE":
                if started or palette or not length or length % 3 or length > 768:
                    raise ValueError("invalid PNG palette")
                palette = data
            elif name == b"tRNS":
                if started or transparent is not None or not (
                    color == 0 and length == 2 or color == 2 and length == 6 or
                    color == 3 and 0 < length <= len(palette) // 3
                ):
                    raise ValueError("invalid PNG transparency")
                transparent = data
            elif not name[0] & 32:
                raise ValueError("unsupported critical PNG chunk")
            elif started:
                ended = True
    stride = width * channels
    expected = (stride + 1) * height
    decoder = zlib.decompressobj()
    try:
        raw = decoder.decompress(compressed, expected + 1)
    except zlib.error as error:
        raise ValueError("invalid PNG compression") from error
    if len(raw) != expected or not decoder.eof or decoder.unused_data:
        raise ValueError("invalid PNG raster length")
    pixels = bytearray()
    previous = bytearray(stride)
    key = None
    if transparent and color in (0, 2):
        key = tuple(v[0] for v in struct.iter_unpack(">H", transparent))
    for offset in range(0, expected, stride + 1):
        kind = raw[offset]
        row = bytearray(raw[offset+1:offset+1+stride])
        if kind > 4:
            raise ValueError("invalid PNG filter")
        if kind:
            for i, value in enumerate(row):
                left = row[i-channels] if i >= channels else 0
                above = previous[i]
                if kind == 4:
                    corner = previous[i-channels] if i >= channels else 0
                    p = left + above - corner
                    a, b, c = abs(p-left), abs(p-above), abs(p-corner)
                    predictor = left if a <= b and a <= c else above if b <= c else corner
                else:
                    predictor = left if kind == 1 else above if kind == 2 else (left + above) // 2
                row[i] = (value + predictor) & 255
        previous = row
        if color == 6:
            pixels.extend(row)
        else:
            for i in range(0, stride, channels):
                sample = tuple(row[i:i+channels])
                alpha = 0 if sample == key else 255
                if color == 3:
                    index = sample[0]
                    if 3 * index + 3 > len(palette):
                        raise ValueError("invalid PNG palette index")
                    rgb = palette[3*index:3*index+3]
                    if transparent and index < len(transparent):
                        alpha = transparent[index]
                elif color == 2:
                    rgb = sample
                else:
                    rgb = (sample[0],) * 3
                    if color == 4:
                        alpha = sample[1]
                pixels.extend(rgb)
                pixels.append(alpha)
    return width, height, bytes(pixels)


def run_program(main):
    import errno
    import socket

    def make_loop():
        loop = asyncio.new_event_loop()
        # Some restricted Linux hosts allow socketpair creation but deny send.
        # Bound selector waits there so completions posted by workers wake up.
        if hasattr(socket, "AF_UNIX") and hasattr(loop, "add_reader"):
            try:
                left, right = socket.socketpair()
                with left, right:
                    left.send(b"x")
            except OSError as error:
                if error.errno in (errno.EPERM, errno.EACCES):
                    def tick():
                        loop.call_later(0.02, tick)
                    tick()
        return loop

    with asyncio.Runner(loop_factory=make_loop) as runner:
        runner.run(main())


def _f32(value):
    import ctypes
    return ctypes.c_float(value).value


async def rv_f32_text(value):
    return str(value)


async def rv_clamp(value, lower, upper):
    if not lower <= upper:
        raise ValueError("invalid clamp bounds")
    return lower if value < lower else upper if value > upper else value


def _f32_div(a, b):
    import math
    if b == 0:
        if a == 0 or math.isnan(a):
            return math.nan
        return math.copysign(math.inf, a * math.copysign(1.0, b))
    return _f32(a / b)


async def rv_sqrt(value):
    import math
    return _f32(math.sqrt(value)) if value >= 0 else math.nan
