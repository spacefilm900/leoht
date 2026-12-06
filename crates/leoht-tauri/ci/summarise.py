"""Turns the LM-9 measurement folder into a Markdown summary and results.json.

Usage: summarise.py <results dir>. Missing files are reported as "not measured", never guessed.
"""

import json
import re
import statistics
import sys
from pathlib import Path

D = Path(sys.argv[1])


def load(name):
    p = D / name
    try:
        return json.loads(p.read_text())
    except (OSError, ValueError):
        return None


def kv(name):
    p = D / name
    out = {}
    if p.exists():
        for line in p.read_text().splitlines():
            m = re.match(r"^(\w+)=(.*)$", line.strip())
            if m:
                out[m.group(1)] = m.group(2)
    return out


def median(values):
    values = [v for v in values if isinstance(v, (int, float))]
    return round(statistics.median(values)) if values else None


res = {}
tauri = [load(f"first-tauri-{i}.json") or {} for i in (1, 2, 3)]
egui = [kv(f"first-egui-{i}.txt") for i in (1, 2, 3)]
egui_ok = ["smoke ok" in (D / f"first-egui-{i}.txt").read_text() if (D / f"first-egui-{i}.txt").exists() else False
           for i in (1, 2, 3)]
res["first_thumb_ms_tauri"] = [t.get("firstThumbMs") for t in tauri]
# A run that timed out has an elapsed time but did not settle: shown as such, not averaged.
res["settled_ms_tauri"] = [t.get("settledMs") if t.get("settled") else None for t in tauri]
res["settled_ms_egui_smoke"] = [int(e["wall_ms"]) if "wall_ms" in e and ok else None for e, ok in zip(egui, egui_ok)]
res["egui_smoke_ok"] = egui_ok
scroll = load("scroll-100k.json") or {}
res["scroll"] = scroll
mem_t, mem_e = kv("memory-tauri.txt"), kv("memory-egui.txt")
res["memory_kb"] = {**mem_t, **mem_e}
size, size_e = kv("size.txt"), kv("size-egui.txt")
res["size_kb"] = {**size, **size_e}
colour = load("colour.json") or {}
res["colour"] = colour
roles = (D / "ax-roles.txt").read_text() if (D / "ax-roles.txt").exists() else ""
keys = (D / "keys.txt").read_text() if (D / "keys.txt").exists() else ""
res["ax_roles"] = roles
res["keys"] = keys
(D / "results.json").write_text(json.dumps(res, indent=2))


def ms(v):
    return "did not finish" if v is None else f"{v:,.0f} ms"


def frames(f):
    if not f:
        return "not measured"
    return (f"{f['count']} frames: p50 {f['p50']:.1f} ms, p95 {f['p95']:.1f}, p99 {f['p99']:.1f}, "
            f"max {f['max']:.1f}; over 20 ms {f['over20ms']}, over 33 ms {f['over33ms']}")


lines = ["## LM-9 React + Tauri proof: measurements (macos-15 runner)", ""]
lines.append("| Gate | Measurement | Result |")
lines.append("|---|---|---|")
st = scroll.get("scrollSteady", {}).get("frameMs")
fa = scroll.get("scrollFast", {}).get("frameMs")
lines.append(f"| 1 scrolling, {scroll.get('photos', '?')} photos | steady 3,000 pt/s | {frames(st)} |")
lines.append(f"| 1 | fast 12,000 pt/s | {frames(fa)} |")
look = scroll.get("scrollLook", {}).get("drawnShareAvg")
lines.append(f"| 1 | tiles on screen showing their picture while scrolling 3,000 pt/s | "
             f"{'–' if look is None else f'{look:.0%}'} |")
lines.append(f"| 1 | jump to the middle, until settled | {ms(scroll.get('jumpSettleMs') if scroll.get('jumpSettled') else None)} |")
lines.append(f"| 1 | page elements (DOM nodes) with 100,000 photos | {scroll.get('domNodes', '–')} |")
tw = scroll.get("thumbnailWaitMs") or {}
if tw.get("count"):
    lines.append(f"| 1 | leoht:// request to bytes sent (Rust side) | {tw['count']} requests: p50 "
                 f"{tw['p50']:.1f} ms, p95 {tw['p95']:.1f} ms |")
lines.append(f"| 2 first thumbnail, 2,411 photos, cold | React (3 runs) | "
             f"{', '.join(ms(v) for v in res['first_thumb_ms_tauri'])} (median {ms(median(res['first_thumb_ms_tauri']))}) |")
lines.append(f"| 2 settled (scan done, screen drawn) | React (3 runs) | "
             f"{', '.join(ms(v) for v in res['settled_ms_tauri'])} (median {ms(median(res['settled_ms_tauri']))}) |")
lines.append(f"| 2 settled | egui `--smoke` (3 runs, no window) | "
             f"{', '.join(ms(v) for v in res['settled_ms_egui_smoke'])} (median {ms(median(res['settled_ms_egui_smoke']))}); ok {egui_ok} |")
for row in colour.get("rows", []):
    lines.append(f"| 3 colour | {row['kind']} {row['name']} | expected sRGB {row['expected_srgb']}, got "
                 f"{row['screen_srgb']} (diff {row['max_diff']}) **{'PASS' if row['pass'] else 'FAIL'}** |")
role_summary = ", ".join(l.strip() for l in roles.splitlines()[:12]) or "not measured"
lines.append(f"| 4 accessibility | roles macOS sees (top 12) | {role_summary} |")
lines.append(f"| 4 keyboard | window title after Tab, Down, Down, Right, Right, Left | "
             f"{' → '.join(keys.splitlines()) or 'not measured'} |")
lines.append(f"| 6 size | React app / zip / executable | {size.get('app_kb', '–')} KB / {size.get('zip_kb', '–')} KB / "
             f"{size.get('exe_kb', '–')} KB ({size.get('archs', '?')}, macOS {size.get('minos', '?')}+) |")
lines.append(f"| 6 size | egui executable (its whole app) | {size_e.get('egui_exe_kb', '–')} KB |")
lines.append(f"| 5 licences | build-time MPL crates found in the program (strings) | "
             f"{size.get('cssparser_mentions', 'not measured')} |")
lines.append(f"| 6 idle memory (RSS) | React: app + WebKit processes | {mem_t.get('tauri_main_rss_kb', '–')} KB + "
             f"{mem_t.get('tauri_webkit_rss_kb', '–')} KB |")
lines.append(f"| 6 idle memory (RSS) | egui | {mem_e.get('egui_rss_kb', '–')} KB |")
text = "\n".join(lines) + "\n"
(D / "summary.md").write_text(text)
print(text)
