"""Minimal OpenEXR scanline writer/reader: RGB, 32-bit float or 16-bit half, uncompressed or ZIP (16 scanlines a block,
the compression most half-float EXR sequences use).

Resolve reads these as float EXR sequences. Written from the public file-format spec.
"""
import struct
import sys
import zlib
from array import array
from itertools import accumulate

from .image import Image

PIXEL_TYPE = {"half": 1, "float": 2}  # EXR pixel type ids
_BYTES = {1: 2, 2: 4}
COMPRESSION = {"none": 0, "zip": 3}  # EXR compression ids
_ZIP_LINES = 16  # scanlines in one ZIP block


def _zip_block(raw):
    """One block as OpenEXR's ZIP stores it: bytes reordered (even ones, then odd ones), each as a difference from
    the one before, then deflated. Stored as it is when that is no smaller (the size then equals the raw size)."""
    a = raw[0::2] + raw[1::2]
    delta = a[:1] + bytes(map(lambda x, y: (y - x + 128) & 255, a, a[1:]))
    packed = zlib.compress(delta, 1)
    return packed if len(packed) < len(raw) else raw


def _unzip_block(packed, raw_size):
    """The inverse of _zip_block."""
    if len(packed) == raw_size:
        return packed
    delta = zlib.decompress(packed)
    t = bytes(accumulate(delta[:1] + bytes((x - 128) & 255 for x in delta[1:]), lambda p, x: (p + x) & 255))
    out = bytearray(len(t))
    half = (len(t) + 1) // 2
    out[0::2] = t[:half]
    out[1::2] = t[half:]
    return bytes(out)


def _attr(name, typ, data):
    return name.encode() + b"\0" + typ.encode() + b"\0" + struct.pack("<i", len(data)) + data


def _row_bytes(row, pixel_type):
    if pixel_type == "float":
        a = array("f", row)
        if sys.byteorder == "big":
            a.byteswap()
        return a.tobytes()
    return struct.pack("<%de" % len(row), *row)


def write_exr(path, image, pixel_type="float", compression="none"):
    ptype = PIXEL_TYPE[pixel_type]
    w, h = image.width, image.height
    chans = b"".join(
        n.encode() + b"\0" + struct.pack("<iBBBBii", ptype, 0, 0, 0, 0, 1, 1) for n in ("B", "G", "R")
    ) + b"\0"
    header = b"".join([
        _attr("channels", "chlist", chans),
        _attr("compression", "compression", bytes([COMPRESSION[compression]])),
        _attr("dataWindow", "box2i", struct.pack("<4i", 0, 0, w - 1, h - 1)),
        _attr("displayWindow", "box2i", struct.pack("<4i", 0, 0, w - 1, h - 1)),
        _attr("lineOrder", "lineOrder", b"\0"),
        _attr("pixelAspectRatio", "float", struct.pack("<f", 1.0)),
        _attr("screenWindowCenter", "v2f", struct.pack("<2f", 0.0, 0.0)),
        _attr("screenWindowWidth", "float", struct.pack("<f", 1.0)),
    ]) + b"\0"
    line_payload = w * 3 * _BYTES[ptype]
    cache = {}

    def line(y):
        r, g, b = image.rows[y]
        key = (id(r), id(g), id(b))
        body = cache.get(key)
        if body is None:
            body = _row_bytes(b, pixel_type) + _row_bytes(g, pixel_type) + _row_bytes(r, pixel_type)
            if len(cache) < 4096:
                cache[key] = body
        return body

    with open(path, "wb") as f:
        f.write(b"\x76\x2f\x31\x01" + struct.pack("<i", 2))
        f.write(header)
        if compression == "none":
            start = 8 + len(header) + 8 * h
            f.write(b"".join(struct.pack("<q", start + y * (8 + line_payload)) for y in range(h)))
            for y in range(h):
                f.write(struct.pack("<ii", y, line_payload))
                f.write(line(y))
            return
        blocks = [(y0, _zip_block(b"".join(line(y) for y in range(y0, min(y0 + _ZIP_LINES, h)))))
                  for y0 in range(0, h, _ZIP_LINES)]
        offset = 8 + len(header) + 8 * len(blocks)
        for _y0, data in blocks:
            f.write(struct.pack("<q", offset))
            offset += 8 + len(data)
        for y0, data in blocks:
            f.write(struct.pack("<ii", y0, len(data)))
            f.write(data)


def read_exr(path):
    with open(path, "rb") as f:
        data = f.read()
    assert data[:4] == b"\x76\x2f\x31\x01", "not an EXR"
    pos = 8
    ptypes = {}
    box = None
    compression = 0
    while data[pos] != 0:
        end = data.index(b"\0", pos)
        name = data[pos:end].decode()
        end2 = data.index(b"\0", end + 1)
        size = struct.unpack_from("<i", data, end2 + 1)[0]
        val = data[end2 + 5:end2 + 5 + size]
        pos = end2 + 5 + size
        if name == "channels":
            p = 0
            while val[p] != 0:
                e = val.index(b"\0", p)
                ptypes[val[p:e].decode()] = struct.unpack_from("<i", val, e + 1)[0]
                p = e + 17
        elif name == "dataWindow":
            box = struct.unpack("<4i", val)
        elif name == "compression":
            compression = val[0]
            assert compression in COMPRESSION.values(), "only uncompressed and ZIP EXR supported"
    pos += 1
    w, h = box[2] - box[0] + 1, box[3] - box[1] + 1
    order = sorted(ptypes)
    lines = 1 if compression == 0 else _ZIP_LINES
    offsets = struct.unpack_from("<%dq" % ((h + lines - 1) // lines), data, pos)
    rows = [None] * h
    for off in offsets:
        y0, size = struct.unpack_from("<ii", data, off)
        n_lines = min(lines, h - (y0 - box[1]))
        raw_size = n_lines * w * sum(_BYTES[ptypes[c]] for c in order)
        if compression == 0:
            body = data[off + 8:off + 8 + raw_size]
        else:
            body = _unzip_block(data[off + 8:off + 8 + size], raw_size)
        p = 0
        for k in range(n_lines):
            planes = {}
            for ch in order:
                t = ptypes[ch]
                n = w * _BYTES[t]
                chunk = body[p:p + n]
                p += n
                if t == 2:
                    a = array("f")
                    a.frombytes(chunk)
                    planes[ch] = a
                else:
                    planes[ch] = array("f", struct.unpack("<%de" % w, chunk))
            rows[y0 - box[1] + k] = (planes["R"], planes["G"], planes["B"])
    return Image(w, h, rows)
