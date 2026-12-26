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

**Where things stand, 27 December 2026 (scheduled orchestrator):** **nothing has merged since
23 December 08:00 UTC** — `main` is still `2de01bc6` (#1562) and the merge queue is empty: four
days without a merge. **30 pull requests are CLEAN, all checks green and wait for a human to add
them to the queue** (cron runs cannot queue: direction 35): status pages #1571, #1568, #1575,
#1565, #1497 and the choices page #1564; the architecture styles stack #1392 → #1391 → #1400 →
#1503 → #1529 → #1530; columns, beams, walls #1567, #1560, #1485, #1480; kernel and app fixes
#1496, #1569, #1402, #1513, #1545, #1546, #1555, #1583; shared-list features #1320, #1574,
#1576, #1584; display #1492, #1573, #1578. The queue order is at the top of
[`status/orchestrator.md`](status/orchestrator.md). **New overnight:** display fixed **#1580**
(#1583: the live on-screen plan's paper hatches are read at 1:50 in the model, 140 mm rather
than 2.8 mm) and testing verified its new `plan-hatch` checks on that branch: 10 passed, 0
failed (#1581 stays draft until #1583 merges); features opened **#1584** (Shortcuts: named
profiles, Duplicate, Rename, #489); architecture brought five older pull requests (#1400, #1529,
#1530, #1485, #1480) up to date with `main`, all green again. **Waiting on the owner:** the
merge queue (recommended: an interactive orchestrator session today, and allow cron to queue);
#1453's choice A/B (recommend A); #936's mesh half (recommend yes); #1570 (recommend yes); the
walls and roofs spec choice pages (#1564); Rhino 8 in scheduled sessions. Backlog: 72 open
issues — 3 Next release (#1350, #1186, #1580), 2 M4 (#987, #916), 67 Backlog, all labelled.
`C:` has 63 GB free (down from 79 GB: five stream builds ran overnight).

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

**Where things stand (orchestrator, 25 December 2026):** **0.2.0** was published on 21 December
2026. On 23 December 64 pull requests merged; since then nothing has merged (main is still
`2de01bc6`, the queue is empty) and 28 green pull requests wait for an interactive session to
queue them. Overnight the streams updated their pages and brought green pull requests up to
date, and display filed one new question (#1453, on-screen Paper wall joints). The owner's
answers now cover: the walls spec (#1380) and roofs spec (#1415) in `docs/choices/` (#1564);
#1570 (three updated self-checks); #936's mesh half (four existing tests); and #1453 — all in
`status/orchestrator.md`, with the directions in force (45 to 47 new) and each stream's next
issues.

**Where things stood (orchestrator, 24 December 2026):** 64 pull requests merged on 23
December; 28 green pull requests waited for the queue; the walls spec (#1380) and roofs spec
(#1415) waited on the owner's answers, as did #1570.

**Where things stood (orchestrator, 6 December 2026):** every open issue has a stream label and a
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
