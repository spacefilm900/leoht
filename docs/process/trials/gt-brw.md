# Trial plan Gt-BRW: browse and view (three trials)

Status: **plan accepted by Keith on 2026-12-01** (his decisions: thin slice first, HEIC as placeholder tiles, his real folder opened in place and read-only with the sample photos as the fall-back). **Gt-BRW-1 is published to Keith only** as the pre-release [`trial-gt-brw-1`](https://github.com/spacefilm900/leoht/releases/tag/trial-gt-brw-1) (2026-12-05). Gt-BRW-2 and Gt-BRW-3 remain planned and are not published. Written from
[the trial checklist template](../trial-checklist-template.md); each trial gets its own copy of that template, filled in, on its trial issue
when it is ready. Architecture: [ADR-0010](../../adr/0010-ui-architecture.md). Requirements: FR-BRW and FR-FND in `docs/spec/`.

## What stays the same for all three trials
* **For Keith only, unsigned.** One zip, `leoht-trial-macos-arm64.zip`, attached to a GitHub **pre-release** only when Keith says to
  publish; first launch is one pasted Terminal line, as in Gt-LIB. Signing and notarisation come before anyone else tries it
  (Keith, 2026-11-29). Feedback goes through the Leoht Master chat (T7, as for Gt-LIB); Master logs it on the trial issue. Filing the issue itself needs Keith's say-so.
* **Mac:** Apple Silicon, macOS 15 or later (FR-FND-11). No Rust, no Xcode, no build steps (T2).
* **Get it (T1):** one download. **First launch (T4):**
  `APP="$(find ~/Downloads -maxdepth 3 -name Leoht.app -print)"; COUNT=$(printf '%s\n' "$APP" | grep -c .); if [ "$COUNT" -eq 1 ]; then echo "$APP" && xattr -dr com.apple.quarantine "$APP" && open "$APP"; elif [ "$COUNT" -eq 0 ]; then echo "Leoht.app was not found in Downloads"; else echo "More than one Leoht.app found:"; printf '%s\n' "$APP"; echo "Drag the old folder to the Bin and try again, or open the one you want."; fi`
  (finds `Leoht.app` in Downloads even if the zip unpacked under a slightly different name; lists the paths and does not open any if more than one copy is present; the README gives a drag-the-app variant if it is not in Downloads).
* **Photos (T3):** the first window has two buttons: **Choose a folder...** (a normal Mac folder dialog, for his own photos) and **Try the sample photos** (bundled: generated JPEG and PNG, two damaged on purpose, no real photo, no HEIC). Either way a first result is on screen within 5 minutes of starting the download (T8).
* **Originals never modified (T5):** the app opens photos read-only and writes nothing beside them. It records size and modification time of every file in
  the folder Keith chooses when it first opens it and compares when he asks for **Copy trial details** (one record per folder, kept across runs, so opening another folder in between loses nothing and the check covers every run since the first; a folder that holds or lies inside Leoht's own `leoht-trial/data` is not checked, and the report says so), and reports it as "sizes and modification times unchanged" (a metadata check, not a content check: a change that keeps the same size and modification time is not detected, and symbolic links are not followed; a content hash of the whole folder would slow opening and quitting); **Help > Copy trial details** shows that result next to the version and the system details (T7). For the samples, CI also compares byte hashes before and after.
* **Safe to throw away (T9):** the cache and the preferences live in a `data/` folder inside `leoht-trial/`; deleting `leoht-trial/` removes everything the app made. macOS may also keep a "saved window state" file for the app; the checklist gives the one line that removes it, and the rehearsal checks whether it appears.
* **Flagged (T10):** the `trial` cargo feature adds the welcome buttons for samples, "Copy trial details" and the before/after check; a normal build shows none of it.
* **HEIC:** trial builds do not decode HEIC (SQ-1, ADR-0004, CI-enforced), so iPhone photos in his folder appear as a tile that says "not supported in this trial" with the format. That is a deliberate, visible limit, not a bug (accepted by Keith, 2026-12-01).
* **Checklist size (T6):** at most 10 items, about 10 minutes, with a verdict at the end: **accepted** or **changes requested** (then another trial of that slice).
* **Cold-start rehearsal (T1 to T10 evidence):** `trial/rehearse.sh` gains an app mode (ADR-0010 section 10). It cannot show the real window, Gatekeeper or a person, and says so in its record.
* **Easy to understand and use (FR-FND-15):** before each trial is handed over, Master or another AI agent runs the **usability review** ([`usability-review.md`](../usability-review.md)) on that slice's task flows from a walkthrough capture, and the report is linked on the trial issue. **No open blocker or major finding unless Keith accepts it on the issue.** The review is a heuristic stand-in for first-time users; it does not replace his feedback, and no real first-time user will have tried the build before him (trials are for Keith only until signing). In the trial he is asked one extra question per task: **"could you tell what to do without help?"** (yes, mostly, no); "mostly" or "no" is logged as a finding with the step where he hesitated.
* **Mac-native gaps are expected:** the egui UI will not look or behave like a Mac app (menus, window behaviour, controls). Keith's remarks of that kind are logged with the tag `mac-native` and become the checklist for the native Swift UI (FR-MAC-09, Phase 5b). They are not failures of these trials.
* **Clean-room:** screens are designed from the requirement text only; no Picasa screenshots, icons or wording.

## Trial 1: Gt-BRW-1, folder tree and thumbnail grid on Keith's own photos
**Built in sub-phase 2.2** (Slice A, PRs 7 to 11). **Status (2026-12-05): built and rehearsed; the filled-in checklist is [`gt-brw-1-checklist.md`](gt-brw-1-checklist.md)**, which supersedes the draft list below (it adds the colour check against Preview, the fallback to the samples, and a note for the leftover `leoht-trial` folder from Gt-LIB-1). Requirements it exercises: FR-BRW-01, -02, -08, -10;
FR-FND-01, -07 (feel), -08, -12 checked.

**What it is:** a window with the folder tree on the left (mirroring the folders on disk, empty ones hidden, sortable by name, date or size, expand and collapse with arrow keys) and a
grid of thumbnails on the right with a size slider and the file name under each tile. Clicking a folder shows its photos. Damaged and unsupported files show a clear tile with the reason. **Reveal in Finder** from a right-click. No lightbox yet (double-click does nothing
and the welcome text says so), no selection beyond a highlighted tile, no editing.

**Limits stated up front:** the first slice reads the whole catalog into memory (fine up to roughly 20,000 photos; the scalable engine arrives in 2.3); changes on disk appear when the app is reopened (live updates arrive in 2.3).

**What to try (draft, about 10 minutes):**
1. Do the first-launch line; the window opens with the two buttons. (T4, T8)
2. Press **Try the sample photos**; tiles appear within a few seconds; two show a "damaged" reason, none is blank.
3. Press **Choose a folder...** and pick a folder of your own photos (one with at least a few hundred). Watch the tiles fill in.
4. Scroll fast from top to bottom twice. Answer: **fast, OK or slow**, and did any thumbnail look wrong (sideways, stretched, wrong picture)?
5. Drag the size slider from small to large. Are the thumbnails sharp on your screen at the largest size?
6. Compare the folder list with Finder for the same folder. Do the folders look like what you have in Finder? Anything missing, extra, or in a strange order?
7. Change the folder sort between name, date and size. Does the order make sense?
8. Use only the keyboard to move through the folder tree (arrows, Right to expand, Left to collapse). Anything you could not do?
9. Right-click a photo and choose **Reveal in Finder**. Does the right Finder window open?
10. Quit; reopen; **Help > Copy trial details** and read the line that says your original files are unchanged (a size and modification-time check; byte hashes are compared in CI for the samples only).

**Pass rule:** the Judge answers of FR-BRW-01 and -02 are at least "OK" (grid speed: fast or OK), no blocker open, "unchanged" on his own folder, and "yes" or "mostly" to "could you tell what to do?" on items 1 to 9. **Before hand-off:** usability review of flows U1 to U5, no open blocker or major.
**What we want to learn:** does the grid *feel* right (tile shape and spacing, whether a whole photo or a crop is shown), and is the first-use path as easy as T1 to T10 promise.

## Trial 2: Gt-BRW-2, lightbox viewer
**Built in sub-phase 2.4.** FR-BRW-04, -05, -06, -09.
Double-click or Return opens the photo large, instantly or nearly; next and previous with the arrow keys, zoom to fit and to 100%, Escape to close; a full-screen mode; the properties panel (file, folder, size, dimensions, date, camera).
Colour is converted from the photo's profile to sRGB; Keith compares with macOS Preview.
**What to try (draft):** open a photo (does it appear instantly?); hold the right arrow through 100 photos (never waited, sometimes, often); zoom to 100% and pan (does zoom feel natural?); open the same photo in Preview side by side (same colour, slightly different, clearly different; a screenshot of both goes in the feedback);
open a portrait photo shot sideways; open a damaged file; show and hide the properties panel; full screen and back; Reveal in Finder from the lightbox; the "unchanged" check again.
**Pass rule:** every Judge answer in FR-BRW-04, -06 and -09 at least "OK"; colour "same" or "slightly different" with the reason recorded; "could you tell what to do?" yes or mostly. **Before hand-off:** usability review of flows U6 and U7 and a re-check of U1 to U5, no open blocker or major.

## Trial 3: Gt-BRW-3, keyboard navigation, selection and remembered state
**Built in sub-phase 2.5.** FR-BRW-03, -07, -11; FR-FND-05.
Click, Shift-click and Command-click selection, select all, first and last; a visible selection count; **a shortcut sheet** generated from the same table the app uses; every flow possible from the keyboard with a visible focus ring; the app reopens at the last folder, scroll position and tile size; light and dark appearance follow the system and update live.
**What to try (draft):** do open folder, find a photo, open it and close it **using only the keyboard**; select a range with Shift and with Command; open the shortcut sheet (does it match what you can actually press?); quit and reopen (does it return to where you were?); switch the Mac between light and dark while the app is open; delete the `data/` folder and reopen (sane defaults?).
**Pass rule:** the keyboard-only task completes with no pointer (a failure is a defect, not a nit); the Judge answers of FR-BRW-03, -07 and -11 at least "OK"; "could you tell what to do?" yes or mostly. **Before hand-off:** usability review of flows U8 to U10 and a re-check of all earlier flows, no open blocker or major.

## After the three trials: polish and exit (sub-phase 2.6)
A **full usability review at the exit** by a reviewer who has not seen the earlier reports, with the findings summary in the quality report and the narrative. Accessibility pass including a **VoiceOver walk-through by Keith** (open folder, browse, open photo), performance at 1k and 10k and the 100k run, snapshots at 1x and 2x, edge cases, then the **Gx-ux** review by Keith and the Phase 2 exit (Gn) with the quality report and the "How we built the viewer" narrative. Polish of a feature group starts only after its trial verdict is recorded (gate Gt).

## What each trial needs from Keith
Ten minutes, his Mac, and one folder of his own photos. Nothing else: no accounts, no installs, no build tools.
