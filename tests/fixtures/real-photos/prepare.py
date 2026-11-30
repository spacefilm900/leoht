#!/usr/bin/env python3
"""Rebuild this folder from Keith Haviland's original photos (the originals are NOT in the repo).

    python3 -m venv venv && venv/bin/pip install pillow pillow-heif
    venv/bin/python prepare.py "<folder holding the original sub-folders>" [--exclude IMG_0813.HEIC]

For every JPEG and HEIC found it writes a downscaled copy (long edge 2048 px) under the same
sub-folder and file name, and removes everything that is not on the allow-list below: GPS,
serial numbers (body, lens, internal), Apple identifiers and maker notes (which hold face
data), XMP, IPTC, thumbnails, software and host names, owner fields. What stays is what the
trials need (FR-FND-14): capture date and time, camera make and model, exposure settings,
orientation, colour profile.

The pixels are downscaled in their *stored* orientation (not rotated upright) and the EXIF
Orientation tag is kept, so the files still test rotation. A HEIC stored sideways keeps its
`irot` box and Orientation 6, as an iPhone writes it. `cargo xtask check-privacy` (the rules in
`xtask/src/privacy.rs`) is the independent check that nothing else slipped through; keep the
allow-list below and the one in that file identical.
"""
import argparse
import os
import sys

from PIL import Image, ImageOps  # noqa: F401  (ImageOps kept for readers experimenting)
import pillow_heif

pillow_heif.register_heif_opener()

LONG_EDGE = 2048
JPEG_QUALITY = 78
HEIC_QUALITY = 70

IFD0_KEEP = {271, 272, 274}  # Make, Model, Orientation
EXIF_KEEP = {
    36864,  # ExifVersion
    36867, 36868,  # DateTimeOriginal, DateTimeDigitized
    36880, 36881, 36882,  # OffsetTime, OffsetTimeOriginal, OffsetTimeDigitized
    37520, 37521, 37522,  # SubSecTime, SubSecTimeOriginal, SubSecTimeDigitized
    33434, 33437, 34850, 34855,  # ExposureTime, FNumber, ExposureProgram, ISO
    37377, 37378, 37379, 37380,  # ShutterSpeed, Aperture, Brightness, ExposureBias
    37383, 37385, 37386,  # MeteringMode, Flash, FocalLength
    40961,  # ColorSpace
    41986, 41987, 41989,  # ExposureMode, WhiteBalance, FocalLengthIn35mmFilm
    42035, 42036,  # LensMake, LensModel (not the lens serial number 42037)
}
ORIENTATION_TAG = 274
# The pixel-size tags are rewritten for the downscaled image.
PIXEL_X, PIXEL_Y = 40962, 40963


def clean_exif(src_exif, size):
    out = Image.Exif()
    for tag, value in src_exif.items():
        if tag in IFD0_KEEP:
            out[tag] = value
    kept = {t: v for t, v in src_exif.get_ifd(0x8769).items() if t in EXIF_KEEP}
    kept[PIXEL_X], kept[PIXEL_Y] = size
    out.get_ifd(0x8769).update(kept)
    return out


def downscale(img):
    """A fresh image with the pixels only: nothing in `info` (XMP, thumbnails...) comes along."""
    img = img.copy()
    img.thumbnail((LONG_EDGE, LONG_EDGE), Image.LANCZOS)
    fresh = Image.new("RGB", img.size)
    fresh.paste(img)
    return fresh


def do_jpeg(src, dst):
    im = Image.open(src)
    exif = clean_exif(im.getexif(), im.size)
    small = downscale(im.convert("RGB"))
    exif.get_ifd(0x8769).update({PIXEL_X: small.width, PIXEL_Y: small.height})
    small.save(dst, "JPEG", quality=JPEG_QUALITY, optimize=True, subsampling="4:2:0",
               exif=exif.tobytes(), icc_profile=im.info.get("icc_profile"))
    return exif.get(ORIENTATION_TAG, 1)


def do_heic(src, dst):
    # pillow-heif returns the image upright (the `irot` box is applied) and reports
    # EXIF Orientation 1. The original Orientation tag is what iPhones also write.
    im = Image.open(src)
    original = Image.Exif()
    original.load(im.info["exif"])
    # pillow-heif rewrites the EXIF Orientation to 1 and keeps the camera's value here.
    orientation = im.info.get("original_orientation") or original.get(ORIENTATION_TAG, 1)
    exif = clean_exif(original, im.size)
    upright = im.convert("RGB")
    # Back to stored (sideways) pixels, so the file is stored the way the camera stored it.
    undo = {1: None, 3: Image.ROTATE_180, 6: Image.ROTATE_90, 8: Image.ROTATE_270}
    if orientation not in undo:
        sys.exit(f"{src}: HEIC orientation {orientation} not handled")
    stored = upright if undo[orientation] is None else upright.transpose(undo[orientation])
    small = downscale(stored)
    exif.get_ifd(0x8769).update({PIXEL_X: small.width, PIXEL_Y: small.height})
    exif[ORIENTATION_TAG] = orientation
    small.info["original_orientation"] = orientation  # written as the `irot` box
    small.save(dst, "HEIF", quality=HEIC_QUALITY, exif=exif.tobytes(),
               icc_profile=im.info.get("icc_profile"))
    return orientation


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("source")
    ap.add_argument("--exclude", action="append", default=[])
    args = ap.parse_args()
    here = os.path.dirname(os.path.abspath(__file__))
    n = 0
    for folder, _, files in sorted(os.walk(args.source)):
        for name in sorted(files):
            ext = name.lower().rsplit(".", 1)[-1]
            if ext not in ("jpg", "jpeg", "heic") or name in args.exclude:
                continue
            rel = os.path.relpath(folder, args.source)
            os.makedirs(os.path.join(here, rel), exist_ok=True)
            dst = os.path.join(here, rel, name)
            o = (do_heic if ext == "heic" else do_jpeg)(os.path.join(folder, name), dst)
            print(f"{os.path.join(rel, name)}: orientation {o}, {os.path.getsize(dst)} bytes")
            n += 1
    print(f"{n} files")


if __name__ == "__main__":
    main()
