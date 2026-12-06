#!/bin/bash
# Packages the built app for Keith: an ad-hoc signature (Apple Silicon needs one; this is not a
# Developer ID signature or notarisation), a README, and a zip made with ditto (keeps the
# executable bit and the signature). Usage: package.sh <Leoht React.app> <out dir>
set -euo pipefail
APP=$1
OUT=$2
HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$OUT/leoht-react-proof"
rm -rf "$OUT/leoht-react-proof/Leoht React.app"
ditto "$APP" "$OUT/leoht-react-proof/Leoht React.app"
codesign --force --deep --sign - "$OUT/leoht-react-proof/Leoht React.app"
codesign --verify --strict "$OUT/leoht-react-proof/Leoht React.app"
cp "$HERE/README.txt" "$OUT/leoht-react-proof/README.txt"
(cd "$OUT" && rm -f leoht-react-proof-macos-arm64.zip \
  && ditto -c -k --sequesterRsrc --keepParent leoht-react-proof leoht-react-proof-macos-arm64.zip)
EXE="$OUT/leoht-react-proof/Leoht React.app/Contents/MacOS/leoht-tauri"
{
  echo "app_kb=$(du -sk "$OUT/leoht-react-proof/Leoht React.app" | cut -f1)"
  echo "zip_kb=$(du -sk "$OUT/leoht-react-proof-macos-arm64.zip" | cut -f1)"
  echo "exe_kb=$(du -sk "$EXE" | cut -f1)"
  echo "archs=$(lipo -archs "$EXE")"
  # Gate 5: the build-time-only MPL crates (cssparser, selectors) must not be in the program.
  echo "cssparser_mentions=$(strings - "$EXE" | grep -ci -e cssparser -e 'selectors::' || true)"
  echo "minos=$(vtool -show-build "$EXE" | awk '/minos/ {print $2}')"
} | tee "$OUT/size.txt"
