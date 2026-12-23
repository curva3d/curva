# Choice: do audit findings #912, #913 and #914 join the next release?

**For:** the owner, through the orchestrator · **Issues:** #912, #913, #914 (audit F-02 to F-04,
Backlog, features) · **Source:** `status/orchestrator.md`, "Decisions waiting on the owner"
("Decide when 0.1.9 is planned out"); the audit report, pull request #910 · 21 December 2026

## The question

The code audit of 4 December found six high findings, filed as #911 to #916. #911 is already being
worked on, #916 has its own page ([history-model-916.md](history-model-916.md), pull request
#1356), and #915 has its own page ([document-tolerance-915.md](document-tolerance-915.md)). The
other three are labelled `features` and `audit` but not `agent-ready`, because the audit said you
read it first. The orchestrator held the question "until 0.1.9 is planned out"; 0.1.9 came out on
20 December, so it is due now.

| Issue | In plain words | Measured by the audit | Effort (audit's estimate) |
|---|---|---|---|
| #912 | After every command, Curva rebuilds every object that has history, changed or not | 20 solids with history meshes, nothing changed: about 1.1 s added to every command | medium |
| #913 | Curva finds an object by walking the whole list, so actions on many objects slow down sharply on big models | 60,000 lines: select all 3.8 s, move all 0.4 s (10,000 lines: 29 ms) | medium |
| #914 | A curve read from a `.curva` file is not checked, so a damaged file can crash Curva when the curve is drawn | an empty polyline in a file crashes Curva; if it is the recovery file, possibly on every start | small |

## What it changes for you

#912 and #913 are about speed in larger models: every command gets slower as history objects pile
up, and selecting a whole large model can freeze. The audit names #913 as a likely cause of #475
(selecting the house model freezes Curva), which is already on the next release's list. #914 is
about never crashing on a bad file.

## Options

| Option | What happens |
|---|---|
| **A. All three join the next release and become `agent-ready` for features** | Features takes them after its current list. #913 may close #475 on the way. Features' list grows by two medium items and one small one. |
| **B. Only #913 and #914 join; #912 waits for the history model (#916)** | The quick crash fix and the likely cause of #475 go first. #912 is done once, inside the larger history work, instead of patched now and changed again later. |
| **C. They stay in Backlog** | Nothing changes. Large models stay slow, and a damaged file can still crash Curva. |

## Recommendation

**B.** #914 is small and protects your files; #913 is the probable root of a freeze already on the
release list. #912 touches the same code as the bigger history model, so it is cheaper to fix there,
unless #916 is not going to start soon, in which case **A**.

## Not checked yet

- That #913 really causes #475: the audit says "likely", and nobody has measured #475 with an
  index in place.
- The audit's numbers are from 4 December (release build, a 2-core machine); the code has changed
  since. Not re-run for this page.
