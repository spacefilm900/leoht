"""Gate 3 helper (macOS runner): makes the colour test pictures and checks a screenshot.

make <dir>: writes srgb.png and p3.png, 96x96, one flat colour (191, 89, 77) each, tagged with
macOS's own sRGB and Display P3 profiles. The same numbers mean different colours: shown
correctly, the P3 one is more saturated. A viewer that ignores profiles shows them identical.

check <screenshot in sRGB> <app report json> <refs dir> <out json> <window position file>: samples the centre of each
picture (originals in the colour panel, and the engine's thumbnails in the grid) in the
screenshot and compares it with sips's conversion of the same file to sRGB (what Preview does).
"""

import json
import subprocess
import sys
from pathlib import Path

from PIL import Image

PROFILES = Path("/System/Library/ColorSync/Profiles")
SRGB = PROFILES / "sRGB Profile.icc"
P3 = PROFILES / "Display P3.icc"
VALUE = (191, 89, 77)
TOLERANCE = 4
REQUIRED = ("p3.png", "srgb.png")


def make(folder: Path) -> None:
    folder.mkdir(parents=True, exist_ok=True)
    for name, profile in (("srgb.png", SRGB), ("p3.png", P3)):
        Image.new("RGB", (96, 96), VALUE).save(folder / name, icc_profile=profile.read_bytes())
        ref = folder.parent / f"ref-{name}"
        subprocess.run(["sips", "-m", str(SRGB), str(folder / name), "--out", str(ref)], check=True,
                       capture_output=True)


def reference(refs: Path, name: str) -> list[int]:
    return list(Image.open(refs / f"ref-{name}").convert("RGB").getpixel((48, 48)))


def sample(shot: Image.Image, report: dict, origin: tuple[float, float], rect: dict) -> list[int]:
    scale = shot.width / report.get("screenWidth", shot.width / report["devicePixelRatio"])
    x = (origin[0] + rect["x"] + rect["w"] / 2) * scale
    y = (origin[1] + rect["y"] + rect["h"] / 2) * scale
    return list(shot.convert("RGB").getpixel((int(x), int(y))))


def window_origin(position_file: Path) -> tuple[float, float]:
    """The window's top left in points, as System Events reported it ("0, 25")."""
    numbers = [float(n) for n in position_file.read_text().replace(",", " ").split()[:2]]
    return numbers[0], numbers[1]


def check(shot_path: Path, report_path: Path, refs: Path, out: Path, position_file: Path) -> None:
    shot = Image.open(shot_path)
    report = json.loads(report_path.read_text())
    origin = window_origin(position_file)
    rows = []
    for kind, rects in (("original", report.get("rects", [])), ("thumbnail", report.get("thumbs", []))):
        for rect in rects:
            name = rect.get("name", "")
            if not name.endswith(".png"):
                continue
            if "w" not in rect:
                # A picture the page could not draw (a failed thumbnail shows words, not pixels).
                rows.append({"kind": kind, "name": name, "pass": False, "note": "no picture on screen"})
                continue
            want = reference(refs, name)
            got = sample(shot, report, origin, rect)
            diff = max(abs(a - b) for a, b in zip(want, got))
            rows.append({"kind": kind, "name": name, "expected_srgb": want, "screen_srgb": got,
                         "max_diff": diff, "pass": diff <= TOLERANCE})
    canvas = {r["name"]: r["rgb"] for r in report.get("readings", [])}
    for name, rgb in canvas.items():
        if rgb is None:
            rows.append({"kind": "canvas", "name": name, "pass": False, "note": "no reading"})
            continue
        want = reference(refs, name)
        diff = max(abs(a - b) for a, b in zip(want, rgb))
        rows.append({"kind": "canvas", "name": name, "expected_srgb": want, "screen_srgb": rgb,
                     "max_diff": diff, "pass": diff <= TOLERANCE})
    # Every picture on every route must have been checked: a missing sample is a failure to
    # measure, said so, not a silent pass.
    seen = {(r["kind"], r["name"]) for r in rows}
    for kind in ("original", "thumbnail", "canvas"):
        for name in REQUIRED:
            if (kind, name) not in seen:
                rows.append({"kind": kind, "name": name, "pass": False, "note": "not measured"})
    out.write_text(json.dumps({"untagged_value": VALUE, "tolerance": TOLERANCE, "rows": rows,
                               "displayP3": report.get("displayP3")}, indent=2))
    for r in rows:
        if "note" in r:
            print(f"{r['kind']:9} {r['name']:9} NOT MEASURED ({r['note']})")
            continue
        print(f"{r['kind']:9} {r['name']:9} expected {r['expected_srgb']} got {r['screen_srgb']} "
              f"diff {r['max_diff']} {'PASS' if r['pass'] else 'FAIL'}")


if __name__ == "__main__":
    if sys.argv[1] == "make":
        make(Path(sys.argv[2]))
    else:
        check(*(Path(a) for a in sys.argv[2:7]))
