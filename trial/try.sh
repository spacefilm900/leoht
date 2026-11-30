#!/bin/sh
# Leoht command-line trial (gate Gt-LIB). Run ./try.sh from the folder it came in.
#
#   ./try.sh               the guided demo on the bundled sample photos (about a minute)
#   ./try.sh look          open the sample folder and the thumbnails in Finder
#   ./try.sh watch-demo    watch a copy of the samples while a photo is added, renamed, deleted
#   ./try.sh feedback      print environment details (to paste into the chat) and the feedback link
#   ./try.sh <anything>    passed to leoht, e.g. ./try.sh scan ~/Pictures/2024
#                          (the program lives only in this folder: always start with ./try.sh,
#                          never a bare "leoht"; to name a folder, drag it into Terminal)
#   ./try.sh help          this text, plus the list of leoht commands
#
# Everything Leoht writes (its catalog and thumbnails) goes into the "cache" folder
# next to this script. Deleting this whole folder removes the trial completely.
# Leoht never changes, moves or deletes your photos and never uses the network.

set -eu

HERE=$(cd "$(dirname "$0")" && pwd -P)
LEOHT="$HERE/leoht"
SAMPLES="$HERE/samples"
export LEOHT_CACHE_DIR="$HERE/cache"
unset RUST_LOG 2>/dev/null || true

# Gatekeeper: a downloaded, unsigned program is quarantined by macOS. This removes the
# quarantine mark from this folder only (the same one-liner as in the checklist).
if [ "$(uname -s)" = "Darwin" ] && command -v xattr >/dev/null 2>&1; then
    xattr -dr com.apple.quarantine "$HERE" 2>/dev/null || true
fi

if [ ! -x "$LEOHT" ]; then
    echo "Cannot find the leoht program next to try.sh ($LEOHT)." >&2
    echo "Unzip the whole download and run try.sh from inside the unzipped folder." >&2
    exit 1
fi

say() { printf '\n== %s\n' "$*"; }
run() { printf '$ leoht %s\n' "$*" | sed "s#$HERE/#./#g"; "$LEOHT" "$@"; }

# A fingerprint of every file under a folder (names and contents), to prove nothing changed.
# Prints nothing and fails if it cannot be computed (then no "unchanged" claim is made).
fingerprint() {
    command -v shasum >/dev/null 2>&1 || return 1
    sum=$(cd "$1" && find . -type f -print | LC_ALL=C sort | while IFS= read -r f; do
        shasum -a 256 "$f" || exit 1
    done | shasum -a 256 | cut -d' ' -f1) || return 1
    [ "${#sum}" = 64 ] || return 1
    printf '%s\n' "$sum"
}

# Prints the verdict for a before/after pair; fails only if the files really differ.
report_unchanged() {
    if [ -z "$1" ] || [ -z "$2" ]; then
        echo "Not checked: this Mac has no shasum, so Leoht could not prove the photos are unchanged."
    elif [ "$1" = "$2" ]; then
        echo "Unchanged. Leoht only read the photos."
    else
        echo "DIFFERENT: please report this at once (./try.sh feedback)." >&2
        return 1
    fi
}

thumbs_folder() {
    "$LEOHT" info "$1" | sed -n 's/^  cache folder: //p' | sed 's#$#/thumbs#'
}

demo() {
    say "Leoht trial: your photos are never changed"
    before=$(fingerprint "$SAMPLES") || before=""
    echo "Sample photos: $SAMPLES"
    echo "Fingerprint before: ${before:-(not available)}"

    say "1. Scan: read the folder into a catalog (kept in ./cache, not in the photo folder)"
    run scan "$SAMPLES"

    say "2. List: every photo with its format, size and capture time"
    run list "$SAMPLES"

    say "3. Thumbnails (JPEG and PNG; each is turned upright using its EXIF orientation)"
    run thumbs "$SAMPLES"

    say "4. Damaged photos: reported with the reason, never hidden and never touched"
    echo "(The empty file is spotted by the scan; the cut-off one only when its thumbnail failed.)"
    run list --damaged "$SAMPLES"

    say "5. Verify: compare the catalog with the disk"
    run verify "$SAMPLES"

    say "Check: were the sample photos modified?"
    after=$(fingerprint "$SAMPLES") || after=""
    echo "Fingerprint after:  ${after:-(not available)}"
    report_unchanged "$before" "$after" || exit 1

    say "Next"
    echo "  ./try.sh look          see the samples and thumbnails in Finder"
    echo "  ./try.sh watch-demo    watch a folder while photos come and go"
    echo "  ./try.sh scan <a folder of your own photos>   (read-only, safe)"
    echo "      tip: type ./try.sh scan, a space, then drag the folder from Finder into this window"
    echo "  ./try.sh feedback      your version details, to paste into the chat with your feedback"
}

