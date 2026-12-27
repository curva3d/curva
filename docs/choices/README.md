# Choices waiting on the owner

One page per open question the owner has to answer, written so he can decide without reading code
or researching anything (`AGENTS.md`, "The project owner"). Each page has the question, what it
changes for him as a user, two or three options with their consequences, a recommendation, and
what nobody has checked yet.

These pages are for the orchestrator to put to the owner (`AGENTS.md`, "The owner speaks to the
streams through the orchestrator"). They decide nothing by themselves. Once the owner answers, the
orchestrator relays his words, the decision is recorded in `docs/decisions/` if it is a significant
one, and the page here is removed in the same pull request (a suggestion for the orchestrator).

| Page | Question | Recommendation |
|---|---|---|
| [dxf-dwg-export-version.md](dxf-dwg-export-version.md) | Which DXF and DWG versions may Curva export, and which is the default? (#1150, spec #1312) | Offer all of Rhino's versions in a small window; 2018 by default once each version passes the round-trip tests |
| [merge-queue-from-scheduled-sessions.md](merge-queue-from-scheduled-sessions.md) | How do finished pull requests get into the merge queue when only scheduled sessions are running? | An interactive orchestrator session queues the current list now; let scheduled sessions queue only if that permission can be limited to queueing |
| [opo-join-test-changes.md](opo-join-test-changes.md) | The new OPO wall join changes six numbers in the approved acceptance plan and loses the preview when a wall folds back on itself (#1346, #1347) | Accept the six numbers; report the fold-back to OPO; let architecture keep a preview of its own meanwhile |
| [history-model-916.md](history-model-916.md) | Who writes the spec for the bigger history model that smart objects need (#916)? | Move #916 to the architecture stream as a spec for the owner's approval |
| [rhino-8-in-scheduled-sessions.md](rhino-8-in-scheduled-sessions.md) | How do mesh and testing measure in Rhino 8 when their sessions run on a schedule? | Interactive sessions while the owner is at the PC |

Written on 21 December 2026 from `status/orchestrator.md` (the orchestrator's page of 21 December,
pull request #1353) and the issues and pull requests each page names. Text only: nothing here was
built, run or measured.
