#!/bin/sh
# Cold-start rehearsal of the Gt-LIB trial zip (docs/process/phase-gates.md, T1 to T10).
#
#   trial/rehearse.sh <trial.zip> [--normal-binary PATH] [--report FILE] [--check-url]
#
# Plays the first-time user as closely as a script can: a clean folder, an empty HOME, a
# stripped PATH with no Rust toolchain, the quarantine mark macOS puts on downloads (on
# macOS), the exact first-launch line from the README, then every step of the checklist.
# Writes a Markdown record (stdout, and FILE if given). Exit 1 if anything failed.
#
# What it cannot do is in the record: a real Gatekeeper prompt, a real browser download,
# and a person reading the output.

set -u

ZIP=${1:?usage: rehearse.sh <trial.zip> [--normal-binary PATH] [--report FILE]}
shift
NORMAL=""
REPORT=""
CHECK_URL=""
while [ $# -gt 0 ]; do
    case "$1" in
        --normal-binary) NORMAL=$2; shift 2 ;;
        --report) REPORT=$2; shift 2 ;;
        --check-url) CHECK_URL=1; shift ;;
        *) echo "unknown argument $1" >&2; exit 2 ;;
    esac
done

REPO=$(cd "$(dirname "$0")/.." && pwd -P)
ZIP=$(cd "$(dirname "$ZIP")" && pwd -P)/$(basename "$ZIP")
WORK=$(mktemp -d "${TMPDIR:-/tmp}/leoht-rehearsal.XXXXXX")
HOME_DIR="$WORK/home"
DOWNLOADS="$WORK/Downloads"
mkdir "$HOME_DIR" "$DOWNLOADS"
SAFE_PATH=/usr/bin:/bin:/usr/sbin:/sbin
OS=$(uname -s)
FAILED=0
ROWS="$WORK/rows"
mkdir "$ROWS"

# A first-time user's shell: nothing from the developer's environment.
user() { env -i HOME="$HOME_DIR" PATH="$SAFE_PATH" TERM=dumb LANG=en_US.UTF-8 "$@"; }
row() { # id, PASS|FAIL|NOT TESTED, evidence
    printf '| %s | %s | %s |\n' "$1" "$2" "$3" >"$ROWS/$(printf '%s' "$1" | tr -c 'A-Za-z0-9' '_')"
    [ "$2" = FAIL ] && FAILED=1
    printf '%s: %s\n' "$1" "$2" >&2
    return 0
}
fingerprint() {
    (cd "$1" && find . -type f -print | LC_ALL=C sort | while IFS= read -r f; do
        shasum -a 256 "$f"
    done | shasum -a 256 | cut -d' ' -f1)
}
contains() { printf '%s' "$1" | grep -q -- "$2"; }

# ---- T2: no toolchain on the user's PATH --------------------------------------------
# A Mac has no cargo in /usr/bin. If this machine does (a developer box), use a private PATH
# holding only symlinks to the ordinary system tools the trial needs, and say so.
PATH_NOTE="PATH=$SAFE_PATH"
if user sh -c 'command -v cargo || command -v rustc || command -v rustup' >/dev/null 2>&1; then
    TOOLS="$WORK/bin"
    mkdir "$TOOLS"
    for tool in sh env unzip find sort cut grep sed awk cat ls cp mv rm mkdir dirname basename \
        uname date wc tr head tail sleep pwd shasum perl stat xattr; do
        found=$(command -v "$tool" 2>/dev/null) && [ -x "$found" ] && ln -s "$found" "$TOOLS/$tool"
    done
    SAFE_PATH="$TOOLS"
    PATH_NOTE="private PATH of symlinks to ordinary system tools only (this machine has cargo and rustc in /usr/bin, which a Mac does not)"
fi
if user sh -c 'command -v cargo || command -v rustc || command -v rustup' >/dev/null 2>&1; then
    row T2 FAIL "a Rust tool is still on the stripped PATH ($SAFE_PATH)"
else
    TOOLCHAIN=ok
fi

