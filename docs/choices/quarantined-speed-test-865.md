# Choice: how to bring back the quarantined speed test (#865)

**For:** the owner, through the orchestrator · **Issue:** #865 (Backlog, features, `flaky-test`)
· **Source:** the issue, `docs/quarantine.md`, your answer of 6 December on #917 · 21 December 2026

## The question

`many_boxes_are_drawn_quickly` checks that drawing the hidden lines of 25 boxes takes under 20
seconds. It passes in about 0.6 s on its own, but sometimes went over 20 s when the whole kernel
test suite ran at once with other builds on the machine, probably because it waits for the
processor rather than being slow itself. On 6 December you let it be quarantined (#917): it is
skipped in normal runs and listed in `docs/quarantine.md`. That stops the false failures, but
the test now protects nothing. Bringing it back changes a test already on `main`, which needs your
yes (orchestrator direction 29).

## What it changes for you

Nothing on screen. It decides whether Curva keeps an automatic alarm if drawing hidden lines ever
becomes much slower, for example after a kernel upgrade.

## Options

| Option | What happens |
|---|---|
| **A. Move it to a test file of its own, keeping the 20 s limit** | It runs as its own program, away from the rest of the suite, so it no longer competes with other tests. It comes out of quarantine and guards speed again. Small change. |
| **B. Raise the limit (for example to 60 s)** | Fewer false failures, but a real slowdown has to be three times worse before anyone notices, and it may still fail on a busy machine. |
| **C. Keep it quarantined** | No false failures and no speed alarm. It can still be run by hand. |

## Recommendation

**A.** It was the issue's first option, it keeps the limit you would expect, and it removes the
reason for the failures instead of hiding them.

## Not checked yet

- That running alone cures it: the cause ("waiting for other tests") is likely but not proven, and
  the test was not run in a separate file for this page.
- Whether CI runs the test files of a crate in parallel with each other: not looked up.
