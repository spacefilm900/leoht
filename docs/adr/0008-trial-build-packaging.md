# ADR-0008: How early trials are built and packaged (Gt-LIB, Phase 1)

* Status: Accepted (Keith, 2026-11-29)
* Date: 2026-11-28
* Deciders: Keith Haviland (owner), Leoht Master (coordinator)

## Context and problem statement
The early-trial gate (Gt, `docs/process/phase-gates.md`) requires a trial that is one step to get, needs no toolchain, runs on
Apple Silicon, never modifies originals, fits a 10-item checklist, has one feedback link and deletes cleanly. Phase 1 has no
GUI, so the first trial is the command-line engine. The trial must also keep HEIC decoding out (SQ-1, ADR-0004).

## Decision drivers
* T1 to T10, above all "one step" and "nothing left behind".
* No signing identity exists yet, so macOS Gatekeeper will block a downloaded binary.
* The build must be reproducible by CI and checkable without a Mac in the loop.
* Keep dependencies and the supply chain small (ADR-0003, ADR-0005).

## Decision
1. **A `trial` cargo feature on `leoht-cli`** (T10). It adds one command, `leoht trial feedback`, which prints version,
   build id, platform and cache location plus a pre-filled "new issue" link (T7). Nothing is sent; the person opens the link.
   Normal builds have no such command (usage error, exit 2); a test pins both. `cargo xtask check-trial` now checks the
   dependency tree *with* `--features trial`, so the feature can never pull in HEIC decoding.
2. **One zip, one folder:** `leoht-trial-macos-arm64.zip` unpacks to `leoht-trial/` holding `leoht`, `try.sh`, `README.txt`
   and `samples/`. `try.sh` sets `LEOHT_CACHE_DIR` to `leoht-trial/cache`, so everything Leoht writes is inside that folder and
   deleting the folder removes the trial completely (T9). It also holds the guided demo, the watch demo and the feedback helper.
3. **Unsigned, with a one-line Gatekeeper workaround** (T4): `cd ~/Downloads/leoht-trial && xattr -dr com.apple.quarantine . &&
   ./try.sh`. `try.sh` repeats the `xattr` call itself, so the line is safe to run twice. Signing and notarisation need an Apple
   Developer account and are deferred to the G-commercial work.
4. **Generated samples, JPEG and PNG only** (T3, SQ-1): `leoht_testkit::trial` draws 18 deterministic pictures (16 good, 2
   deliberately damaged) with the rotation cases of EXIF orientation (1, 3, 6 and 8; the mirrored values 2, 4, 5 and 7 are not in the
   trial samples), plus a note and a hidden folder a scan
   must skip. Nothing to license; provenance is recorded in `tests/fixtures/PROVENANCE.md`.
5. **`cargo xtask package-trial`** builds the zip from an already-built binary after running the HEIC check on the dependency
   tree *and on the binary itself* (`leoht info` must say HEIC is not decoded). It uses a small built-in zip writer (stored
   entries, Unix permissions, fixed timestamps, `unzip -t` in its tests) instead of a new dependency or the `zip` tool, which
   not every machine has.
6. **The CI workflow `trial.yml` produces the zip as a workflow artifact only** and runs `trial/rehearse.sh`, a scripted
   cold-start rehearsal (clean folder, empty HOME, no Rust on PATH, quarantine mark, the exact first-launch line from the README,
   every checklist command, hashes of the samples before and after). It never creates a release, tag or issue. Publishing is a
   separate decision by Keith.

## Consequences
* Good: one folder to get and to delete; the rehearsal is repeatable on every change to the trial; HEIC cannot slip in.
* Bad: the first launch needs one Terminal line; a stored (uncompressed) zip is about 2.3 times larger than a deflated one
  (8 MB instead of about 3.5 MB on Linux; acceptable for a trial); the rehearsal on a runner cannot show the real Gatekeeper dialog or a person's confusion.
* A GUI trial (Phase 2 onwards) will need a different launch story (signed app or the same quarantine line for a `.app`);
  this ADR covers command-line trials only.

## Notes added on acceptance (Keith, 2026-11-29)
* **Signing before anyone else.** The unsigned build with the `xattr` line is accepted for **Keith's own trial only**. Apple
  Developer ID signing **and** notarisation are required before any trial by people other than Keith. Until that is done the
  release stays a GitHub pre-release meant for Keith. (Also recorded in `docs/process/phase-gates.md`.)
* **Feedback channel.** Keith gives feedback for this trial in the Leoht Master chat, not on GitHub (his message t43u); Master
  logs his notes and verdict on the trial issue. T7 is therefore satisfied by the chat for this trial. `leoht trial feedback`
  and the pre-filled issue link stay for later testers. No test feedback issue is filed.
* **Distribution.** The zip is attached to a GitHub pre-release (`trial-gt-lib-1`), built by the `Trial build` workflow from
  the merged `main`; the checklist carries the direct download URL (T1).

