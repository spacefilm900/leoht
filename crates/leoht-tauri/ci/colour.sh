#!/bin/bash
# Gate 3 on a macOS runner. Usage: colour.sh <leoht-tauri executable> <out dir>
set -uo pipefail
TAURI=$1
OUT=$2
HERE=$(cd "$(dirname "$0")" && pwd)
T=${RUNNER_TEMP:-/tmp}/lm9-colour
rm -rf "$T" && mkdir -p "$T" "$OUT"
python3 -m venv "$T/venv" && "$T/venv/bin/pip" -q install pillow
PY="$T/venv/bin/python"
"$PY" "$HERE/colour.py" make "$T/pictures"
# The same two files as a library too, so the grid shows the engine's thumbnails of them.
mkdir -p "$T/library" && cp "$T/pictures/"*.png "$T/library/"
LEOHT_CACHE_DIR="$T/cache" LEOHT_OPEN="$T/library" LEOHT_COLOUR_DIR="$T/pictures" \
  LEOHT_COLOUR_OUT="$OUT/colour-report.json" "$TAURI" > "$OUT/colour.log" 2>&1 &
pid=$!
sleep 20
screencapture -x "$OUT/screen-colour.png" || echo "screencapture: exit $?"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
sips -g profile "$OUT/screen-colour.png" | tee "$OUT/screen-profile.txt"
sips -m "/System/Library/ColorSync/Profiles/sRGB Profile.icc" "$OUT/screen-colour.png" \
  --out "$T/screen-srgb.png" > /dev/null
system_profiler SPDisplaysDataType > "$OUT/display.txt" 2>&1 || true
"$PY" "$HERE/colour.py" check "$T/screen-srgb.png" "$OUT/colour-report.json" "$T" "$OUT/colour.json" \
  | tee "$OUT/colour.txt"
