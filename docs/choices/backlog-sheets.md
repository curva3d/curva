# Backlog questions waiting on the owner

Choice pages for open Backlog issues that cannot move without the owner's answer. Same form as the
pages listed in `README.md` in this folder (pull request #1356): the question, what it changes for
him, two or three options, a recommendation, and what nobody has checked. They decide nothing by
themselves; the orchestrator puts them to the owner and relays his words. Kept apart from
`README.md` so the two pull requests do not clash; the orchestrator may merge the tables later.

| Page | Question | Recommendation |
|---|---|---|
| [cla-check-1083.md](cla-check-1083.md) | Add the GitHub Actions setting that lets the CLA check run again (#1083, #905)? This one is an action only an admin can take. | Yes, then make CLA required as decided on 5 December |
| [audit-findings-912-to-914.md](audit-findings-912-to-914.md) | Do audit findings #912 to #914 join the next release? | #913 and #914 now; #912 with the history model (#916) |
| [document-tolerance-915.md](document-tolerance-915.md) | Should geometry follow the document's tolerance, as in Rhino? (#915) | Yes, spec first |
| [quarantined-speed-test-865.md](quarantined-speed-test-865.md) | How to bring back the quarantined speed test (#865)? | Its own test file, same 20 s limit |
| [backlog-into-next-release.md](backlog-into-next-release.md) | What moves from Backlog into the next release? | The three file-loss issues (#1149, #1051, #1153 curves first) |

## Backlog issues looked at and left without a page

Read on 21 December 2026 (all 50 open Backlog issues by title; the ones below in full).

- **Already on a page in pull request #1356:** #1150 (DWG version choice, with spec #1312), #916
  (history model), #847, #733 and #1297 (need Rhino 8 in scheduled sessions).
- **Looks settled already:** #1044 (Revolve crease count): direction 11 of the orchestrator's page
  records the owner's yes of 7 December to keeping solidcore's 14 creases against Rhino's 16 as a
  known difference. The orchestrator may update or close the issue.
  #1148 (DWG drops three hidden dimension points): the features stream's page lists branch
  `1148-dwg-block-objects` under the test changes the owner approved on 14 December.
- **Technical, so the streams decide** (`AGENTS.md`, "The project owner"): #1158 (switching custom
  kernel operations to solidcore; the release rule already says when), #989, #810, #457, #349
  (waits for an upstream release).
- **Need measuring in Rhino 8 first, no choice yet:** #1016 (drag to move, Alt to copy), #1060
  (dimension text that does not fit), #444 (SketchUp import options).
- **`agent-ready` already:** 25 issues (#1149 and #1051 among them), mostly missing Rhino commands and options. They only
  need a release, which is the question on
  [backlog-into-next-release.md](backlog-into-next-release.md).

Text only: nothing here was built, run or measured for these pages, except listing the CLA
workflow's latest runs.
