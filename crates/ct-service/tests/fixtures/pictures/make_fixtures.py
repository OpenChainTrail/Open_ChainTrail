#!/usr/bin/env python3
"""Small pictures carrying a phone's hidden details, for the cleaner's tests (ADR-0090).

    python3 -B make_fixtures.py write    # write the pictures (needs Pillow)
    CT_WRITE_PICTURE_FIXTURES=1 cargo test -p ct-service cleans_the_fixtures   # their clean files
    python3 -B make_fixtures.py check    # the clean files: same pixels, no hidden detail left

Every name and place in them is made up: "FixtureCam", "FixturePhone 1", "Fixture Artist", and a
GPS position in the North Sea (54°N 3°E), far from anyone's home.
"""

import io
import struct
import sys
import zlib
from pathlib import Path

from PIL import Image, ImageCms

HERE = Path(__file__).resolve().parent

GPS = {1: "N", 2: (54.0, 0.0, 0.0), 3: "E", 4: (3.0, 0.0, 0.0)}


def picture(w, h):
    img = Image.new("RGB", (w, h))
    for y in range(h):
        for x in range(w):
            img.putpixel((x, y), ((x * 255) // w, (y * 255) // h, 120))
    return img


def phone_exif(orientation=6):
    exif = Image.Exif()
    exif[0x010F] = "FixtureCam"
    exif[0x0110] = "FixturePhone 1"
    exif[0x013B] = "Fixture Artist"
    exif[0x0112] = orientation
    exif[0x0132] = "2026:12:20 10:00:00"
    exif.get_ifd(0x8825).update(GPS)
    exif.get_ifd(0x8769).update({0x9003: "2026:12:20 10:00:00", 0xA434: "FixtureLens 4mm"})
    return exif


def segment(marker, payload):
    return bytes([0xFF, marker]) + struct.pack(">H", len(payload) + 2) + payload


def insert_after_soi(jpeg, *segments):
    return jpeg[:2] + b"".join(segments) + jpeg[2:]


XMP = (
    b"http://ns.adobe.com/xap/1.0/\0"
    b'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
    b'<rdf:Description xmlns:exif="http://ns.adobe.com/exif/1.0/" xmlns:tiff="http://ns.adobe.com/tiff/1.0/"'
    b' exif:GPSLatitude="54,0.0N" exif:GPSLongitude="3,0.0E" tiff:Model="FixturePhone 1"/>'
    b"</rdf:RDF></x:xmpmeta>"
)

# A Photoshop record holding IPTC: 2:80 by-line, 2:90 city.
IPTC = b"\x1c\x02\x50\x00\x0eFixture Artist" + b"\x1c\x02\x5a\x00\x0bFixturetown"
PHOTOSHOP = b"Photoshop 3.0\0" + b"8BIM\x04\x04\x00\x00" + struct.pack(">I", len(IPTC)) + IPTC


def srgb_icc():
    return ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()


def phone_jpg():
    out = io.BytesIO()
    picture(64, 48).save(out, "JPEG", quality=85, exif=phone_exif().tobytes(), icc_profile=srgb_icc())
    jpeg = out.getvalue()
    jpeg = insert_after_soi(
        jpeg,
        segment(0xE1, XMP),
        segment(0xED, PHOTOSHOP),
        segment(0xFE, b"Fixture comment"),
    )
    # A second picture appended after the first, as phones do (with its own EXIF and position).
    second = io.BytesIO()
    picture(16, 12).save(second, "JPEG", quality=60, exif=phone_exif(1).tobytes())
    return jpeg + second.getvalue()


def progressive_jpg():
    exif = Image.Exif()
    exif[0x010F] = "FixtureCam"
    exif[0x0110] = "FixturePhone 1"
    exif.get_ifd(0x8825).update(GPS)
    out = io.BytesIO()
    picture(40, 32).save(out, "JPEG", quality=80, progressive=True, exif=exif.tobytes())
    jpeg = out.getvalue()
    # A comment between two scans, where a cleaner must look too.
    first = jpeg.index(b"\xff\xda")
    second = jpeg.index(b"\xff\xda", first + 2)
    # The marker before the second scan is a table or the scan itself; put it just before.
    return jpeg[:second] + segment(0xFE, b"Fixture comment between scans") + jpeg[second:]


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)


def screenshot_png():
    out = io.BytesIO()
    picture(40, 30).save(out, "PNG", icc_profile=srgb_icc(), dpi=(144, 144))
    png = out.getvalue()
    end = png.index(b"IEND") - 4
    exif = Image.Exif()
    exif[0x010F] = "FixtureCam"
    exif[0x0110] = "FixturePhone 1"
    exif.get_ifd(0x8825).update(GPS)
    extra = (
        chunk(b"eXIf", exif.tobytes()[6:] if exif.tobytes().startswith(b"Exif") else exif.tobytes())
        + chunk(b"tEXt", b"Author\0Fixture Artist")
        + chunk(b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0" + XMP[len(b"http://ns.adobe.com/xap/1.0/\0"):])
        + chunk(b"zTXt", b"Comment\0\0" + zlib.compress(b"Fixture comment"))
        + chunk(b"tIME", struct.pack(">HBBBBB", 2026, 12, 20, 10, 0, 0))
    )
    return png[:end] + extra + png[end:] + b"trailing bytes after the end"


def plain_jpg():
    out = io.BytesIO()
    picture(24, 16).save(out, "JPEG", quality=75)
    return out.getvalue()


def plain_png():
    out = io.BytesIO()
    picture(24, 16).save(out, "PNG")
    return out.getvalue()


def upright_jpg():
    """A picture whose EXIF says only how to turn it: no hidden detail."""
    exif = Image.Exif()
    exif[0x0112] = 6
    out = io.BytesIO()
    picture(24, 16).save(out, "JPEG", quality=75, exif=exif.tobytes())
    return out.getvalue()


FIXTURES = {
    "phone.jpg": phone_jpg,
    "progressive.jpg": progressive_jpg,
    "screenshot.png": screenshot_png,
    "plain.jpg": plain_jpg,
    "plain.png": plain_png,
    "upright.jpg": upright_jpg,
}

CLEANED = {"phone.jpg": "phone.clean.jpg", "progressive.jpg": "progressive.clean.jpg", "screenshot.png": "screenshot.clean.png"}


def write():
    for name, make in FIXTURES.items():
        (HERE / name).write_bytes(make())
        print("wrote", name)


def check():
    for name, clean_name in CLEANED.items():
        a = Image.open(HERE / name)
        b = Image.open(HERE / clean_name)
        assert a.size == b.size, name
        assert a.convert("RGB").tobytes() == b.convert("RGB").tobytes(), f"{name}: pixels differ"
        exif = dict(b.getexif())
        orientation = dict(a.getexif()).get(0x0112)
        want = {0x0112: orientation} if name.endswith(".jpg") and orientation not in (None, 1) else {}
        assert exif == want, f"{clean_name}: EXIF left {exif}"
        raw = (HERE / clean_name).read_bytes()
        for gone in [b"Fixture", b"GPS", b"xmp", b"Photoshop", b"tEXt", b"iTXt", b"zTXt", b"tIME", b"eXIf", b"trailing"]:
            assert gone not in raw, f"{clean_name}: {gone!r} left"
        assert raw.count(b"\xff\xd8") <= 1 or name.endswith(".png"), f"{clean_name}: a second picture left"
        assert b.info.get("icc_profile") == a.info.get("icc_profile"), f"{clean_name}: colour profile changed"
        print("ok", clean_name, b.size, "EXIF", exif)


if __name__ == "__main__":
    {"write": write, "check": check}[sys.argv[1] if len(sys.argv) > 1 else "write"]()
