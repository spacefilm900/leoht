---
name: Early feature trial
about: A rough trial build of a feature group for Keith to try hands-on (gate Gt); also the place to give feedback
labels: trial
---
**Feature group:** <!-- e.g. "Geometry suite: crop and straighten" -->

**Get it (one step):** <!-- one download link or one command -->

**First launch:** <!-- paste this whole line into Terminal:
APP="$(find ~/Downloads -maxdepth 3 -name Leoht.app -print)"; COUNT=$(printf '%s\n' "$APP" | grep -c .); if [ "$COUNT" -eq 1 ]; then echo "$APP" && xattr -dr com.apple.quarantine "$APP" && open "$APP"; elif [ "$COUNT" -eq 0 ]; then echo "Leoht.app was not found in Downloads"; else echo "More than one Leoht.app found:"; printf '%s\n' "$APP"; echo "Drag the old folder to the Bin and try again, or open the one you want."; fi
-->

**What to try (at most 10 items, about 10 minutes):**
1.

**What to tell us:**
- Did it do what you expected?
- Anything slow, confusing or ugly?
- Anything missing?

**Verdict:** <!-- accepted / changes requested -->

**Master's readiness record:** <!-- cold-start rehearsal result, T1 to T10, per docs/process/phase-gates.md -->