look() {
    "$LEOHT" scan "$SAMPLES" >/dev/null
    "$LEOHT" thumbs "$SAMPLES" >/dev/null
    thumbs=$(thumbs_folder "$SAMPLES")
    echo "Samples:    $SAMPLES"
    echo "Thumbnails: $thumbs"
    echo "Each sample JPEG has a red-and-blue marker in its top-left corner. In the thumbnails"
    echo "it should be top-left too, even for photos shot sideways or upside down."
    if command -v open >/dev/null 2>&1; then
        open "$SAMPLES"
        open "$thumbs"
    else
        echo "(this is not a Mac: open those two folders yourself)"
    fi
}

watch_demo() {
    work="$HERE/watch-demo"
    if [ -e "$work" ]; then
        echo "$work already exists; remove it first (rm -r '$work') for a fresh demo." >&2
        exit 1
    fi
    mkdir "$work"
    cp -R "$SAMPLES/." "$work/"
    before=$(fingerprint "$SAMPLES") || before=""
    say "Watching a COPY of the samples: $work"
    echo "Leoht scans it, then reports every change it notices (about 15 seconds)."
    "$LEOHT" watch --for 15 "$work" &
    watcher=$!
    sleep 3
    say "You add a photo"
    cp "$SAMPLES/family/garden.jpg" "$work/family/garden-copy.jpg"
    sleep 3
    say "You rename it (Leoht reports a rename as one photo gone and one new)"
    mv "$work/family/garden-copy.jpg" "$work/family/garden-renamed.jpg"
    sleep 3
    say "You delete it"
    rm "$work/family/garden-renamed.jpg"
    if ! wait "$watcher"; then
        echo "The watcher stopped with an error (see above): please report this." >&2
        exit 1
    fi
    say "Check: were the original sample photos modified?"
    after=$(fingerprint "$SAMPLES") || after=""
    report_unchanged "$before" "$after" || exit 1
    echo "(The copy in $work is only a scratch folder; deleting this whole folder removes it.)"
}

feedback() {
    text=$("$LEOHT" trial feedback)
    printf '%s\n' "$text"
    echo
    echo "Keith's trial: paste the environment details above into the Leoht Master chat with your feedback."
    echo "(The link is for later testers who give feedback on GitHub.)"
    link=$(printf '%s\n' "$text" | grep '^https://' | head -n 1)
    if command -v pbcopy >/dev/null 2>&1 && [ -n "$link" ]; then
        printf '%s' "$link" | pbcopy
        echo "(The link is now on your clipboard: paste it into a browser.)"
    fi
    if [ "${1:-}" = "--open" ] && command -v open >/dev/null 2>&1 && [ -n "$link" ]; then
        open "$link"
    fi
}

case "${1:-}" in
    "" | demo) demo ;;
    look) look ;;
    watch-demo) watch_demo ;;
    feedback) shift; feedback "$@" ;;
    help | -h | --help)
        sed -n '2,/^$/p' "$0" | sed 's/^# \{0,1\}//'
        "$LEOHT" --help
        ;;
    *)
        # A bare "leoht" is not on your PATH (it lives only in this folder). Be kind to
        # anyone who types "./try.sh leoht scan ..." by dropping the extra word.
        case "$1" in leoht | ./leoht)
            shift
            [ "$#" -gt 0 ] || { "$LEOHT" --help; exit 0; }
            echo "(No need to type leoht: ./try.sh already runs it.)"
            ;;
        esac
        code=0
        "$LEOHT" "$@" || code=$?
        # 1 = error (often a mistyped folder), 2 = usage error; 3 (drift found) needs no tip.
        if [ "$code" = 1 ] || [ "$code" = 2 ]; then
            echo >&2
            echo "Tip: type commands as ./try.sh <command> <folder>, from inside the leoht-trial folder." >&2
            echo "To name a folder, type ./try.sh scan, a space, then drag the folder into this window." >&2
        fi
        exit "$code"
        ;;
esac
