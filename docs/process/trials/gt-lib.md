# Trial Gt-LIB: command-line library engine

Written from [the trial checklist template](../trial-checklist-template.md). Status: **built and rehearsed, not
published**. Publishing needs Keith's sign-off after he has seen the PR (see
[phase-gates.md](../phase-gates.md#early-feature-trials-gt)). Nothing here is a public issue yet; the text under
"Trial issue (draft)" is what would go into it.

## Trial: library engine (scan, list, thumbnails, damaged files, watching)   Build: `phase-1/trial-gt-lib`

**Get it (one step):** download `leoht-trial-macos-arm64.zip` from `<download link: not published yet>` and double-click it
(it unpacks to one folder, `leoht-trial`, next to the zip).

**Needs:** a Mac with Apple silicon. No Rust, no Xcode, no building. A Terminal window.

**First launch:** the build is unsigned, so macOS blocks it until you say you trust the folder. Paste this one line into
Terminal (it also starts the guided demo):

```
cd ~/Downloads/leoht-trial && xattr -dr com.apple.quarantine . && ./try.sh
```

**Photos:** the 18 bundled sample photos open automatically (generated pictures, JPEG and PNG, two of them damaged on
purpose; no HEIC in this trial). To use your own, give the commands below a folder. Your original photos are not changed
by this trial: Leoht only reads them (the demo proves it with a fingerprint before and after).

## What to try (about 10 minutes, at most 10 items)
1. Run the first-launch line above and look for a report that ends with **"Unchanged. Leoht only read the photos."**
   (about 10 seconds; the first lines scan 18 photos, list them, make thumbnails and verify).
2. Run `./try.sh look`. Finder opens the sample folder and the thumbnail folder. Compare them: the thumbnails should be
   upright, with the red-and-blue marker in the top-left corner of every picture, even those shot sideways or upside down.
3. Run `./try.sh list --damaged samples` and look for exactly two files under `to-check/`, each with a reason. Also run
   `./try.sh list samples` and look for what is **not** there: the note `README-samples.txt` and a hidden folder.
4. Run `./try.sh scan samples` again and look for "0 new, 0 changed, 0 removed, 18 unchanged" (a second scan reads nothing).
5. Run `./try.sh watch-demo` and look for three "change:" lines, one each as a photo is added, renamed and deleted (a rename
   shows as one new and one removed), and "Unchanged." for the originals at the end (about 15 seconds).
6. Try your own photos: `./try.sh scan ~/Pictures` (or any folder with photos), then `./try.sh list ~/Pictures` and
   `./try.sh thumbs ~/Pictures`. Look for your photos with their dates. iPhone HEIC photos are listed but get no thumbnail
   in this trial.
7. Run `./try.sh verify samples` ("in sync"), then `./try.sh rebuild samples` (throws the catalog away and builds it again:
   still 18 photos).

## What to tell us
* Did it do what you expected? What surprised you?
* Anything slow, confusing or ugly (the wording of the messages counts)?
* Anything missing that you reached for?
* Verdict: **accepted** / **changes requested** (then another trial)

## Give feedback (one step)
Run `./try.sh feedback`. It prints the version and environment details and one link (and copies the link to your
clipboard). Open the link: it is a new feedback issue with those details already filled in. Nothing is sent by Leoht.

## Remove it
Drag the `leoht-trial` folder to the Bin. That is everything: the catalog and thumbnails Leoht made live in the `cache`
folder inside it, and the demo's scratch copy in `watch-demo` inside it. Your own photo folders are untouched (Leoht stores
nothing in them).

## Master's readiness record (filled in before hand-off)

See [the rehearsal record](#rehearsal-record) below. T1 is **partial by design** until Keith approves publishing: there
is no download link yet.

### Rehearsal record

_To be filled in by the final steps of the PR (Linux box rehearsal and macOS CI rehearsal)._

## Trial issue (draft, not created)

Title: `Trial: Gt-LIB command-line library engine`. Labels: `trial`. Body: the template in
`.github/ISSUE_TEMPLATE/trial.md` filled in with the sections above (Feature group, Get it, First launch, What to try),
the verdict line left empty, and the rehearsal record pasted in. It must be created only after Keith approves
publishing, because it carries the download link.
