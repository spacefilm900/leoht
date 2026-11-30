# Trial Gt-LIB: command-line library engine

Written from [the trial checklist template](../trial-checklist-template.md). Status: **published
2026-11-30 as the GitHub pre-release `trial-gt-lib-1`, for Keith only** (Keith approved publishing on 2026-11-29/30; the
build is unsigned, see "Before anyone else tries it"). The trial issue ([#10](https://github.com/spacefilm900/leoht/issues/10), label `trial`) carries this checklist; Keith's feedback
arrives through the Leoht Master chat and Master logs it there.

## Trial: library engine (scan, list, thumbnails, damaged files, watching)   Build: the `Trial build` workflow on merged `main`

**Get it (one step):** download [`leoht-trial-macos-arm64.zip`](https://github.com/spacefilm900/leoht/releases/download/trial-gt-lib-1/leoht-trial-macos-arm64.zip) (GitHub pre-release
[`trial-gt-lib-1`](https://github.com/spacefilm900/leoht/releases/tag/trial-gt-lib-1)) and double-click it in your Downloads folder (it unpacks to one folder, `leoht-trial`, next to the zip).
Safari unzips automatically; otherwise double-click the zip.

**Needs:** a Mac with Apple silicon. No Rust, no Xcode, no building. A Terminal window.

**First launch:** the build is unsigned, so macOS blocks it until you say you trust the folder. Paste this one line into
Terminal (it also starts the guided demo):

```
cd ~/Downloads/leoht-trial && xattr -dr com.apple.quarantine . && ./try.sh
```

That line assumes the `leoht-trial` folder is in Downloads. If you moved it, type `cd ` (with a space after it), drag the
`leoht-trial` folder from Finder into the Terminal window, press Return, then paste `xattr -dr com.apple.quarantine . && ./try.sh`.

**Typing commands:** every command in this checklist starts with `./try.sh` and is typed inside the `leoht-trial` folder (the
first-launch line leaves Terminal there). A bare `leoht scan ...` does not work: the program is not installed on your Mac, it
only lives in that folder. (`./try.sh leoht scan ...` is also accepted.)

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
6. Try your own photos. Type `./try.sh scan ` (with a space after it), then **drag a folder of photos from Finder into the
   Terminal window**: it types the path for you, spaces and all. Press Return. (`./try.sh scan ~/Pictures` also works exactly
   as written, with no edit; it reads your whole Pictures folder.) Then do the same with `list` and `thumbs` in place of
   `scan`. Look for your photos with their dates. iPhone HEIC photos are listed but get no thumbnail in this trial.
7. Run `./try.sh verify samples` ("in sync"), then `./try.sh rebuild samples` (throws the catalog away and builds it again:
   still 18 photos).

## What to tell us
* Did it do what you expected? What surprised you?
* Anything slow, confusing or ugly (the wording of the messages counts)?
* Anything missing that you reached for?
* Verdict: **accepted** / **changes requested** (then another trial)

## Give feedback (one step)
**For Keith's trial: tell the Leoht Master in the chat.** No GitHub issue to fill in (Keith, t43u). Run `./try.sh feedback`
first if you want the version and environment details to paste into the chat; Master logs your notes and verdict on the trial
issue. **For later testers (not yet allowed, see "Before anyone else tries it"):** the same command also prints one link that
opens a new feedback issue with those details already filled in. Leoht itself sends nothing.

## Before anyone else tries it
This build is **unsigned**. That is acceptable for Keith's own trial, with the `xattr` line above. Apple Developer ID signing
and notarisation are **required before any trial by people other than Keith** (decision of Keith, 2026-11-29; recorded in
[phase-gates.md](../phase-gates.md) and ADR-0008). Until then the release stays a pre-release for Keith only.

## Remove it
Drag the `leoht-trial` folder to the Bin. That is everything: the catalog and thumbnails Leoht made live in the `cache`
folder inside it, and the demo's scratch copy in `watch-demo` inside it. Your own photo folders are untouched (Leoht stores
nothing in them).

## Master's readiness record (filled in before hand-off)

See [the rehearsal record](#rehearsal-record) below. The two records from the PR are historical: they ran before
publication, so T1 shows "partial" there. The record of the published zip (download link checked, same checks run on the
file Keith downloads) is the last one. T7 is satisfied for this trial by the Leoht Master chat (Keith, t43u); no test feedback
issue was filed.

### Rehearsal record

#### Box rehearsal (Linux x86_64, the machine Master works on)

- Date: 2026-11-28 14:35 UTC
- Machine: Linux x86_64
- Zip: leoht-trial-linux-x86_64.zip, 8047506 bytes, sha256 fb00447b8a3a38dfb7af7bd5c53ee37a5eafb6a054703f5ff083176bf848837f
- Environment: clean folder, empty HOME, private PATH of symlinks to ordinary system tools only (this machine has cargo and rustc in /usr/bin, which a Mac does not), no Rust toolchain, time to first result 1 s

| Requirement | Result | Evidence |
| --- | --- | --- |
| T1 | PARTIAL | the zip unpacks to exactly one folder with one command to run. The download link does not exist yet: nothing is published |
| T2 | PASS | no cargo, rustc or rustup on the user PATH (private PATH of symlinks to ordinary system tools only (this machine has cargo and rustc in /usr/bin, which a Mac does not)); the whole rehearsal ran there |
| T3 | PASS | 18 JPEG/PNG sample photos, no HEIC, generated from code; provenance entry present in tests/fixtures/PROVENANCE.md |
| T4 | NOT TESTED | Linux x86_64 is not macOS arm64; not macOS: the xattr part of the line was skipped |
| T5 | PASS | hash of all sample files and names identical before and after every checklist step (75f1f406ec7426018ff09733b94047f8c33169666597b8463f7c31af65709c31); the copied own-folder test also unchanged |
| T6 | PASS | 7 items in the checklist (limit 10) |
| T7 | PASS | one link (725 characters) with the version and platform pre-filled; the trial.md issue template it names exists. Creating a real issue was not tried |
| T8 | PASS | unzip to first complete result: 1 s (limit 300 s) |
| T9 | PASS | after deleting the folder: nothing left in the Downloads folder or in HOME; everything Leoht wrote (cache, watch-demo copy) was inside the trial folder |
| T10 | PASS | the normal build answers `trial feedback` with a usage error (exit 2); the trial zip's binary has the command |
| Checklist commands | PASS | scan, list, list --damaged, watch-demo, verify, rebuild, info, look, own folder and feedback all behaved as the checklist says |

Not verified by this rehearsal: the real Gatekeeper dialog, a browser download, a person reading the output, and filing a real feedback issue.

How far this counts: it is the same zip layout, `try.sh`, README line, samples and checklist commands, run from a clean folder
with an empty HOME and no Rust on the PATH, but on **Linux x86_64**, not Apple silicon. It proves the flow, the timing, the
read-only guarantee, the clean removal and the feedback link. It does **not** prove: that macOS Gatekeeper accepts the
first-launch line, that the arm64 binary runs on Keith's Mac, that the `open`/`pbcopy` conveniences work, or that a person
finds the text clear.

#### macOS arm64 rehearsal (CI)

From the `Trial build` workflow run on this PR (macos-15, Apple silicon runner; the zip is the workflow artifact `leoht-trial-macos-arm64`, not published). The binary inside is an arm64 Mach-O with the linker's ad-hoc code signature.

- Date: 2026-11-28 14:44 UTC
- Machine: Darwin arm64 (macOS 15.8.2)
- Zip: leoht-trial-macos-arm64.zip, 6731466 bytes, sha256 c48b80e39e63c3115deeaca3baa47344f0ee19051af36cbbcd193ff755ec265f
- Environment: clean folder, empty HOME, PATH=/usr/bin:/bin:/usr/sbin:/sbin, no Rust toolchain, time to first result 1 s

| Requirement | Result | Evidence |
| --- | --- | --- |
| T1 | PARTIAL | the zip unpacks to exactly one folder with one command to run. The download link does not exist yet: nothing is published |
| T2 | PASS | no cargo, rustc or rustup on the user PATH (PATH=/usr/bin:/bin:/usr/sbin:/sbin); the whole rehearsal ran there |
| T3 | PASS | 18 JPEG/PNG sample photos, no HEIC, generated from code; provenance entry present in tests/fixtures/PROVENANCE.md |
| T4 | PASS | Apple silicon runner (arm64); quarantine mark set on every file, gone after the first-launch line. Real Gatekeeper UI not exercised |
| T5 | PASS | hash of all sample files and names identical before and after every checklist step (75f1f406ec7426018ff09733b94047f8c33169666597b8463f7c31af65709c31); the copied own-folder test also unchanged |
| T6 | PASS | 7 items in the checklist (limit 10) |
| T7 | PASS | one link (827 characters) with the version and platform pre-filled; the trial.md issue template it names exists. Creating a real issue was not tried |
| T8 | PASS | unzip to first complete result: 1 s (limit 300 s) |
| T9 | PASS | after deleting the folder: nothing left in the Downloads folder or in HOME; everything Leoht wrote (cache, watch-demo copy) was inside the trial folder. Other new files inside the folder: .DS_Store  |
| T10 | PASS | the normal build answers `trial feedback` with a usage error (exit 2); the trial zip's binary has the command |
| Checklist commands | PASS | scan, list, list --damaged, watch-demo, verify, rebuild, info, look, own folder and feedback all behaved as the checklist says |

Not verified by this rehearsal: the real Gatekeeper dialog, a browser download, a person reading the output, and filing a real feedback issue.

How far this counts: a real Apple silicon Mac with a real macOS 15, but a headless CI runner, run by a script. The quarantine
mark is written with `xattr` rather than by a browser, so it shows that the one-line workaround clears the mark, **not** that
Gatekeeper would otherwise have blocked it or will accept the result on Keith's Mac. Finder's `.DS_Store` appeared inside the
folder after `look` (it goes with the folder). Still untested by anyone: a person reading the text for the first time.

## Trial result

**Keith's verdict (2026-11-30, via the Leoht Master chat): PASS, all checks passed**; logged on
[issue #10](https://github.com/spacefilm900/leoht/issues/10#issuecomment-7293977923). His environment: leoht 0.0.0, build
`d8c12752e80b64a762c5aa3c694ec64e038a5f9f`, macos-aarch64, macOS 26.5.2, no network. He said it "seemed quite fast".
Friction he met, and what changed in the text and `try.sh` (these ship with the **next** trial build; the published
`trial-gt-lib-1` zip is unchanged):

| Friction | Change |
|---|---|
| He typed a bare `leoht scan ./samples`, which fails because `leoht` is not on the PATH; `./try.sh scan samples` worked | README and checklist say every command starts with `./try.sh`; `./try.sh leoht scan ...` is accepted; a failed command prints a one-line tip. (A wrapper named `leoht` is not possible: the program itself has that name in the folder.) |
| Unsure whether to change the path in item 6 | Item 6 now says to drag the folder into Terminal, and that `~/Pictures` works as written |
| README said the Start line works "from wherever you unzipped" but hard-codes `~/Downloads` | Reworded: the line assumes Downloads; otherwise `cd ` plus drag the folder in |

## Trial issue
Created 2026-11-30 from `.github/ISSUE_TEMPLATE/trial.md` with the label `trial`, with this checklist and the readiness record
inside. Keith's verdict is recorded there by Master from his chat messages.

#### Published zip (2026-11-30)
Built by the `Trial build` workflow ([run 46508064214](https://github.com/spacefilm900/leoht/actions/runs/46508064214)) from merged
`main` at `d8c1275` and attached to the GitHub pre-release
[`trial-gt-lib-1`](https://github.com/spacefilm900/leoht/releases/tag/trial-gt-lib-1). The scripted rehearsal on a macOS 15 arm64
runner passed T2 to T10 on this exact zip (sha256 `1905ff49...ed08`; its `rehearsal.md` is attached to the release). **T1:** the
download URL in this checklist was fetched without logging in and returned the same bytes (HTTP 200, 6,732,384 bytes, same
sha256, `unzip -t` clean), so T1 is complete: one link, one folder, one command. **T7:** satisfied by the Leoht Master chat for
this trial. The trial issue is [#10](https://github.com/spacefilm900/leoht/issues/10).