# ---- Unzip as a user would, then mark everything as downloaded ------------------------
START=$(date +%s)
user unzip -q "$ZIP" -d "$DOWNLOADS" || { row T1 FAIL "the zip does not unzip"; }
FOLDER="$DOWNLOADS/leoht-trial"
[ -d "$FOLDER" ] || { echo "no leoht-trial folder in the zip" >&2; exit 1; }
TOP=$(ls "$DOWNLOADS" | wc -l | tr -d ' ')
SAMPLE_BEFORE=$(fingerprint "$FOLDER/samples")
[ ${#SAMPLE_BEFORE} = 64 ] || { echo "could not fingerprint the samples" >&2; exit 1; }
QUARANTINED=no
if [ "$OS" = Darwin ]; then
    find "$FOLDER" -exec xattr -w com.apple.quarantine "0083;5f000000;Safari;" {} \; 2>/dev/null \
        && QUARANTINED=yes
fi

# ---- T4: the documented first-launch line (this is what the user pastes) ---------------
LINE=$(grep 'xattr -dr com.apple.quarantine' "$FOLDER/README.txt" | head -n 1 | sed 's/^ *//')
RUN_LINE=$(printf '%s' "$LINE" | sed "s#~/Downloads#$DOWNLOADS#")
if ! user sh -c 'command -v xattr' >/dev/null 2>&1; then
    RUN_LINE=$(printf '%s' "$RUN_LINE" | sed 's#xattr -dr com.apple.quarantine \. && ##')
    XATTR_NOTE="not macOS: the xattr part of the line was skipped"
else
    XATTR_NOTE="the xattr part ran"
fi
FIRST=$(user sh -c "$RUN_LINE" 2>&1)
FIRST_CODE=$?
FIRST_SECONDS=$(( $(date +%s) - START ))
echo "$FIRST" >"$WORK/first.txt"
if [ "$FIRST_CODE" = 0 ] && contains "$FIRST" "18 photos" && contains "$FIRST" "Unchanged. Leoht only read" && [ "$FIRST_SECONDS" -le 300 ]; then
    row T8 PASS "unzip to first complete result: ${FIRST_SECONDS} s (limit 300 s)"
else
    row T8 FAIL "first launch failed or took too long (exit $FIRST_CODE, ${FIRST_SECONDS} s, limit 300 s): $(printf '%s' "$FIRST" | tail -n 3 | tr '\n' ' ')"
fi
if [ "$OS" = Darwin ]; then
    LEFT=$(xattr -lr "$FOLDER" 2>/dev/null | grep -c 'com.apple.quarantine')
    if [ "$(uname -m)" != arm64 ]; then
        row T4 "NOT TESTED" "macOS on $(uname -m), not Apple silicon (arm64)"
    elif [ "$QUARANTINED" = yes ] && [ "$LEFT" = 0 ]; then
        row T4 PASS "Apple silicon runner ($(uname -m)); quarantine mark set on every file, gone after the first-launch line. Real Gatekeeper UI not exercised"
    else
        row T4 FAIL "quarantine set: $QUARANTINED; marks left after the line: $LEFT"
    fi
else
    row T4 "NOT TESTED" "$OS $(uname -m) is not macOS arm64; $XATTR_NOTE"
fi

# ---- Checklist steps (the commands from docs/process/trials/gt-lib.md) ------------------
step() { # name, command... ; runs in the trial folder as the user
    name=$1; shift
    OUT=$(user sh -c "cd '$FOLDER' && $*" 2>&1); CODE=$?
    printf '%s\n' "$OUT" >"$WORK/step-$name.txt"
    return $CODE
}
STEPS_OK=yes
fail_step() { STEPS_OK="no ($1)"; }

step scan './try.sh scan samples' && contains "$OUT" "0 new, 0 changed, 0 removed, 18 unchanged" || fail_step rescan
step damaged './try.sh list --damaged samples' && contains "$OUT" "to-check/empty.jpg" && contains "$OUT" "to-check/cut-off.jpg" || fail_step damaged
step listing './try.sh list samples' && ! contains "$OUT" "not-listed" && ! contains "$OUT" "README-samples" || fail_step listing
step watch './try.sh watch-demo' && contains "$OUT" "Unchanged." \
    && [ "$(printf '%s\n' "$OUT" | grep -c '^change: ')" -ge 3 ] \
    && [ "$(printf '%s\n' "$OUT" | grep -c '^change: [1-9][0-9]* new')" -ge 1 ] \
    && [ "$(printf '%s\n' "$OUT" | grep -c ', [1-9][0-9]* removed')" -ge 2 ] || fail_step watch-demo
step verify './try.sh verify samples' && contains "$OUT" "in sync" || fail_step verify
step rebuild './try.sh rebuild samples' && contains "$OUT" "18 new" || fail_step rebuild
step info './try.sh info samples' && contains "$OUT" "photos: 18" || fail_step info
step look './try.sh look' || fail_step look # opens Finder windows on a Mac

# Friction found by Keith's trial: a leading "leoht" is accepted, and a mistyped folder gets a tip.
step leohtword './try.sh leoht scan samples' && contains "$OUT" "No need to type leoht" && contains "$OUT" "18 unchanged" || fail_step leoht-word
step mistyped './try.sh scan no-such-folder'
{ [ "$CODE" = 1 ] && contains "$OUT" "drag the folder"; } || fail_step mistyped-tip

# Own folder: a copy of three samples somewhere else, scanned, listed, thumbnailed, verified.
MINE="$WORK/MyPictures"
mkdir -p "$MINE/trip"
cp "$FOLDER/samples/family/"birthday-*.jpg "$MINE/trip/"
MINE_BEFORE=$(fingerprint "$MINE")
step own "./try.sh scan '$MINE' && ./try.sh thumbs '$MINE' && ./try.sh verify '$MINE'" \
    && contains "$OUT" "3 photos" || fail_step own-folder
[ "$MINE_BEFORE" = "$(fingerprint "$MINE")" ] || fail_step own-folder-modified

step feedback './try.sh feedback'
FB_CODE=$?
LINK=$(printf '%s\n' "$OUT" | grep '^https://' | head -n 1)
TEMPLATE="$REPO/.github/ISSUE_TEMPLATE/trial.md"
case "$LINK" in
    https://github.com/spacefilm900/leoht/issues/new\?template=trial.md\&labels=trial\&title=*\&body=*)
        if [ "$FB_CODE" = 0 ] && contains "$OUT" "leoht: " && contains "$OUT" "platform: " && [ -f "$TEMPLATE" ]; then
            row T7 PASS "one link (${#LINK} characters) with the version and platform pre-filled; the trial.md issue template it names exists. Creating a real issue was not tried (Keith, t43u: for this trial Keith gives feedback in the Leoht Master chat, which satisfies T7 for him; the link serves later testers)"
        else
            row T7 FAIL "feedback output incomplete or template missing"
        fi ;;
    *) row T7 FAIL "no well-formed feedback link in the output of ./try.sh feedback" ;;
esac

# ---- T5: originals not modified -------------------------------------------------------
SAMPLE_AFTER=$(fingerprint "$FOLDER/samples")
if [ "$SAMPLE_BEFORE" = "$SAMPLE_AFTER" ] && [ ${#SAMPLE_AFTER} = 64 ] && [ "$STEPS_OK" = yes ]; then
    row T5 PASS "hash of all sample files and names identical before and after every checklist step ($SAMPLE_AFTER); the copied own-folder test also unchanged"
else
    row T5 FAIL "samples before $SAMPLE_BEFORE, after $SAMPLE_AFTER; steps: $STEPS_OK"
fi
if [ "$STEPS_OK" = yes ]; then
    row "Checklist commands" PASS "scan, list, list --damaged, watch-demo, verify, rebuild, info, look, own folder and feedback all behaved as the checklist says"
else
    row "Checklist commands" FAIL "$STEPS_OK"
fi

# ---- T6: at most 10 items --------------------------------------------------------------
CHECKLIST="$REPO/docs/process/trials/gt-lib.md"
ITEMS=$(awk '/^## What to try/{on=1;next} /^## /{on=0} on && /^[0-9]+\. /{n++} END{print n+0}' "$CHECKLIST")
if [ "$ITEMS" -ge 1 ] && [ "$ITEMS" -le 10 ]; then
    row T6 PASS "$ITEMS items in the checklist (limit 10)"
else
    row T6 FAIL "$ITEMS items in the checklist (limit 10)"
fi

# ---- T3: samples and provenance ----------------------------------------------------------
HEIC=$(find "$FOLDER/samples" \( -iname '*.heic' -o -iname '*.heif' \) | wc -l | tr -d ' ')
PHOTOS=$(find "$FOLDER/samples" -type f \( -name '*.jpg' -o -name '*.png' \) -not -path '*/.hidden-folder/*' | wc -l | tr -d ' ')
if [ "$HEIC" = 0 ] && [ "$PHOTOS" = 18 ] && grep -qi 'trial' "$REPO/tests/fixtures/PROVENANCE.md"; then
    row T3 PASS "$PHOTOS JPEG/PNG sample photos, no HEIC, generated from code; provenance entry present in tests/fixtures/PROVENANCE.md"
else
    row T3 FAIL "photos $PHOTOS (want 18), HEIC files $HEIC, provenance entry: $(grep -ci trial "$REPO/tests/fixtures/PROVENANCE.md")"
fi

# ---- T10: off in normal builds -----------------------------------------------------------
if [ -n "$NORMAL" ]; then
    "$NORMAL" trial feedback >/dev/null 2>&1; CODE=$?
    if [ "$CODE" = 2 ]; then
        row T10 PASS "the normal build answers \`trial feedback\` with a usage error (exit 2); the trial zip's binary has the command"
    else
        row T10 FAIL "the normal build exited $CODE for \`trial feedback\` (want 2)"
    fi
else
    row T10 "NOT TESTED" "no --normal-binary given"
fi

# ---- T9 and T1: throw it away -------------------------------------------------------------
# Files the run left inside the folder besides the documented ones (for example Finder's .DS_Store
# after `look`). They go when the folder goes, so this is information, not a failure.
EXTRA_IN_FOLDER=$(find "$FOLDER" -newer "$ZIP" ! -path "$FOLDER/samples*" ! -path "$FOLDER/watch-demo*" ! -path "$FOLDER/cache*" ! -path "$FOLDER" | sed "s#^$FOLDER/##" | tr '\n' ' ')
rm -rf "$FOLDER"
HOME_FILES=$(find "$HOME_DIR" | wc -l | tr -d ' ')
REMAIN=$(ls -A "$DOWNLOADS" | wc -l | tr -d ' ')
if [ "$HOME_FILES" = 1 ] && [ "$REMAIN" = 0 ]; then
    row T9 PASS "after deleting the folder: nothing left in the Downloads folder or in HOME; everything Leoht wrote (cache, watch-demo copy) was inside the trial folder. Other new files inside the folder: ${EXTRA_IN_FOLDER:-none}"
else
    row T9 FAIL "items left in HOME: $((HOME_FILES - 1)); in Downloads: $REMAIN"
fi
[ "${TOOLCHAIN:-}" = ok ] && row T2 PASS "no cargo, rustc or rustup on the user PATH ($PATH_NOTE); the whole rehearsal ran there"
DOWNLOAD_URL=$(grep -o 'https://github.com/[^)]*releases/download/[^)]*\.zip' "$CHECKLIST" | head -n 1)
if [ "$TOP" != 1 ]; then
    row T1 FAIL "the zip unpacks to $TOP top-level items"
elif [ -z "$DOWNLOAD_URL" ]; then
    row T1 PARTIAL "the zip unpacks to exactly one folder with one command to run, but the checklist has no download link"
elif [ -n "$CHECK_URL" ]; then
    if curl -fsIL "$DOWNLOAD_URL" >/dev/null 2>&1; then
        row T1 PASS "one download link in the checklist ($DOWNLOAD_URL) that resolves; the zip unpacks to exactly one folder with one command to run"
    else
        row T1 FAIL "the download link in the checklist does not resolve: $DOWNLOAD_URL"
    fi
else
    row T1 PARTIAL "one download link is in the checklist ($DOWNLOAD_URL); not fetched in this run (pass --check-url once published)"
fi

# ---- The record -----------------------------------------------------------------------------
{
    echo "## Cold-start rehearsal"
    echo
    echo "- Date: $(date -u '+%Y-%m-%d %H:%M UTC')"
    echo "- Machine: $OS $(uname -m)$( [ "$OS" = Darwin ] && printf ' (macOS %s)' "$(sw_vers -productVersion 2>/dev/null)" )"
    echo "- Zip: $(basename "$ZIP"), $(wc -c <"$ZIP" | tr -d ' ') bytes, sha256 $(shasum -a 256 "$ZIP" | cut -d' ' -f1)"
    echo "- Environment: clean folder, empty HOME, $PATH_NOTE, no Rust toolchain, time to first result ${FIRST_SECONDS} s"
    echo
    echo "| Requirement | Result | Evidence |"
    echo "| --- | --- | --- |"
    for id in T1 T2 T3 T4 T5 T6 T7 T8 T9 T10 Checklist_commands; do
        [ -f "$ROWS/$id" ] && cat "$ROWS/$id"
    done
    echo
    echo "Not verified by this rehearsal: the real Gatekeeper dialog, a browser download, a person reading the output, and filing a real feedback issue."
} | tee ${REPORT:+"$REPORT"}
rm -rf "$WORK"
exit "$FAILED"
