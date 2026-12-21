# Choice: what, if anything, moves from Backlog into the next release

**For:** the owner, through the orchestrator · **Milestones:** Backlog (50 open issues, 25 of them
`agent-ready`) and 0.1.9 (17 open, kept as the next release's list) · **Source:**
`status/orchestrator.md` ("whether a release milestone takes anything from Backlog", and direction
2: only the owner moves issues into a release) · 21 December 2026

## The question

0.1.9 came out on 20 December. Its 17 unfinished issues stay in the milestone as the next release's
list; 13 of them are the features stream's. Streams take release issues before Backlog ones, so
anything left in Backlog waits until the release list is empty. Three Backlog issues stand out
because Curva loses part of your drawing when it saves to another format:

| Issue | What is lost | Ready to start? |
|---|---|---|
| #1149 | Object names, when Curva saves DXF or DWG | yes, `agent-ready` |
| #1051 | A leader's text: Rhino 8 opens a leader with no text | yes, `agent-ready` |
| #1153 | STEP export writes only surfaces and solids; lines, circles and other curves are left out (Rhino 8 writes them, measured 13 December) | not yet labelled |

The audit findings and the tolerance question have their own pages
([audit-findings-912-to-914.md](audit-findings-912-to-914.md),
[document-tolerance-915.md](document-tolerance-915.md)), and the DWG version choice (#1150) is on
[dxf-dwg-export-version.md](dxf-dwg-export-version.md) (pull request #1356).

## What it changes for you

Whether files you send to consultants in DXF, DWG or STEP come out whole in the next release, or
only later. The rest of Backlog is mostly missing Rhino options and commands, which you can work
around.

## Options

| Option | What happens |
|---|---|
| **A. Move the three file-loss issues into the next release; #1153 starts with curves only** | Files sent out keep names, leader texts and curves. Features' list grows from 13 to 16, so the speed items already on it (such as #475, #476) may finish a little later. |
| **B. Move nothing; keep the release list as it is** | The release is about speed and the layouts and print panels. File losses stay until after it. |
| **C. Move a larger group (also the `agent-ready` Rhino command and option gaps)** | More of Rhino's commands sooner, but the release grows by about twenty issues and its date moves out. |

## Recommendation

**A.** Losing data in a file you hand to someone else is worse than a missing option, and two of
the three are ready to start. #1153 would begin with curves, the step the testing stream proposed
and Rhino's own export matches; meshes and text in STEP need their own design.

## Not checked yet

- That the next release keeps the milestone name 0.1.9: the orchestrator says its items stay there
  "as the next release's list"; renaming it is the orchestrator's.
- What Rhino 8 writes to STEP for meshes, hatches and text: its export hung on a mesh in the
  testing stream's runs, so those kinds are unmeasured.
- No release date exists, so "later" above is not a date.
