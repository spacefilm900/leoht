#!/bin/bash
# Gate 4 on a macOS runner, with the app already running and a library open: what macOS's
# accessibility interface (the one VoiceOver reads) sees in the window, and real key presses in
# the folder list. The window title follows the selected folder, so it shows what the keys did.
# Usage: a11y.sh <out dir>
set -uo pipefail
OUT=$1
# The block form of exec: a lone argument containing a space ("Leoht React.app") would otherwise be split by perl and fail silently.
limit() { perl -e 'alarm shift; exec { $ARGV[0] } @ARGV or die "cannot run $ARGV[0]: $!"' "$@"; }
cat > "$OUT/ax.applescript" <<'APPLESCRIPT'
on run
  set counts to {}
  set out to ""
  tell application "System Events"
    tell process "leoht-tauri"
      set frontmost to true
      delay 1
      set items_ to entire contents of window 1
      repeat with e in items_
        set r to ""
        set d to ""
        set t to ""
        try
          set r to (value of attribute "AXRole" of e) as text
        end try
        try
          set d to (value of attribute "AXDescription" of e) as text
        end try
        try
          set t to (value of attribute "AXTitle" of e) as text
        end try
        set out to out & r & tab & d & tab & t & linefeed
      end repeat
    end tell
  end tell
  return out
end run
APPLESCRIPT
cat > "$OUT/keys.applescript" <<'APPLESCRIPT'
on run
  tell application "System Events"
    tell process "leoht-tauri"
      set frontmost to true
      delay 1
      set t0 to name of window 1
      -- The folder list has the focus when a library opens (Sidebar.tsx).
      key code 125 -- Down
      delay 1.2
      set t1 to name of window 1
      key code 125 -- Down
      delay 1.2
      set t2 to name of window 1
      key code 124 -- Right: open the folder
      delay 0.7
      key code 124 -- Right: step into its first folder
      delay 1.2
      set t3 to name of window 1
      key code 123 -- Left: back out
      delay 1.2
      set t4 to name of window 1
    end tell
  end tell
  return t0 & linefeed & t1 & linefeed & t2 & linefeed & t3 & linefeed & t4
end run
APPLESCRIPT
# The tree is built when an assistive client first attaches: ask twice, keep both.
for round in 1 2; do
  limit 90 osascript "$OUT/ax.applescript" > "$OUT/ax-round$round.tsv" 2> "$OUT/ax-round$round.err" \
    || echo "ax round $round: exit $?"
  sleep 2
done
limit 60 osascript "$OUT/keys.applescript" > "$OUT/keys.txt" 2> "$OUT/keys.err" || echo "keys: exit $?"
screencapture -x "$OUT/screen-after-keys.png" || true
echo "roles seen (round 2):"
cut -f1 "$OUT/ax-round2.tsv" | sort | uniq -c | sort -rn | tee "$OUT/ax-roles.txt"
echo "window titles before and after keys:"
cat "$OUT/keys.txt"
