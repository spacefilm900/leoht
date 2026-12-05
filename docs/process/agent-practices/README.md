# Agent practices

How worker agents (and Leoht Master, when implementing) write, debug and sign
off work in this repository. These files are part of the process agents are
briefed to follow. They sit beside ADR-0003, `CONTRIBUTING.md` and the Phase 2
test strategy; they do not replace them.

| Practice | Verdict | File |
|---|---|---|
| Verification before completion | **Adopted**, with Leoht commands | [verification-before-completion.md](verification-before-completion.md) |
| Systematic debugging | **Adopted**, with Leoht cautions | [systematic-debugging.md](systematic-debugging.md) |
| Test-driven development | **Adapted** (not the upstream "delete first" rule) | [test-driven-development.md](test-driven-development.md) |

## Why and how (case-study note)

On 2026-12-02 we evaluated three skills from Jesse Vincent's
[Superpowers](https://github.com/obra/superpowers) project (MIT licence;
copyright Jesse Vincent, 2025): verification-before-completion,
systematic-debugging, and test-driven-development. The usual install is a
plugin that a coding agent loads automatically (Claude Code's marketplace,
Cursor's `/add-plugin superpowers`, `npx skills add obra/superpowers`, and
others). Grok Bot also offers Superpowers as a plugin of many skills, including
`using-superpowers`, which would force a skill lookup before every reply and
would apply to all of Keith's bots, not only Leoht. We therefore did not
install the plugin. The three practices are useful here — especially evidence
before a success claim, and finding the root cause before fixing — but the
upstream TDD rule that code written before tests must be deleted would fight
our spikes, golden-image updates and performance baselines. We adopted the
first two practices and adapted the third, as short Leoht-specific files in
this folder, which executor briefs point to. Attribution: [NOTICE.md](NOTICE.md).

## What agents should do

Read the three practice files at the start of an implementation or debugging
task. Follow them while you work. Quote evidence, not intention, when you
report. Leoht Master should include the brief snippet in
[task-dispatch-template.md](../task-dispatch-template.md) in each executor
brief.
