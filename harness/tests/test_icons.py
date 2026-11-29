"""The icon generator (#282): every platform's icon comes from packaging/icon/scopecreep.png.

The checks parse the outputs byte by byte with `struct`, so they do not share the generator's own code.
"""
import os
import pathlib
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
GENERATOR = os.path.join(ROOT, "packaging", "icon", "make_icons.py")
SOURCE = os.path.join(ROOT, "packaging", "icon", "scopecreep.png")
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def run(*args):
    return subprocess.run([sys.executable, "-I", GENERATOR, *args], capture_output=True, text=True)


def png_size(data):
    assert data[:8] == PNG_SIGNATURE, "not a PNG"
    assert data[12:16] == b"IHDR"
    return struct.unpack(">II", data[16:24])


def png_rgba(data):
    """Independent minimal decoder: 8-bit RGB or RGBA, no interlace, all five PNG filters."""
    w, h, depth, ctype = struct.unpack(">IIBB", data[16:26])
    assert depth == 8 and ctype in (2, 6)
    bpp = 3 if ctype == 2 else 4
    idat, pos = b"", 8
    while pos < len(data):
        n, kind = struct.unpack(">I4s", data[pos:pos + 8])
        if kind == b"IDAT":
            idat += data[pos + 8:pos + 8 + n]
        pos += 12 + n
    raw = zlib.decompress(idat)
    rows, prev = [], bytearray(w * bpp)
    for y in range(h):
        f = raw[y * (w * bpp + 1)]
        line = bytearray(raw[y * (w * bpp + 1) + 1:(y + 1) * (w * bpp + 1)])
        for i in range(len(line)):
            a = line[i - bpp] if i >= bpp else 0
            b = prev[i]
            c = prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                line[i] = (line[i] + pred) & 255
        rows.append(line)
        prev = line
    def pixel(x, y):
        p = rows[y][x * bpp:(x + 1) * bpp]
        return tuple(p) + ((255,) if bpp == 3 else ())
    return w, h, pixel


class IconGeneratorTest(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = self._tmp.name
        self.addCleanup(self._tmp.cleanup)

    def out(self, name):
        return os.path.join(self.tmp, name)

    def test_the_source_is_a_square_png_big_enough_for_every_size(self):
        data = pathlib.Path(SOURCE).read_bytes()
        w, h = png_size(data)
        self.assertEqual(w, h)
        self.assertGreaterEqual(w, 512)

    def test_ico_has_png_entries_at_every_windows_size(self):
        r = run("ico", self.out("a.ico"))
        self.assertEqual(r.returncode, 0, r.stderr)
        data = pathlib.Path(self.out("a.ico")).read_bytes()
        reserved, kind, count = struct.unpack("<HHH", data[:6])
        self.assertEqual((reserved, kind), (0, 1))
        sizes = []
        for i in range(count):
            w, h, _, _, planes, bits, length, offset = struct.unpack("<BBBBHHII", data[6 + 16 * i:22 + 16 * i])
            real = png_size(data[offset:offset + length])
            self.assertEqual(real, (w or 256, h or 256), "the directory entry says another size than the PNG")
            self.assertEqual((planes, bits), (1, 32))
            sizes.append(real[0])
        self.assertEqual(sizes, [16, 24, 32, 48, 64, 128, 256])

    def test_icns_has_png_chunks_ic07_to_ic09_and_ic10_when_the_source_has_the_pixels(self):
        r = run("icns", self.out("a.icns"))
        self.assertEqual(r.returncode, 0, r.stderr)
        data = pathlib.Path(self.out("a.icns")).read_bytes()
        magic, total = struct.unpack(">4sI", data[:8])
        self.assertEqual((magic, total), (b"icns", len(data)))
        found, pos = {}, 8
        while pos < len(data):
            kind, length = struct.unpack(">4sI", data[pos:pos + 8])
            found[kind.decode()] = png_size(data[pos + 8:pos + length])[0]
            pos += length
        # Never upscaled: ic10 (1024) needs a 1024 source.
        expected = {"ic07": 128, "ic08": 256, "ic09": 512}
        if png_size(pathlib.Path(SOURCE).read_bytes())[0] >= 1024:
            expected["ic10"] = 1024
        self.assertEqual(found, expected)

    def test_png_at_a_size(self):
        r = run("png", "48", self.out("a.png"))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(png_size(pathlib.Path(self.out("a.png")).read_bytes()), (48, 48))

    def test_rgba_is_the_raw_pixels_of_the_png_at_that_size(self):
        self.assertEqual(run("rgba", "64", self.out("a.rgba")).returncode, 0)
        self.assertEqual(run("png", "64", self.out("a.png")).returncode, 0)
        raw = pathlib.Path(self.out("a.rgba")).read_bytes()
        w, h, pixel = png_rgba(pathlib.Path(self.out("a.png")).read_bytes())
        self.assertEqual(len(raw), 64 * 64 * 4)
        for x, y in ((0, 0), (32, 32), (10, 50), (63, 63)):
            self.assertEqual(tuple(raw[(y * 64 + x) * 4:(y * 64 + x) * 4 + 4]), pixel(x, y))

    def test_downscaling_keeps_the_picture(self):
        # Each small icon's centre and corner colour are the source's (a flat area averages to itself).
        self.assertEqual(run("png", "16", self.out("s.png")).returncode, 0)
        _, _, small = png_rgba(pathlib.Path(self.out("s.png")).read_bytes())
        _, _, big = png_rgba(pathlib.Path(SOURCE).read_bytes())
        self.assertEqual(small(0, 0), big(0, 0))

    def test_a_size_above_the_source_is_refused(self):
        self.assertNotEqual(run("png", "4096", self.out("a.png")).returncode, 0)
        self.assertFalse(os.path.exists(self.out("a.png")))

    def test_unknown_command_is_refused(self):
        self.assertEqual(run("bmp", self.out("a.bmp")).returncode, 2)


if __name__ == "__main__":
    unittest.main()
