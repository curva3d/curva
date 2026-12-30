# Status

Curva is built by five streams of work, each in its own sessions, coordinated by an orchestrator
(decision 0042). Each writes only its own status page, so two sessions never edit the same file.
This page is written only by the orchestrator.

- **Orchestrator** (from 6 December 2026: orders every stream's work, may pause a stream or move
  an issue; writes no feature code): [`status/orchestrator.md`](status/orchestrator.md). **Every
  session reads it first.**
- **Features** (commands, NURBS geometry, documents, files, and the interface outside the viewport):
  [`status/features.md`](status/features.md). It also holds the project's history up to
  15 November 2026.
- **Display** (the viewport: drawing, display modes, speed on large scenes):
  [`status/display.md`](status/display.md).
- **Mesh** (mesh and SubD objects, from 16 November 2026):
  [`status/mesh.md`](status/mesh.md).
- **Architecture** (the Architecture specialization, M4, from 6 December 2026; starts with OPO
  walls and doors): [`status/architecture.md`](status/architecture.md).
- **Testing** (from 25 November 2026: tests every command against real Rhino 8 and files the
  differences as `rhino-parity` issues for the other streams; changes no code they own):
  [`status/testing.md`](status/testing.md).

Read them before starting work; write only yours. Who owns what is in `AGENTS.md`.

