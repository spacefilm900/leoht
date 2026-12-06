#!/bin/bash
# Gates 1, 2 and 6 on a macOS runner. Usage:
#   measure.sh <leoht-tauri executable> <leoht-ui executable> <xtask executable> <out dir>
# Writes JSON and text files into <out dir>. A slow number never fails the job (the summary
# reports it); a run that did not happen does (non-zero exit, after everything else ran).
set -uo pipefail
TAURI=$1
EGUI=$2
XTASK=$3
OUT=$(mkdir -p "$4" && cd "$4" && pwd)   # absolute: the apps below may run elsewhere
T=${RUNNER_TEMP:-/tmp}/lm9
HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$OUT" "$T"
# The block form of exec: a lone argument containing a space ("Leoht React.app") would otherwise be split by perl and fail silently.
limit() { perl -e 'alarm shift; exec { $ARGV[0] } @ARGV or die "cannot run $ARGV[0]: $!"' "$@"; }
now_ms() { python3 -c 'import time; print(int(time.time() * 1000))'; }
SEL=year-2000/folder-00000

echo "== libraries"
[ -d "$T/lib2411" ] || "$XTASK" gen-library --count 2411 --out "$T/lib2411"
[ -d "$T/lib100k" ] || "$XTASK" gen-library --count 100000 --per-folder 100000 --out "$T/lib100k"
du -sh "$T/lib2411" "$T/lib100k" | tee "$OUT/libraries.txt"

echo "== gate 2: time to first thumbnails, cold cache, three runs each (alternating)"
for i in 1 2 3; do
  rm -rf "$T/cache"
  LEOHT_CACHE_DIR="$T/cache" LEOHT_OPEN="$T/lib2411" LEOHT_SELECT=$SEL \
    LEOHT_BENCH_OUT="$OUT/first-tauri-$i.json" LEOHT_BENCH_SCROLL_SECONDS=4 \
    limit 300 "$TAURI" < /dev/null > "$OUT/first-tauri-$i.log" 2>&1; echo "tauri run $i: exit $?"
  rm -rf "$T/cache"
  start=$(now_ms)
  LEOHT_CACHE_DIR="$T/cache" LEOHT_SAMPLES_DIR="$T/lib2411" limit 300 "$EGUI" --smoke \
    > "$OUT/first-egui-$i.txt" 2>&1 || echo "egui run $i: exit $?"
  echo "wall_ms=$(( $(now_ms) - start ))" >> "$OUT/first-egui-$i.txt"
done

echo "== gate 1: scrolling 100,000 photos"
rm -rf "$T/cache100k"
LEOHT_CACHE_DIR="$T/cache100k" LEOHT_OPEN="$T/lib100k" LEOHT_SELECT=$SEL \
  LEOHT_BENCH_OUT="$OUT/scroll-100k.json" LEOHT_BENCH_SCROLL_SECONDS=20 \
  limit 900 "$TAURI" < /dev/null > "$OUT/scroll-100k.log" 2>&1; echo "scroll run: exit $?"; ls -la "$OUT"

echo "== gate 6: idle memory (2,411 photos open, 30 s after start, warm cache)"
webkit_kb() { ps -axo rss=,comm= | awk '/com.apple.WebKit/ {s += $1} END {print s + 0}'; }
before=$(webkit_kb)
# Both apps show the same folder (egui, with no saved preferences, opens the first folder that
# has photos of its own: the one in $SEL), so the two memory figures compare like with like.
LEOHT_CACHE_DIR="$T/cache" LEOHT_OPEN="$T/lib2411" LEOHT_SELECT=$SEL "$TAURI" < /dev/null > "$OUT/idle-tauri.log" 2>&1 &
pid=$!
sleep 30
{
  echo "tauri_main_rss_kb=$(ps -o rss= -p $pid | tr -d ' ')"
  echo "tauri_webkit_rss_kb=$(( $(webkit_kb) - before ))"
  ps -axo pid=,rss=,comm= | grep -E "com.apple.WebKit|leoht-tauri" | sed 's/^/  process: /'
} | tee "$OUT/memory-tauri.txt"
footprint "$pid" > "$OUT/footprint-tauri.txt" 2>&1 || true
for w in $(pgrep -f com.apple.WebKit); do footprint "$w" >> "$OUT/footprint-tauri-webkit.txt" 2>&1 || true; done
screencapture -x "$OUT/screen-tauri.png" || true
"$HERE/a11y.sh" "$OUT" || echo "a11y: exit $?"
kill $pid 2>/dev/null; wait $pid 2>/dev/null

LEOHT_CACHE_DIR="$T/cache" "$EGUI" "$T/lib2411" > "$OUT/idle-egui.log" 2>&1 &
pid=$!
sleep 30
echo "egui_rss_kb=$(ps -o rss= -p $pid | tr -d ' ')" | tee "$OUT/memory-egui.txt"
footprint "$pid" > "$OUT/footprint-egui.txt" 2>&1 || true
screencapture -x "$OUT/screen-egui.png" || true
kill $pid 2>/dev/null; wait $pid 2>/dev/null
echo "egui_exe_kb=$(du -sk "$EGUI" | cut -f1)" | tee -a "$OUT/size-egui.txt"
# Fail on a run that did not happen: a timed-out or crashed benchmark leaves no report.
missing=0
for f in first-tauri-1 first-tauri-2 first-tauri-3 scroll-100k; do
  [ -s "$OUT/$f.json" ] || { echo "MISSING REPORT: $f.json"; missing=1; }
done
exit $missing
