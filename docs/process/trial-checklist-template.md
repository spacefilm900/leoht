# Early trial checklist (template)

Copy this into the trial issue and fill it in. It exists to keep trials very easy to run (requirement T1 to T10 in
[phase-gates.md](phase-gates.md#early-feature-trials-gt)).

## Trial: `<feature group>`   Build: `<version or commit>`

**Get it (one step):** `<one download link, or one command to copy and paste>`

**Needs:** a Mac with Apple silicon. No Rust, no Xcode, no building.

**First launch:** `APP="$(find ~/Downloads -maxdepth 3 -name Leoht.app -print)"; COUNT=$(printf '%s\n' "$APP" | grep -c .); if [ "$COUNT" -eq 1 ]; then echo "$APP" && xattr -dr com.apple.quarantine "$APP" && open "$APP"; elif [ "$COUNT" -eq 0 ]; then echo "Leoht.app was not found in Downloads"; else echo "More than one Leoht.app found:"; printf '%s\n' "$APP"; echo "Drag the old folder to the Bin and try again, or open the one you want."; fi`

**Photos:** `<bundled samples open automatically>` or `<choose any folder with Open Folder>`. Your original photos are not
changed by this trial: `<read-only / works on copies>`.

## What to try (about 10 minutes, at most 10 items)
1. `<action>` and look for `<expected result>`
2. ...

## What to tell us
* Did the feature do what you expected? What surprised you?
* Anything slow, confusing or ugly?
* Anything missing that you reached for?
* Verdict: **accepted** / **changes requested** (then another trial)

## Give feedback (one step)
Use the link: `<prefilled feedback issue link>`. To include version and environment details, run `<command / menu item>`.

## Remove it
Delete the app (and the cache folder `<name>` if you want to remove everything).

## Master's readiness record (filled in before hand-off)
Cold-start rehearsal on `<clean account / runner>` on `<date>`: T1 [ ] T2 [ ] T3 [ ] T4 [ ] T5 [ ] T6 [ ] T7 [ ] T8 [ ] T9 [ ] T10 [ ]. Time to first result: `<minutes>`.
