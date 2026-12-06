# Trial Gt-BRW-1: folders and photo grid

_The filled-in trial checklist ([template](../trial-checklist-template.md)); the trial issue carries the same text. Plan: [gt-brw.md](gt-brw.md)._

**For Keith only.** This is an unsigned early build; signing comes before anyone else tries it.
About 10 minutes. You need a Mac with Apple silicon (M1 or newer), macOS 15 or newer, and a folder of your own photos. Nothing to install, no Rust, no Xcode.

## Get it and start it (T1, T2, T4)
1. **Download:** click [leoht-trial-macos-arm64.zip](https://github.com/spacefilm900/leoht/releases/download/trial-gt-brw-1/leoht-trial-macos-arm64.zip). If Downloads shows the zip rather than a folder, double-click the zip.
   If you still have a **leoht-trial** folder from an earlier *app* trial, drag that old folder to the Bin first. If two copies are left, the start line will list them and will not open either.
2. **Start:** open Terminal, paste this whole line and press Return:

   `APP="$(find ~/Downloads -maxdepth 3 -name Leoht.app -print)"; COUNT=$(printf '%s\n' "$APP" | grep -c .); if [ "$COUNT" -eq 1 ]; then echo "$APP" && xattr -dr com.apple.quarantine "$APP" && open "$APP"; elif [ "$COUNT" -eq 0 ]; then echo "Leoht.app was not found in Downloads"; else echo "More than one Leoht.app found:"; printf '%s\n' "$APP"; echo "Drag the old folder to the Bin and try again, or open the one you want."; fi`

   (The line finds Leoht.app in Downloads even if the zip unpacked under a slightly different name, such as **leoht-trial 2**. If it finds exactly one copy, it prints the path and tells macOS you trust this unsigned build. If it finds more than one, it lists them and does not open any: drag the old folder to the Bin and paste the line again. After a successful start, a double-click on Leoht.app is enough. If Terminal says Leoht.app was not found, see the README.)
   A window opens with **Choose a folder…** and **Try the sample photos**. *Could you tell what to do?* (yes / mostly / no)

## What to try (T3, T5, T6, T8)
3. **Your own photos:** click **Choose a folder…** and pick a folder of your photos (a few hundred or more is ideal). Leoht only reads it: it never changes, moves or deletes a photo, and writes nothing beside your photos. Watch the folders appear on the left and the pictures fill in. How long from when you started the download in step 1 until you saw your first pictures? (T8 is a first result within five minutes of starting the download.)
4. **Scroll** fast from top to bottom twice. **Fast, OK or slow?** Did any picture look wrong (sideways, stretched, the wrong picture)? iPhone (HEIC) photos show a tile saying they are not supported in this trial; that is expected.
5. **Size:** drag **Photo size** from small to large (or press ⌘+ and ⌘−). Are the pictures sharp at the largest size?
6. **Colour:** open one of your photos in **Preview** and put it next to Leoht's picture of it at the largest size. Are the colours **the same, slightly different, or clearly different**? (A screenshot of both side by side helps if they differ.)
7. **Folders:** compare the list on the left with Finder. Anything missing, extra or in a strange order? Try **Sort by** Name, Date and Size, and **Reverse order**.
8. **Keyboard only:** use the arrow keys in the folder list (Right opens a folder's inner folders, Left closes them), press **Tab** to move to the pictures and the arrow keys there. Press **⌘/** to see all the keys. Anything you could not do?
9. **Show in Finder:** right-click a picture (or a folder) and choose **Show in Finder**. Did the right Finder window open?
10. **Check, then fallback:**
    * **Check:** with your own folder still open, quit Leoht (⌘Q) and open it again; it reopens your folder. Choose **Help > Copy trial details** and paste the result into our chat. Its "Your folder" line says whether your folder's files are unchanged: it compares each file's size and modification time with when Leoht first opened that folder, across every run since. It does not follow symbolic links, and it would miss a content change that left the size and date the same. "Unchanged" is not a check of every file's contents.
    * **Fallback:** click **File > Try the sample photos**, then the folder **to-check**. Its two tiles say why they cannot be shown (on purpose).

For each step, please also say: **could you tell what to do without help?** (yes / mostly / no), and where you hesitated.

## What to tell us
* Did it do what you expected? What surprised you? Anything slow, confusing or ugly? Anything you reached for that was missing?
* Things that do not feel like a Mac app (menus inside the window, controls) are expected with this first UI; mention them anyway, they become the list for the native Mac version later.
* **Verdict:** **accepted** / **changes requested**.

Feedback goes in our chat; I log it on this issue.

## Remove it (T9)
Quit Leoht, then drag the extracted folder that contains the Leoht.app you opened to the Bin (often **leoht-trial**; it may be **leoht-trial 2** if the zip unpacked under that name). That removes everything Leoht made (its working files are in a `data` folder inside it). macOS may also keep a small window-state file; to remove that too, paste: `rm -rf ~/Library/Saved\ Application\ State/dev.leoht.trial.savedState`

## Known limits of this build
No large view yet (double-click does nothing), no selecting of several photos, no editing. Changes on disk appear when you reopen Leoht. Up to roughly 20,000 photos in one folder tree is comfortable in this first version.

## Master's readiness record
* **Build:** `trial-gt-brw-1` pre-release, built by the `ui-trial-zip` job in `.github/workflows/trial.yml` on macOS 15 arm64 from `main`; ad-hoc signed (`Signature=adhoc`), arm64 only, minimum macOS 15.0, no HEIC decoding (trial check).
* **Cold-start rehearsal** (`trial/app/rehearse.sh`, empty HOME, quarantine mark, the exact line above with `open` replaced by `--smoke`): unzip, arm64, minimum system, signature after unzip, xattr line, first launch opens the samples, samples byte-for-byte unchanged, working files only in `leoht-trial/data`, nothing written elsewhere in HOME: all pass (record attached to the release). Not tested by the script: a real Gatekeeper prompt, the real window, the Mac folder dialog and a person.
* **Usability review:** [2026-12-05 Slice A](../usability/reviews/2026-12-05-slice-a.md): blockers 0, majors 0 open. It was a **builder pass only**. The process needs an independent code-free review before hand-off; no independent reviewer was available, so the review's hand-off verdict is **pending** and U5's recovery paths are not assessed. Keith asked for his build to be published anyway (t87u). On the trial issue he chooses either to try it on the builder pass, or to wait for the independent review.
* **T1** one download [x] **T2** no tools [x] **T3** own folder or samples [x] **T4** one pasted line [x] **T5** read-only, checked [x] **T6** 10 steps [x] **T7** Copy trial details [x] **T8** first result within five minutes of starting the download [partial] (the smoke run opens the samples and draws them on CI, but it is headless and does not time the download-to-window path; the timed evidence is Keith's step 3) **T9** one folder to delete [x] **T10** trial-only items behind the `trial` feature [x]
