# Verification before completion

Adapted for Leoht from the `verification-before-completion` skill in
[obra/superpowers](https://github.com/obra/superpowers) (MIT; see
[NOTICE.md](NOTICE.md)).

## The rule

Do not claim that work is complete, fixed, passing or green unless you have
fresh evidence from a command you ran in this session, or from a GitHub check
you have actually opened. "Should pass", "looks correct", a previous run, or
another agent's report is not evidence.

Before any such claim:

1. Name the command or check that would prove it.
2. Run that command in full, or open the GitHub check, now.
3. Read the output, the exit code and the number of failures.
4. If it does not confirm the claim, report the actual status and the evidence.
5. Only then make the claim, and quote the evidence (for example:
   `cargo test -p leoht-catalog`: 42 passed, 0 failed).

## What to run

| Claim | Evidence |
|---|---|
| The change is ready to push or to open a PR | `cargo xtask ci` in this session, exit 0. That is fmt, clippy with `-D warnings`, `cargo test --workspace --all-features --no-fail-fast`, docs, cargo-deny, size, privacy and trial checks. Install cargo-deny with `cargo install cargo-deny --locked` if needed. |
| The PR is green / CI passed | The GitHub **CI OK** check on this PR's head is success. Local `cargo xtask ci` is not the same thing. |
| This test or bug is fixed | Re-run the test that failed (`cargo test -p <crate> <test_name> -- --exact`, or the integration target you used). It failed before the fix and passes now. |
| Goldens updated | `cargo xtask bless` only, never hand-edited PNGs. The PR shows before and after and says why (`tests/golden/README.md`). |
| Performance improved, or no regression | Follow `perf/README.md`. Volume and Full-size are **advisory** and noisy: a single run is not proof, and baselines are not re-recorded to silence a noisy fail. |
| A Phase 2.1+ engine or model crate has no GUI dependency | `cargo xtask check-ui-boundary`, when that command exists on the branch (ADR-0010). |
| A plan item or requirement is done | A short checklist against the plan or FR, each item evidenced, with gaps listed. |
| Docs-only change | Say what you did and did not run. GitHub **CI OK** is still the merge gate. Do not tick "`cargo xtask ci` passed locally" if you did not run it. |

Windows tests, Volume and Full-size are not part of **CI OK**. Do not say
"all CI is green" when only CI OK is green, and do not treat an advisory
Volume fail on unchanged code as a defect you must fix.

Do not claim a trial works for Keith until he has tried it.

## Reporting

In the PR or your hand-back, state the commands you ran, the result, and the
CI OK status if the PR exists. If something failed, name it.
