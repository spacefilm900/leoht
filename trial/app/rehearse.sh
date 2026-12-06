#!/bin/sh
# Cold-start rehearsal of the Gt-BRW trial zip (ADR-0010 section 10; docs/process/trials/gt-brw.md).
#
#   trial/app/rehearse.sh <leoht-trial-macos-arm64.zip> [--report FILE]
#
# Plays the first-time user as far as a script can: unzips into an empty Downloads folder
# under an empty HOME, marks the folder as downloaded (quarantine, on macOS), runs the exact
# first-launch line from the README (with `open` replaced by a --smoke run, which needs no
# screen), and checks that the sample photos are byte for byte unchanged and that nothing was
# written outside the trial folder. Writes a Markdown record; exit 1 if anything failed.
#
# NOT TESTED here, by design: a real Gatekeeper prompt, the real window, the Mac folder
# dialog, and a person reading the screen. Those are Keith's trial steps.

set -u
ZIP=${1:?usage: rehearse.sh <trial.zip> [--report FILE]}
shift
REPORT=""
[ "${1:-}" = "--report" ] && REPORT=$2
ZIP=$(cd "$(dirname "$ZIP")" && pwd -P)/$(basename "$ZIP")
WORK=$(mktemp -d "${TMPDIR:-/tmp}/leoht-app-rehearsal.XXXXXX") || exit 1
# The workspace goes on any exit; the record is copied to REPORT (outside it) first.
trap 'rm -rf "$WORK"' EXIT
HOME_DIR="$WORK/home"
mkdir -p "$HOME_DIR/Downloads"
FAILED=0
OUT="$WORK/record.md"
row() { echo "| $1 | $2 | $3 |" >> "$OUT"; [ "$2" = FAIL ] && FAILED=1; return 0; }
hashes() { (cd "$1" && find . -type f -print0 | sort -z | xargs -0 shasum -a 256); }

echo "# Gt-BRW trial rehearsal ($(uname -s) $(uname -m), $(date -u +%Y-%m-%dT%H:%MZ))" > "$OUT"
echo "| Step | Result | Evidence |" >> "$OUT"
echo "|---|---|---|" >> "$OUT"

if (cd "$HOME_DIR/Downloads" && unzip -q "$ZIP"); then
    row "unzip into Downloads" PASS "$(ls "$HOME_DIR/Downloads/leoht-trial" | tr '\n' ' ')"
else
    row "unzip into Downloads" FAIL "unzip failed"
