# Test-driven development

Adapted for Leoht from the `test-driven-development` skill in
[obra/superpowers](https://github.com/obra/superpowers) (MIT; see
[NOTICE.md](NOTICE.md)).

## The rule (for production behaviour)

For new features, bug fixes and behaviour changes in the Rust engine, model,
catalog, scan, thumb and edit code: write a failing test first, watch it fail
for the right reason, write the minimum code to pass, then refactor while the
tests stay green.

If you did not watch the test fail, you do not know that it tests the right
thing. A test that passes as soon as you write it is testing existing
behaviour: change the test, or write a different one.

## The cycle

1. **Red.** One test, named for the behaviour, exercising real code (mocks
   only when there is no other way). Run it:
   `cargo test -p <crate> <test_name> -- --exact` (or the `tests/` target
   you are using). Confirm it fails because the feature or fix is missing,
   not because of a typo or a compile error in the test.
2. **Green.** The smallest change that makes that test pass. Do not add
   options or paths the test does not require.
3. **Check the suite.** Before calling the change done, run the workspace
   tests (`cargo test --workspace --all-features --no-fail-fast`, or
   `cargo xtask ci` before a PR). A green run of only your new test is not
   a green suite. Name any failure you see, including ones you did not cause.
4. **Refactor.** Clean names and duplication only after green. Do not add
   behaviour here.

Place tests at the level described in ADR-0003 and
`docs/process/phase-2-test-strategy.md`: unit tests beside the code,
integration tests in `tests/`, property tests for invariants, insta snapshots
for formats, and goldens or volume tests where those documents require them.

## Exceptions (do not ask Keith each time)

These are written exceptions. They are not a free pass to skip tests for
production behaviour.

- **Spikes and exploration.** Phase spikes (for example 2.0) may write code
  first to answer a question. Keep the spike report and the spike code. Do
  not delete them in the name of TDD. When a finding is turned into
  production code, start that work with tests.
- **Generated code, docs, CI workflows, config, licence tables, and
  cargo-deny or CodeRabbit settings.** No behaviour test is required first.
  Existing checks (`cargo xtask ci`) still apply.
- **Golden images.** Do not hand-write or hand-edit reference PNGs.
  Implement or change the renderer, let the golden test fail, inspect the
  actual image, then re-record only with `cargo xtask bless`. The PR must
  show before and after and say why (`tests/golden/README.md`). Never raise
  a tolerance to hide a change.
- **Performance and volume baselines.** These are recorded after the fact
  from several CI runs (`cargo xtask record-baselines`, `perf/README.md`).
  Volume stays advisory. You cannot red-green a median of five or more
  shared-runner samples in the usual way. Still add a work-count or unit
  test when the behaviour is deterministic.
- **UI layout sketches.** Exploring an egui (or later Swift) layout may
  come before a snapshot. Behaviour in `leoht-ui-model` is still test-first.
  Visible snapshot changes follow the Phase 2 test strategy (a reviewed PR,
  1x and 2x, light and dark, no real photos as goldens).

## What we do not adopt from the source skill

The upstream skill says that if you wrote production code before the test,
you must delete it and start again, and that there are no exceptions without
the human's permission. We do not adopt the automatic-deletion rule: it
would destroy legitimate spike work and fight the golden and performance
procedures. We also do not require a ping to Keith for the exceptions listed
above.

## Bug fixes

A bug in production behaviour gets a failing regression test first, then the
fix. The test should fail when the fix is reverted.
