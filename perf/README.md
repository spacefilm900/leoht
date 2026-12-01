# Performance baselines (FR-FND-07)

`baselines.json` is what the `Volume` workflow (`.github/workflows/volume.yml`) compares each run with.
It is **derived** from the raw CI runs in `samples/`; do not edit the numbers by hand.

## Why a median of several runs
One run on a shared GitHub runner is a noisy measurement. The same code took 262 to 514 ms (and once 1 001 ms)
for a 1k cold scan on `macos-15`, and 21 to 33 s for 10k thumbnails. A baseline from a single run either fails good
code or hides regressions, so the baseline is the **median of at least five runs** (`cargo xtask record-baselines`
refuses fewer), and `spread` keeps the fastest and slowest run it came from.

## The rule
A metric fails the Volume check when it is over its FR-FND-07 budget, or when it is more than 25% **and** more than
100 ms slower than the baseline **and** slower than the slowest run recorded in `spread`
(`tests/perf/mod.rs`, `check`). The last condition is there because a median is by definition passed by about half of
all good runs: with the median alone and the 25%/100 ms rule, 4 of the 7 recorded `macos-15` runs would have failed
on code that had not changed. Volume stays **advisory** (not part of `CI OK`).

## Re-recording
1. Pick CI runs of the `Volume` workflow on `main` (push or nightly; not PR runs, which measure other code), at least
   five, for the same synthetic library. Note each run's id, commit, trigger and date.
2. For each run and each platform (`macos-15` and `ubuntu`), download the artifact and write one sample file:

   ```sh
   RUN=46536792701 SHA=5f28e0e EVENT=push DATE=2026-11-30
   for p in macos-15 ubuntu; do
     gh run download "$RUN" --repo spacefilm900/leoht -n "volume-$p" -D "/tmp/v-$p-$RUN"
     jq -n --arg run "https://github.com/spacefilm900/leoht/actions/runs/$RUN" --arg commit "$SHA" \
        --arg event "$EVENT" --arg date "$DATE" \
        --slurpfile a "/tmp/v-$p-$RUN/volume-1000.json" --slurpfile b "/tmp/v-$p-$RUN/volume-10000.json" \
        '{run:$run, commit:$commit, event:$event, date:$date, cpus:$a[0].cpus,
          metrics_ms:{"1000":$a[0].metrics_ms, "10000":$b[0].metrics_ms}}' > "perf/samples/$p/$RUN.json"
   done
   ```
3. `cargo xtask record-baselines` rewrites `baselines.json` (medians, spread, run list). Commit both. A unit test in
   `xtask` fails if `baselines.json` is not exactly what the samples give.
4. Re-record when a change is *meant* to move a number (for example the thumbnails after PR #14's reduced JPEG decode),
   never to make a regression pass. Link the runs in the PR.

## Current baselines (2026-12-01)
Seven `main` runs, 2026-11-28 to 2026-11-30, commits `dfd8c19` to `5f28e0e`, for both platforms. The library is
synthetic (640x480 JPEGs of about 20 KB): treat the numbers as a floor, not a forecast. The thumbnails baseline was
taken with the old full decode and goes stale when PR #14 merges.