fi
TRIAL="$HOME_DIR/Downloads/leoht-trial"
APP_EXE="$TRIAL/Leoht.app/Contents/MacOS/leoht-ui"
if [ "$(uname -s)" = Darwin ]; then
    if xattr -w com.apple.quarantine "0081;00000000;Safari;" "$TRIAL/Leoht.app" 2>"$WORK/qa" \
        && xattr -p com.apple.quarantine "$TRIAL/Leoht.app" >/dev/null 2>&1; then
        row "marked as downloaded (quarantine)" PASS "com.apple.quarantine set"
        marked=1
    else
        row "marked as downloaded (quarantine)" FAIL "could not set the mark: $(cat "$WORK/qa")"
    fi
    archs=$(lipo -archs "$APP_EXE" 2>&1)
    [ "$archs" = arm64 ] && row "arm64 only" PASS "$archs" || row "arm64 only" FAIL "$archs"
    minos=$(vtool -show-build "$APP_EXE" 2>&1 | awk '/minos/ {print $2}')
    [ "$minos" = 15.0 ] && row "needs macOS 15.0" PASS "minos $minos" || row "needs macOS 15.0" FAIL "minos $minos"
    if codesign --verify --strict "$TRIAL/Leoht.app" 2>"$WORK/cs"; then
        row "ad-hoc signature valid after unzip" PASS "$(codesign -dv "$TRIAL/Leoht.app" 2>&1 | grep Signature)"
    else
        row "ad-hoc signature valid after unzip" FAIL "$(cat "$WORK/cs")"
    fi
    # The README's first-launch line (UX-011): finds Leoht.app under Downloads, then
    # clears quarantine and opens it only when exactly one copy is present. `open` is
    # replaced with `true` so a headless runner does not launch the window; the smoke
    # run below is the stand-in for that part.
    readme_line=$(grep -F 'find ~/Downloads -maxdepth 3 -name Leoht.app' "$TRIAL/README.txt" 2>/dev/null | head -1 | sed 's/^ *//')
    run_line=$(printf '%s' "$readme_line" | sed 's/ && open "\$APP"/ \&\& true/')
    line_ok=0
    case "$readme_line" in
        *'find ~/Downloads -maxdepth 3 -name Leoht.app'*'COUNT='*'xattr -dr com.apple.quarantine "$APP"'*'open "$APP"'*'More than one Leoht.app found'*)
            line_ok=1
            ;;
    esac
    if [ "${marked:-0}" != 1 ]; then
        row "README xattr line" FAIL "not tried: there was no quarantine mark to remove"
    elif [ -z "$readme_line" ]; then
        row "README xattr line" FAIL "no first-launch line in README.txt"
    elif [ "$line_ok" != 1 ]; then
        row "README xattr line" FAIL "unexpected line: $readme_line"
    elif found=$(HOME="$HOME_DIR" sh -c "$run_line"); then
        left=$(xattr -lr "$TRIAL" 2>/dev/null | grep -c quarantine)
        if [ "$found" = "$TRIAL/Leoht.app" ] && [ "$left" = 0 ]; then
            row "README xattr line" PASS "found $found; no quarantine mark left"
        else
            row "README xattr line" FAIL "found '$found'; $left marks left"
        fi
    else
        row "README xattr line" FAIL "start line failed"
    fi
    # UX-011: macOS Archive Utility may unpack as "leoht-trial 2". The same line must
    # still find Leoht.app. Restore the original folder name afterwards so later
    # checks (samples, data dir, smoke) keep their usual paths.
    RENAMED="$HOME_DIR/Downloads/leoht-trial 2"
    if [ "${marked:-0}" = 1 ] && [ "$line_ok" = 1 ] && [ -d "$TRIAL" ]; then
        mv "$TRIAL" "$RENAMED"
        if xattr -w com.apple.quarantine "0081;00000000;Safari;" "$RENAMED/Leoht.app" 2>"$WORK/qa2" \
            && found=$(HOME="$HOME_DIR" sh -c "$run_line"); then
            left=$(xattr -lr "$RENAMED" 2>/dev/null | grep -c quarantine)
            if [ "$found" = "$RENAMED/Leoht.app" ] && [ "$left" = 0 ]; then
                row "start line finds a renamed unzip folder" PASS "found $found; no quarantine mark left"
            else
                row "start line finds a renamed unzip folder" FAIL "found '$found'; $left marks left"
            fi
        else
            row "start line finds a renamed unzip folder" FAIL "start line failed: $(cat "$WORK/qa2" 2>/dev/null)"
        fi
        if [ -d "$RENAMED" ] && [ ! -d "$TRIAL" ]; then
            mv "$RENAMED" "$TRIAL"
        fi
    else
        row "start line finds a renamed unzip folder" FAIL "not tried: the README line did not run first"
    fi
    # Two copies must not open or clear either: list both and stop.
    if [ "${marked:-0}" = 1 ] && [ "$line_ok" = 1 ] && [ -d "$TRIAL" ]; then
        mkdir -p "$RENAMED"
        cp -R "$TRIAL/Leoht.app" "$RENAMED/"
        if xattr -w com.apple.quarantine "0081;00000000;Safari;" "$TRIAL/Leoht.app" 2>"$WORK/qa3" \
            && xattr -w com.apple.quarantine "0081;00000000;Safari;" "$RENAMED/Leoht.app" 2>>"$WORK/qa3" \
            && out=$(HOME="$HOME_DIR" sh -c "$run_line"); then
            left_trial=$(xattr -lr "$TRIAL/Leoht.app" 2>/dev/null | grep -c quarantine)
            left_extra=$(xattr -lr "$RENAMED/Leoht.app" 2>/dev/null | grep -c quarantine)
            if printf '%s\n' "$out" | grep -q "More than one Leoht.app found" \
                && printf '%s\n' "$out" | grep -Fq "$TRIAL/Leoht.app" \
                && printf '%s\n' "$out" | grep -Fq "$RENAMED/Leoht.app" \
                && [ "$left_trial" != 0 ] && [ "$left_extra" != 0 ]; then
                row "start line refuses two copies" PASS "listed both; neither quarantine mark removed"
            else
                row "start line refuses two copies" FAIL "out='$out'; marks $left_trial $left_extra"
            fi
        else
            row "start line refuses two copies" FAIL "start line failed: $(cat "$WORK/qa3" 2>/dev/null)"
        fi
        rm -rf "$RENAMED"
        # The two-copy test re-quarantined the original app; clear it again so later
        # steps match a successful first launch.
        xattr -dr com.apple.quarantine "$TRIAL/Leoht.app" 2>/dev/null || true
    else
        row "start line refuses two copies" FAIL "not tried: the README line did not run first"
    fi
else
    row "arm64, minimum system, signature, xattr" "NOT TESTED" "not on macOS"
fi
before=$(hashes "$TRIAL/samples")
find "$HOME_DIR" -type f ! -path "$TRIAL/*" | sort > "$WORK/home-before"
# No inherited folder overrides: the run must find its folders next to the app.
smoke=$(env -u LEOHT_DATA_DIR -u LEOHT_CACHE_DIR -u LEOHT_SAMPLES_DIR HOME="$HOME_DIR" "$APP_EXE" --smoke 2>&1)
case "$smoke" in
    *"smoke ok"*"samples opened true"*) row "first launch (--smoke, samples)" PASS "$smoke" ;;
    *) row "first launch (--smoke, samples)" FAIL "$smoke" ;;
esac
after=$(hashes "$TRIAL/samples")
[ "$before" = "$after" ] && row "samples byte for byte unchanged" PASS "$(echo "$before" | wc -l | tr -d ' ') files" \
    || row "samples byte for byte unchanged" FAIL "hashes differ"
[ -d "$TRIAL/data/cache" ] && row "working files in leoht-trial/data" PASS "$(find "$TRIAL/data" -type f | wc -l | tr -d ' ') files" \
    || row "working files in leoht-trial/data" FAIL "no data/cache folder"
find "$HOME_DIR" -type f ! -path "$TRIAL/*" | sort > "$WORK/home-after"
if cmp -s "$WORK/home-before" "$WORK/home-after"; then
    row "nothing written outside leoht-trial" PASS "home unchanged"
else
    row "nothing written outside leoht-trial" FAIL "$(comm -13 "$WORK/home-before" "$WORK/home-after" | head -5 | tr '\n' ' ')"
fi
row "real window, Gatekeeper, folder dialog, a person" "NOT TESTED" "Keith's trial steps"
if [ -n "$REPORT" ] && ! cp "$OUT" "$REPORT"; then
    echo "rehearse.sh: could not write the record to $REPORT" >&2
    FAILED=1
fi
cat "$OUT"
exit $FAILED