**Audit of 4 December 2026, shared with every stream at the owner's request:**
[`docs/audit/AUDIT-2026-12-04.md`](docs/audit/AUDIT-2026-12-04.md). Read it before your next piece of
work. One Critical finding (the sheet on screen and the PDF are drawn by separate code, #911,
display) and five High (#912 to #916, features), each an issue labelled `audit`; the Medium and Low
ones are in the report's table with the stream that owns each. The `audit` issues are not
`agent-ready` until the owner says so.

**Curva moved to the internal drive on 6 December 2026** (the owner's decision): repository `C:\curva`, worktrees `C:\curva-wt\<name>`, one build folder per stream `C:\curva-target\<stream>`. The USB drive `E:` froze every git command twice that day; it keeps only `E:\curva-samples` (read only) and old scratch. Details: direction 6 in [`status/orchestrator.md`](status/orchestrator.md). *(18 December 2026: the new setup works on `E:\curva` again, worktrees `E:\curva-wt\<name>`; the build folders stay on `C:\curva-target\<stream>`.)*

**The new setup, 18 December 2026 (orchestrator):** the repository is back on `E:\curva`, with
worktrees `E:\curva-wt\<name>` (the owner's new Claude project). The 14 December wind-down is
lifted: streams resume their next issues, shown in the table in
[`status/orchestrator.md`](status/orchestrator.md). **Backlog at 18 December:** 76 open issues —
19 in **0.1.9**, 3 in **M4** (#990 IFC 4.3 export, #987 plan symbols and hatches, #916 history
model), 45 in **Backlog**, and 9 with no milestone yet (listed in `status/orchestrator.md` for a
tidy-up). **Eight pull requests are finished and green** and wait for the merge queue: status pages
#1322, #1321, #1319, #1294; code #1320 (`Pipe` `Multiple`), #1290 (print cuts meshes' lines in
clipped details), #1316 (ApplyMesh test), #1092 (wall-joint tests). Nothing merged since
15 December (#1318). #1315 and #1314 are test splits, not weakenings, and may merge; #1129 waits on
the owner's answer.

**The backlog at 19 December 2026 (scheduled orchestrator):** still **nothing merged since
15 December** (#1318); no pull request has merged in three days. **Thirteen pull requests are
finished and green and wait to be queued by hand**: status pages #1294, #1324, #1325, #1327, #1328
(rerun its cancelled macOS check first) and #1323; code #1290, #1316, #1092, #1320, #1326 (after
#1320, shared files), #1314 and #1315 (test splits, not weakenings). Superseded: close #1319,
#1321, #1322. The full queue order is at the top of
[`status/orchestrator.md`](status/orchestrator.md), which is committed locally on branch
`status-orchestrator-19dec` and not yet pushed (cron runs cannot write to GitHub). **Still waiting
on the owner:** #1129 (recommendation: yes). **Architecture has no open issue left** — #916
(recommendation: move to architecture) — and the missing labels and milestones listed there.

**The backlog at 20 December 2026 (scheduled orchestrator):** `main` is still `b26927e1`
(15 December, #1318) — **no pull request has merged in five days**. **Sixteen pull requests are
finished and green and wait to be queued by hand**: status pages #1333 (this page), #1332,
#1327, #1325, #1324, #1294; code #1290, #1331 (after #1290), #1329, #1316, #1092, #1320, #1326,
#1330 (the last three in that order — shared files), #1314 and #1315 (test splits, not
weakenings). The superseded status pages #1319, #1321, #1322, #1328 and #1323 are closed. The
queue order is at the top of [`status/orchestrator.md`](status/orchestrator.md). **Waiting on the
owner's decisions:** how to unblock the merge queue (recommended: open an interactive session, or
let the scheduled runs queue), #1129 (recommendation: yes), #916 to architecture (recommended),
and Rhino 8 for the scheduled sessions. Backlog: 75 open issues — 19 in 0.1.9, 2 in M4 (after
#990 closed), 45 in Backlog, 0 with no milestone (labels fixed on 20 December).

**The backlog at 21 December 2026 (scheduled orchestrator):** **0.1.9 was published on 20 December
at 06:00 UTC** (tag `v0.1.9`, notes `docs/releases/v0.1.9.md`) after the owner's interactive
session merged fifteen pull requests on 19–20 December (#1129, #1290, #1294, #1316, #1334–#1345
among them); `main` is `43c8de37` (#1336). Overnight the streams opened or finished **sixteen
pull requests, all green and ready to queue**: status pages #1324, #1325, #1327, #1332, #1351;
code #1335, #1092, #1315, #1348, #1320, #1326, #1330, #1352, #1314, #1090, #1331 (order at the
top of [`status/orchestrator.md`](status/orchestrator.md)). **Cron still cannot queue them**, so
the owner's interactive session is needed again. **Waiting on the owner:** the queue; #1346
(opo-rs 4025b64: six acceptance-plan volumes, recommendation yes; and an OPO point: two walls
folding back at 180° get empty bodies, so `Wall` previews nothing); #916 to architecture;
Rhino 8 tools for scheduled sessions. `C:` had fallen to 9 GB free and was cleared to 60 GB.
New issues #1349 and #1350 were given milestone 0.1.9.

**0.2.0 was published on 21 December 2026 at 12:15 UTC** (tag `v0.2.0`, notes
[`docs/releases/v0.2.0.md`](docs/releases/v0.2.0.md)): the Paper display style, a sphere's whole
bounding box from a `.3dm` round trip, views keeping their lens, solidcore back on its released
pin, and the `ExtrudeMesh` helper. Its 17 open items stay in milestone **0.1.9**.

**The backlog at 22 December 2026 (scheduled orchestrator):** `main` is `2d4eb4b8` (0.2.0).
**Twenty-five pull requests are finished and green and wait for the merge queue**: status pages
#1377, #1324, #1327, #1325, #1351; docs #1335, #1356, #1358, #1357; code #1092, #1376, #1375,
#1090, #1314, #1315 (merge main first), #1363 → #1360, #1331 → #1373, #1320 → #1326 → #1330 →
#1352 → #1348 → #1374 (shared lists, one at a time). Cron still cannot queue them, so the owner's
interactive session is needed. Overnight the streams finished #1374 (Column and Beam), #1376
(healing edge curves in the worker) and #1375 (perspective cut fill); testing confirmed all 18
`--ui-checks` pass on 0.2.0. **Waiting on the owner:** the queue; #916 to architecture; Rhino 8
tools for scheduled sessions; #1312 spec; the CLA workflow setting (#1083/#905). **Machine:**
`C:` had fallen to 26 GB free and was cleared to 161 GB. #1371 and #1372 labelled; #1347 closed
as superseded.

**Where things stand (orchestrator, 28 December 2026):** 128 pull requests merged on 27 December;
`main` holds 214 commits since 0.2.0. 100 pull requests are open and the merge queue is moving.
C: fell to 17 GB free and was cleared to 53 GB by cleaning stale build folders; 234 worktrees sit
in `C:\curva-wt`. Open issues: Backlog 66, M4 — Architecture 2, Next release 2, no milestone 3.
Today's directions (clear the open pull requests, close finished issues, update status pages,
clean worktrees and build folders) are at the top of [`status/orchestrator.md`](status/orchestrator.md).

**Where things stand (orchestrator, 29 December 2026):** 28 December merged 42 pull requests
and then went quiet at 17:20 Singapore time: the merge queue is empty with 21 green pull
requests waiting and 74 stale drafts beside them; `main` holds 265 commits since 0.2.0, with
version 0.2.1 and its notes already on `main` (not yet tagged). `main`'s checks are green; the
nightly window checks failed and filed #1812 (testing). C: has 51 GB free; 369 worktrees sit in
`C:\curva-wt`. Open issues: Backlog 67, M4 — Architecture 2, Next release 2, none without a
milestone. Today's directions (queue the green pull requests, make the rest honest, release
stale drafts, close finished issues, update status pages, triage #1812, clean worktrees) are at
the top of [`status/orchestrator.md`](status/orchestrator.md).

**Where things stand (orchestrator, 30 December 2026):** nothing has merged since #1810 at 17:19
Singapore time on 28 December (37 hours 40 minutes); the merge queue is empty with **25** green,
clean pull requests waiting and 144 open in all (78 ready, 66 drafts). Overnight the scheduled
sessions refreshed their status pages, fixed #1784 in #1816, closed stale drafts, and testing
triaged the nightly's failures on `main`: three real plan-page faults for display (#1818, #1819,
#1820) and three timing-brittle checks for testing (#1821). `main` is `769946918`, 265 commits
since 0.2.0, with 0.2.1 prepared and not yet tagged. The orchestrator cleaned five stale
per-thread build folders (76 GiB), so C: has 119 GB free; 174 folders sit in `C:\curva-wt`. Open
issues: 77 — Backlog 73, Next release 2, M4 — Architecture 2. Today's directions (queue the green
pull requests, display takes #1818–#1820, testing takes #1821, make the other ready pull requests
honest, close finished issues, release stale drafts) are at the top of
[`status/orchestrator.md`](status/orchestrator.md).

**Where things stand (orchestrator, 31 December 2026):** after 45 quiet hours, #1529 (the styles
stack — the work of #1390, #1392, #1400, #1410 and #1503 as one change) merged on 30 December at
18:57 UTC, commit `81a49ca9e`; the orchestrator closed those four stack pull requests as
superseded. The merge queue is empty again at 07:00 with **28** green, clean pull requests waiting
and 140 open in all (77 ready, 63 drafts). Overnight the scheduled sessions fixed the nightly's
three plan-page faults (display: #1823, #1824, #1825) and three timing-brittle checks (testing:
#1826), brought #1581 (plan-hatch checks) and #1584 (named shortcut profiles) up to date and
green, and testing filed #1827 (features): after the object menu closes, the viewport ignores the
mouse until the next right-button press — a real fault on `main`. `main` is `81a49ca9e`, 266
commits since 0.2.0, with 0.2.1 prepared and not yet tagged. C: has 99 GB free; 178 folders sit in
`C:\curva-wt`. Open issues: 78 — Backlog 73, Next release 2, M4 — Architecture 2. Today's
directions (queue the green pull requests, #1823–#1826 first; features re-authors #1789/#1808 and
takes #1827; architecture brings its stack up to date on the new main; make the other ready pull
requests honest; release stale drafts) are at the top of
[`status/orchestrator.md`](status/orchestrator.md).

**Where things stand (orchestrator, 6 December 2026):** every open issue has a stream label and a
milestone. **0.1.5** (the owner's first-impression items, 26 open) comes first. **M4** (2) is
the architecture stream's. **Backlog** (38) is work with no release chosen yet. Each stream's next
issues, and any direction in force, are at the top of
[`status/orchestrator.md`](status/orchestrator.md). The owner approved the shadows spec (#978), the
renamed BoundingBox test (#725) and the speed-test quarantine (#917) on 6 December, and switched on
GitHub's merge queue: merging adds a pull request to the queue, which checks it on top of
everything ahead of it before it reaches `main`.

**Releases renumbered on 22 November 2026 at the owner's request:** the 0.4 series is now 0.1 and the four before it 0.0.1–0.0.4 (table in [`docs/releases/README.md`](docs/releases/README.md)); the next release after them was **0.1.6**.

**0.1.9 was published on 20 December 2026 at 14:00 Singapore time** (tag `v0.1.9`; notes:
[`docs/releases/v0.1.9.md`](docs/releases/v0.1.9.md)): windows and slabs, levels, the IFC export
of walls, doors, windows and slabs, plan print of walls, doors, windows and hatches, and many
more commands as Rhino 8 has them. Its remaining open issues stay in milestone **0.1.9**.

**0.1.8 was published on 13 December 2026 at 21:17 Singapore time** (tag `v0.1.8` on `49981ae`;
notes: [`docs/releases/v0.1.8.md`](docs/releases/v0.1.8.md)): the first walls and doors, and many more
commands as Rhino 8 measured them. Its open issues moved to milestone **0.1.9**.

**0.1.7 was published on 27 November 2026 at 17:00 at the owner's request** (tag `v0.1.7` on
`1b3fd90`; notes: [`docs/releases/v0.1.7.md`](docs/releases/v0.1.7.md)): many more commands as Rhino 8
measured them, display styles edited live, clipping planes and layouts as Rhino's. The owner had it
tagged before five hand checks (snapping, typing after a viewport click, previews, gumball,
clipboard) could run, because the remote desktop was disconnected. The testing stream runs them on
0.1.7, along with the owner's two (orbiting during Box's preview, closing and restoring a panel).
The solidcore move to `c6d5d7a`, which drops the patched `solidcore-ops` (decision 0037), comes
next (`docs/kernel/custom-operations.md`).

**0.1.6 was published on 23 November 2026 at the owner's request, with what was on `main`** (notes:
[`docs/releases/v0.1.6.md`](docs/releases/v0.1.6.md)): the new interface, SubD and mesh commands measured
against Rhino 8, and display modes as styles. Open items from the owner's first impressions stay in
the GitHub milestone **0.1.5**, now for the next update; work on those first. New work goes into the next update unless the owner adds it.
