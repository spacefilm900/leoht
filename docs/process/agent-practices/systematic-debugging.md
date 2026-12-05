# Systematic debugging

Adapted for Leoht from the `systematic-debugging` skill in
[obra/superpowers](https://github.com/obra/superpowers) (MIT; see
[NOTICE.md](NOTICE.md)).

## The rule

Do not propose or apply a fix until you know the root cause. Patching a
symptom, or trying several changes at once to see if they help, is not
acceptable.

Use this for test failures, unexpected behaviour, performance problems, build
or CI failures, and bugs found in a trial. Use it especially when a quick
fix seems obvious, or when a previous fix did not work.

## The four phases

Complete each phase before the next.

### 1. Find the root cause

- Read the full error, the stack and the line numbers. Do not skip warnings.
- Reproduce it. If you cannot, gather more data; do not guess.
- Check recent changes: `git diff`, recent commits, new dependencies, and
  differences between CI and a local run.
- In a multi-layer failure (a CI job, an xtask, a crate, a fixture), record
  what enters and leaves each layer and find where it first goes wrong.
- Trace a bad value back to where it was produced, and fix it there.

### 2. Compare with what works

- Find a similar passing test or a working path in this repository.
- List the differences, however small.
- If you are following a pattern, read the relevant ADR, spec or reference
  completely before applying it.

### 3. One hypothesis

- Write it down: "I think X is the cause because Y."
- Change one thing to test it.
- If it is wrong, form a new hypothesis. Do not stack fixes.

### 4. Fix the cause

- First, add a failing regression test when the bug is in production
  behaviour (see [test-driven-development.md](test-driven-development.md)).
- Make one change that addresses the cause. No drive-by refactors.
- Re-run the failing test, then verify as in
  [verification-before-completion.md](verification-before-completion.md).
- If the fix fails, stop and count. Fewer than three attempts: return to
  phase 1 with the new information. Three or more: stop, consider whether
  the design is wrong, and ask Leoht Master (and Keith if it is a gate).
  Do not try a fourth fix on your own.

## Leoht-specific cautions

- A failing **Volume** or Full-size check on a shared runner is often noise
  (`perf/README.md`). Check whether the run is over budget and slower than
  the slowest recorded sample. Do not "fix" it by re-recording baselines
  unless the change was meant to move the number.
- Truncated JPEGs are flagged damaged at thumbnail time, not during a bare
  scan (FR-LIB-10). A report that "scan missed it" may be that limit, not a
  new bug.
- Do not weaken tests, raise golden tolerances, or skip clippy to make a
  failure go away.
- If you conclude there is no root cause in our code, say what you
  investigated. Only then add honest handling (a clear error, a retry) for
  something truly environmental or external.
