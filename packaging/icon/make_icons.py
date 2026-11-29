#!/usr/bin/env python3
"""Make every platform's ScopeCreep icon from the one source image, scopecreep.png beside this script (#282).

  make_icons.py ico  OUT.ico     Windows: PNG entries at 16 24 32 48 64 128 256
  make_icons.py icns OUT.icns    macOS: PNG chunks ic07 (128), ic08 (256), ic09 (512), and ic10 (1024) if the source has it
  make_icons.py png  SIZE OUT    a PNG, SIZE x SIZE (Linux's hicolor sizes)
  make_icons.py rgba SIZE OUT    raw RGBA bytes, SIZE x SIZE x 4 (the window icon the app embeds)

Standard library only, so it runs on every OS and in CI. Outputs are never committed (CONTRIBUTING.md, "no
generated data in git"): the app's build.rs and the packaging scripts run this. Replace the logo by replacing
scopecreep.png (square, 8-bit RGB or RGBA, at least 512 x 512). Sizes are never upscaled.
"""
import os
import struct
import sys
import zlib

SOURCE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "scopecreep.png")
ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)
ICNS_CHUNKS = (("ic07", 128), ("ic08", 256), ("ic09", 512), ("ic10", 1024))
SIGNATURE = b"\x89PNG\r\n\x1a\n"


def decode_png(data):
    """(width, height, RGBA bytes) of an 8-bit RGB or RGBA, non-interlaced PNG."""
    if data[:8] != SIGNATURE:
        raise ValueError("the source is not a PNG")
    pos, idat, header = 8, [], None
    while pos < len(data):
        length, kind = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + length]
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat.append(body)
        pos += 12 + length
    width, height, depth, ctype, _, _, interlace = header
    if depth != 8 or ctype not in (2, 6) or interlace:
        raise ValueError("the source must be an 8-bit RGB or RGBA PNG without interlacing")
    bpp = 3 if ctype == 2 else 4
    stride = width * bpp
    raw = zlib.decompress(b"".join(idat))
    out = bytearray()
    prev = bytearray(stride)
    for y in range(height):
        kind = raw[y * (stride + 1)]
        line = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            if kind == 1:
                line[i] = (line[i] + a) & 255
            elif kind == 2:
                line[i] = (line[i] + b) & 255
            elif kind == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif kind == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else (b if pb <= pc else c))) & 255
            elif kind != 0:
                raise ValueError("bad PNG filter")
        if bpp == 3:
            for x in range(width):
                out += line[x * 3:x * 3 + 3] + b"\xff"
        else:
            out += line
        prev = line
    return width, height, bytes(out)


def encode_png(width, height, rgba):
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    rows = b"".join(b"\x00" + rgba[y * width * 4:(y + 1) * width * 4] for y in range(height))
    return (SIGNATURE + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def downscale(src, size):
    """Area average of a square RGBA image to size x size, alpha-weighted so transparent edges do not bleed."""
    sw, _, px = src
    if size == sw:
        return px
    out = bytearray(size * size * 4)
    scale = sw / size
    for oy in range(size):
        y0, y1 = oy * scale, (oy + 1) * scale
        for ox in range(size):
            x0, x1 = ox * scale, (ox + 1) * scale
            r = g = b = a = wsum = 0.0
            iy = int(y0)
            while iy < y1:
                wy = min(y1, iy + 1) - max(y0, iy)
                ix = int(x0)
                while ix < x1:
                    w = wy * (min(x1, ix + 1) - max(x0, ix))
                    i = (iy * sw + ix) * 4
                    alpha = px[i + 3] * w
                    r += px[i] * alpha
                    g += px[i + 1] * alpha
                    b += px[i + 2] * alpha
                    a += alpha
                    wsum += w
                    ix += 1
                iy += 1
            o = (oy * size + ox) * 4
            if a:
                out[o:o + 3] = (round(r / a), round(g / a), round(b / a))
            out[o + 3] = round(a / wsum)
    return bytes(out)


def load_source():
    with open(SOURCE, "rb") as f:
        w, h, px = decode_png(f.read())
    if w != h or w < 512:
        raise ValueError(f"the source must be square and at least 512 x 512, it is {w} x {h}")
    return w, h, px


def png_at(src, size):
    if size > src[0]:
        raise ValueError(f"{size} is larger than the source ({src[0]}): icons are never upscaled")
    return encode_png(size, size, downscale(src, size))


def make_ico(src):
    pngs = [png_at(src, s) for s in ICO_SIZES]
    head = struct.pack("<HHH", 0, 1, len(pngs))
    offset = 6 + 16 * len(pngs)
    entries = b""
    for s, png in zip(ICO_SIZES, pngs):
        entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(png), offset)
        offset += len(png)
    return head + entries + b"".join(pngs)


def make_icns(src):
    chunks = b"".join(
        b"".join([kind.encode(), struct.pack(">I", 8 + len(png)), png])
        for kind, size in ICNS_CHUNKS if size <= src[0] for png in [png_at(src, size)])
    return b"icns" + struct.pack(">I", 8 + len(chunks)) + chunks


def main(argv):
    try:
        if len(argv) == 3 and argv[1] == "ico":
            data, out = make_ico(load_source()), argv[2]
        elif len(argv) == 3 and argv[1] == "icns":
            data, out = make_icns(load_source()), argv[2]
        elif len(argv) == 4 and argv[1] == "png":
            data, out = png_at(load_source(), int(argv[2])), argv[3]
        elif len(argv) == 4 and argv[1] == "rgba":
            src = load_source()
            size = int(argv[2])
            if size > src[0]:
                raise ValueError(f"{size} is larger than the source")
            data, out = downscale(src, size), argv[3]
        else:
            print(__doc__, file=sys.stderr)
            return 2
    except (ValueError, OSError) as e:
        print(f"make_icons: {e}", file=sys.stderr)
        return 1
    with open(out, "wb") as f:
        f.write(data)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
