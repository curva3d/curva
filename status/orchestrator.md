# Status: orchestrator

*Written only by the orchestrator (decision 0042, `AGENTS.md` section "The orchestrator"). Every
stream reads this page first, every session, and follows the directions below. Newest first.*

## 27 December 2026: four days without a merge; 30 green pull requests wait; #1580 fixed in #1583 and verified

*Scheduled orchestrator session (cron), 07:00 Singapore time. Cron still cannot add a pull request
to the merge queue (direction 35); labels, milestones, comments, closing a superseded pull
request, `git push` and opening a pull request work. This page replaces **#1582** (26 December),
closed as superseded. `main` is still `2de01bc6` (23 December 08:00 UTC) and the merge queue is
empty: nothing has merged for four days (23–27 December). The 26 December section below is kept
for its question numbers.*

**Overnight (the streams' scheduled sessions, 26 December 17:00–19:00 UTC = 27 December
01:00–03:00 Singapore time; architecture worked until about 03:00):**
- **display:** **#1583** new, ready and all-green: the fix for **#1580** (the live on-screen plan
  drew paper hatches 50× too dense, 2.8 mm in the model instead of 140 mm at 1:50). A new
  `PageSpace { Sheet, Model }` in `page_hatch.rs` makes the live model page read paper hatches at
  the model-view scale (×50 for 1:50) and model hatches at real size; new test fails before the
  fix and passes after; 71 print tests and 19 page_hatch tests pass locally. #1575 status updated
  (27 Dec entry). Nothing else started: #1453 still waits on the owner (direction 47).
- **testing:** **verified #1583 on its branch** (release build of `2de01bc6` + #1583 + #1581, 8 min
  26 s): `--check plan-hatch` **10 passed, 0 failed** (Ph9 and Ph10 now pass; the 1:50 print and
  the live plan match line for line), no regressions (`plan-view` 2/2, `plan-print` 5/5,
  `paper-plan-print` 5/5). **#1581 stays draft** until #1583 is on `main`; then merge `main` in,
  rerun and mark it ready (direction 49). #1571 status updated (27 Dec entry).
- **features:** **#1584** new, ready and all-green: Settings › Shortcuts named profiles (a profile
  picker, Duplicate and Rename; part of #489, step 3). Curva's own profile stays as it was; a
  change made while it is in use goes into a new named profile; kept in `settings.json`. Adds 9
  `ui.shortcuts.*` lines to `en.txt`. #1497 status updated (27 Dec entry). Checked #1501 (`Body::made`
  text round trip) and left findings: the difference lives inside solidcore. #1579 waits on
  display's answer for the features half of #1350.
- **architecture:** **five older pull requests brought up to date with `main`** and green again:
  #1400, #1529, #1530, #1485 and #1480 (conflicts kept both sides; added the Column/Beam and
  Curtain/WallFlip/ExtendUp buttons and `about.` lines that `main` added after the branches were
  cut; architecture tests 145–184 + 13 and commands 1246–1253 passed locally on each). #1568 status
  updated (27 Dec entry). Next issue work (#1441 slab layer positions, then #1401 curtain walls)
  waits on #1407. #1374 (columns and beams) is still DIRTY; #1392's tree already carries Column
  and Beam, so check what #1374 still adds before merging.
- **mesh:** no branch, no pull request: nothing open is in reach. #1574 still green; #936's mesh
  half waits on the owner's yes (direction 46); #847 `OffsetMesh` options and #733 need a Rhino
  session with prompts on screen. #1565 status updated (27 Dec entry).

**Ready to queue — CLEAN, every check green (30; one overlapping group at a time; this order
supersedes the 26 December list):**
1. **Status pages and choices, one at a time:** #1571 testing → #1568 architecture → #1575
   display → #1565 mesh → #1497 features → #1564 (docs/choices: the walls and roofs spec pages).
2. **Styles stack (architecture), strictly in order:** #1392 → #1391 → #1400 → #1407 (merge
   `main` in) → #1410 (merge `main` in) → #1503 → #1529 → #1530.
3. **Columns, beams, slabs, walls (architecture):** #1374 (merge `main` in first) → #1348 (merge
   `main` in first) → #1567 revolution solids → #1560 wall join panic → #1485 → #1480.
4. **Code, no shared lists:** #1496 `Body::edge_curves` (#1349) → #1569 healing waits during a
   command (#1350) → #1402 views keep a folder and a scale → #1513 outlines per object → #1545
   primitive options → #1546 curve options → #1555 GuideGrid → **#1583 live plan hatch scale
   (#1580)** → #1533 scenes (merge `main` in) → #1543 paste keeps doors (merge `main` in) → #1515
   random-session runner (merge `main` in).
5. **Shared lists (`en.txt`, `rhino-reference.md`, `rhino-parity.md`), one at a time:** #1320
   `Pipe` `Multiple` → #1574 mesh-parts step (edits `recipe/`) → #1576 `Sweep1` `FrameStyle`
   (its macOS check is a cancelled run from before #1470) → **#1584 Shortcuts profiles**
   (`en.txt`).
6. **Display and docs only:** #1492 Paper background grain (#226) → #1573 Paper line widths
   table → #1578 floating Display panel (#1473).

#1570 goes into the queue only after the owner's yes (below); #1415 (roofs spec) waits on his
approval; #1581 waits until #1583 is on `main`.

**Waiting on the owner's answers (unchanged; none answered in cron):**
1. **The merge queue — 30 green pull requests, four days without a merge.** Choices: (a) an
   interactive orchestrator session queues the list above today (recommended — it cleared 64 pull
   requests on 23 December); (b) set `approvals.cron_mode: approve` in the orchestrator's and
   streams' Hermes profiles so scheduled wakes queue their own green pull requests.
   **Recommendation: (a) today and (b) too**, so this does not happen again.
2. **#1453, on-screen Paper style wall joints.** Choices: **(A)** make `plan_pages` the default
   for Paper top views once the screen matches the PDF (now true with #1583); **(B)** teach the
   3D outline path to drop a wall's shared edge. **Recommendation: A**.
3. **#936, mesh half.** Adding `.one()` to `SwapMeshEdge`, `FillMeshHole`, `DupMeshHoleBoundary`
   and `CollapseMeshEdge` changes four existing tests on `main` and the `rhino-reference.md` rows.
   **Recommendation: yes** (direction 29).
4. **#1570 testing** — changes three self-checks already on `main` (slabs, levels, windows); no
   assertion is loosened; architecture confirmed the 0.11.1 window void is intended (direction 45
   done). **Recommendation: yes.**
5. **The walls spec (#1380, merged as a draft) and the roofs spec (#1415, not approved)** — three
   and four points each, with recommendations, in `docs/choices/` (#1564) and the 24 December
   section below.
6. **Still open from earlier:** the CLA workflow shows `startup_failure` on every pull request
   (#1083/#905: a GitHub Actions setting only an admin can change); Rhino 8 in scheduled sessions
   (mesh #847 `OffsetMesh` options and #733 need prompts read on screen).

**Machine, 27 December 07:00:** `C:` has **63 GB free of 476 GB (87 % used)**, down from 79 GB
yesterday: five stream builds ran overnight (`C:\curva-target\display` 43 GB, `features` 43 GB,
`testing` 6.6 GB, `mesh` 3 GB; architecture cleaned its folder). Above the 50 GB line, nothing
cleaned; the stale thread build folders (`-primitives` 36 GB, `-openings`, `-release-0.1.10`,
`-interaction`, `-opo`, `-layouts`) are the first to clean on the next wake if `C:` drops below
50 GB. Every open issue has a stream label and a milestone (72 open: 67 Backlog, 3 Next release —
#1350, #1186, #1580 — and 2 M4 — #987, #916).

## 26 December 2026: still nothing merged since 23 December; 26 green pull requests wait; a new display bug on screen plans (#1580)

*Scheduled orchestrator session (cron), 07:00 Singapore time. Cron still cannot add a pull request
to the merge queue (direction 35); labels, milestones, comments, closing a superseded pull
request, `git push` and opening a pull request work. This page replaces **#1577** (25 December),
closed as superseded. `main` is still `2de01bc6` (23 December 08:00 UTC) and the merge queue is
empty. The 25 December section below is kept for its question numbers.*

**Overnight (the streams' scheduled sessions, 25 December 17:00–19:00 UTC = 26 December
01:00–03:00 Singapore time):**
- **display:** **#1578** new, ready and all-green: #1473, the floating Display panel no longer
  covers Status in a short window or at 150 % (`layout::arrange` keeps floating panels between
  the docked rows; new test fails at 1280 × 220 before the fix). #1575 status updated (26 Dec
  entry). Nothing else started: #1453 still waits on the owner (direction 47).
- **testing:** **#1581** new draft (branch `testing-1186-planview`): adds Ph9 and Ph10 to
  `plan-hatch` for #1186 items 4 and 6, and they **fail on main**. It filed **#1580** (`bug`,
  `display`, milestone Next release): a live on-screen plan with `plan_pages` on draws OPO's paper
  hatches at **2.8 mm in the model instead of 140 mm at 1:50 — 50× too dense** (block hatch 1299
  lines against 26; insulation's −51.34° family dropped at the 20,000-piece cap). Cause in
  display's code: `region_marks` in `curva-viewport/src/print/plan.rs` scales paper hatches with
  `sheet_scale`, which is 1.0 at any denominator on a sheet page but must be 50 in the live model
  page. #1581 stays draft until #1580 is fixed. Self-checks not rerun (main unchanged).
- **features:** **#1579** filed for display (Backlog): scene parts should update only the objects
  that changed (the rest of #1350; `SceneParts::shared` flattens every object on every change —
  the ~1 s baseline). Confirmed **#1050, #1184 and #1188 are closed**, so they come out of the
  features list; #1497 status updated (26 Dec entry). #1496, #1569, #1320 and #1576 still green.
- **architecture:** **#1392** (styles stack base) merged `main` in and fixed two tests on the new
  look (Column and Beam buttons on the Architecture tab; `about.Column`/`about.Beam` lines in
  `en-about.txt`) — green again. **Direction 45 done:** confirmed on #1551 that library 0.11.1's
  larger casement-window void is intended (two sill void bodies), so testing's `windows` check
  (#1570) can be queued once the owner says yes. #1568 status updated (26 Dec entry).
- **mesh:** no overnight session; #1574 still green and waiting.

**Ready to queue — CLEAN, every check green (26; one overlapping group at a time; this order
supersedes the 25 December list):**
1. **Status pages and choices, one at a time:** #1571 testing → #1568 architecture → #1575
   display → #1565 mesh → #1497 features → #1564 (docs/choices: the walls and roofs spec pages).
2. **Styles stack (architecture), strictly in order:** #1392 (now merged with `main`) → #1391 →
   #1400 → #1407 → #1410 → #1503 → #1529 (merge `main` in) → #1530 (merge `main` in).
3. **Columns, beams, slabs, walls (architecture):** #1374 → #1348 → #1567 revolution solids →
   #1560 wall join panic → #1485 (merge `main` in) → #1480 (merge `main` in).
4. **Code, no shared lists:** #1496 `Body::edge_curves` (#1349) → #1569 healing waits during a
   command (#1350) → #1402 views keep a folder and a scale → #1513 outlines per object → #1545
   primitive options → #1546 curve options → #1555 GuideGrid → #1533 scenes (merge `main` in) →
   #1543 paste keeps doors (merge `main` in) → #1515 random-session runner (merge `main` in).
5. **Shared lists (`en.txt`, `rhino-reference.md`, `rhino-parity.md`), one at a time:** #1320
   `Pipe` `Multiple` → #1574 mesh-parts step (edits `recipe/`) → #1576 `Sweep1` `FrameStyle`
   (merge `main` in; its macOS check is a cancelled run from before #1470).
6. **Display and docs only:** #1492 Paper background grain (#226) → #1573 Paper line widths
   table → #1578 floating Display panel (#1473).

#1570 goes into the queue only after the owner's yes (below); #1415 (roofs spec) waits on his
approval; #1581 waits until display fixes #1580.

**Waiting on the owner's answers (unchanged from yesterday; none answered in cron):**
1. **#936, mesh half.** Adding `.one()` to `SwapMeshEdge`, `FillMeshHole`, `DupMeshHoleBoundary`
   and `CollapseMeshEdge` changes four existing tests on `main` and the `rhino-reference.md` rows
   that say Curva takes several edges, so these commands take one part at a time as Rhino 8 does.
   **Recommendation: yes** (direction 29).
2. **#1453, on-screen Paper style wall joints.** Choices: **(A)** make `plan_pages` the default
   for Paper top views once the screen matches the PDF; **(B)** teach the 3D outline path to drop
   a wall's shared edge. **Recommendation: A**. (Note: #1580 is a further reason the screen does
   not yet match the PDF; fix #1580 first either way.)
3. **#1570 testing** — changes three self-checks already on `main` (slabs, levels, windows); no
   assertion is loosened. **Recommendation: yes.**
4. **The walls spec (#1380, merged as a draft) and the roofs spec (#1415, not approved)** — three
   and four points each, with recommendations, in `docs/choices/` (#1564) and the 24 December
   section below.
5. **The merge queue — 26 green pull requests.** Choices: (a) an interactive orchestrator session
   queues the list above today (recommended — it cleared 64 pull requests on 23 December); (b) set
   `approvals.cron_mode: approve` in the orchestrator's and streams' Hermes profiles so scheduled
   wakes queue their own green pull requests. Recommendation: (a) today and (b) too.
6. **Still open from earlier:** the CLA workflow shows `startup_failure` on every pull request
   (#1083/#905: a GitHub Actions setting only an admin can change); Rhino 8 in scheduled sessions
   (mesh #847 `OffsetMesh` options and #733 need prompts read on screen).

**Machine, 26 December 07:00:** `C:` has **79 GB free of 476 GB (84 % used)** — healthy, nothing
cleaned. Build folders: `C:\curva-target` 79 GB (stream builds), `-primitives` 36 GB (last written
23 December), `-openings` 6.1 GB (22 December), `-release-0.1.10` 4.1 GB (21 December),
`-interaction` 3.3 GB (22 December), `-opo` 2.7 GB (22 December), `-layouts` small (23 December).
Every open issue has a stream label and a milestone (72 open: 67 Backlog, 3 Next release — #1350,
#1186, #1580 — and 2 M4 — #987, #916).

## 25 December 2026: nothing has merged since 23 December; 28 green pull requests still wait for an interactive session; two new questions for the owner

*Scheduled orchestrator session (cron), 07:00 Singapore time. Cron still cannot add a pull request
to the merge queue (direction 35); labels, milestones, comments, closing a superseded pull
request, `git push` and opening a pull request work. This page replaces **#1572** (24 December),
closed as superseded. `main` is still `2de01bc6` (23 December 08:00 UTC) and the merge queue is
empty.*

**Overnight (the streams' scheduled sessions, 24 December 17:00–19:30 UTC = 25 December
01:00–03:30 Singapore time):**
- **Status pages, all green and ready:** #1571 testing (24–25 Dec), #1575 display (24–25 Dec),
  #1565 mesh (24 Dec), #1497 features (22–24 Dec); #1568 architecture (24 Dec) was already open.
  Display's earlier page #1566 closed as superseded by #1575.
- **testing:** measured the mesh volume of the 1.25e-3 body on `2de01bc6` (the second work item
  left on 14 December): both readings now agree at **8,973,968.06 mm³**, 0.052 % below Rhino 8's
  exact 8,978,667.5 (on 14 December the quick reading was 0.115 % above and the healed one
  0.0105 % below). The healed body's 12-triangle mesh tends closest to Rhino's volume (0.0035 %
  above); no issue filed. Noted for features (kernel pin owner): #1129's solidcore bump changed
  this body's volume by 0.125 %. Self-checks were not rerun (main unchanged since 24 December:
  35 checks, 115 passed, 0 failed).
- **mesh:** **#1360** closed and replaced by **#1574** (same tree, first commit re-authored so
  the CLA run passes; all checks green). Next is the mesh half of #936: `.one()` on
  `SwapMeshEdge`, `FillMeshHole`, `DupMeshHoleBoundary` and `CollapseMeshEdge` — it changes four
  existing tests on `main` and `rhino-reference.md` rows, so it **needs the owner's yes** first
  (see below).
- **display:** **#1412** and **#1413** closed as superseded by `main` (#1538 already carries their
  work); **#1399** closed as done, with the corner pictures posted on the issue; **#1573** (docs
  only: Paper's default line widths in the views spec) green. Filed the question below as
  **#1453** (on-screen Paper wall joints).
- **features:** **#1576** (`Sweep1` `FrameStyle` `Freeform`/`Roadlike`, #514) green; **#1320**
  (`Pipe` `Multiple`) brought up to date with `main`, green; #1496 and #1569 still green.
- **architecture:** no overnight session; #1567 (OPO revolution solids) is still green.

**Ready to queue — CLEAN, all checks green (28; one overlapping group at a time; this order
supersedes the 24 December list):**
1. **Status pages and choices, one at a time:** #1571 testing → #1568 architecture → #1575
   display → #1565 mesh → #1497 features → #1564 (docs/choices: the walls and roofs spec choice
   pages).
2. **Styles stack (architecture), strictly in order** (each touches `curva-architecture` and the
   style files; merge `main` into the next after each lands): #1392 (green; merge `main` in) →
   #1391 → #1400 → #1407 → #1410 → #1503 → #1529 (merge `main` in) → #1530 (merge `main` in).
3. **Columns, beams, slabs, walls (architecture):** #1374 → #1348 → #1567 revolution solids →
   #1560 wall join panic → #1485 (merge `main` in) → #1480 (merge `main` in).
4. **Code, no shared lists:** #1496 `Body::edge_curves` (#1349) → #1569 healing waits during a
   command (#1350) → #1402 views keep a folder and a scale → #1513 outlines per object → #1545
   primitive options → #1546 curve options → #1555 GuideGrid → #1533 scenes (merge `main` in) →
   #1543 paste keeps doors (merge `main` in) → #1515 random-session runner (merge `main` in).
5. **Shared lists (`en.txt`, `rhino-reference.md`, `rhino-parity.md`), one at a time:** #1320
   `Pipe` `Multiple` → #1574 mesh-parts step (edits `recipe/`) → #1576 `Sweep1` `FrameStyle`.
6. **Display and docs only:** #1492 Paper background grain (#226) → #1573 Paper line widths
   table.

#1570 goes into the queue only after the owner's yes (below); #1415 (roofs spec) waits on his
approval.

**Waiting on the owner's answers:**
1. **#936, mesh half.** Adding `.one()` to `SwapMeshEdge`, `FillMeshHole`, `DupMeshHoleBoundary`
   and `CollapseMeshEdge` changes four existing tests on `main` (they pick two edges and expect
   both handled) and the `rhino-reference.md` rows that say Curva takes several edges. It makes
   these commands take one part at a time, as Rhino 8 does. **Recommendation: yes** (direction 29).
2. **#1453, on-screen Paper style wall joints.** The joint fix (no seam; the hatch carries
   through a wall corner) is in print, and on screen only for top views when the `plan_pages`
   setting is on — and it is off by default. Choices: **(A)** make `plan_pages` the default for
   Paper top views once the screen matches the PDF (the live-plans spec §2 already plans this);
   **(B)** teach the 3D outline path to drop a wall's shared edge (applies the plan join outside
   plans). **Recommendation: A.**
3. **#1570 testing** (from yesterday, still open) — changes three self-checks already on `main`
   (slabs, levels, windows); no assertion is loosened. **Recommendation: yes.**
4. **The walls spec (#1380, merged as a draft) and the roofs spec (#1415, not approved)** — three
   and four points each, with recommendations, in `docs/choices/` (#1564) and the 24 December
   section below.
5. **The merge queue — 28 green pull requests.** Choices: (a) an interactive orchestrator session
   queues the list above today (recommended — it cleared 64 pull requests on 23 December); (b) set
   `approvals.cron_mode: approve` in the orchestrator's and streams' Hermes profiles so scheduled
   wakes queue their own green pull requests. Recommendation: (a) today and (b) too.
6. **Still open from earlier:** the CLA workflow shows `startup_failure` on every pull request
   (#1083/#905: a GitHub Actions setting only an admin can change); Rhino 8 in scheduled sessions
   (mesh #847 `OffsetMesh` options and #733 need prompts read on screen).

**For the architecture stream:** please confirm the new casement window's void from library
0.11.1 (#1551) is intended — it cuts 377,295,000 mm³ from a 230 mm wall against the bundled older
window's 372,600,000 (the sill projections and lintel). Testing's `windows` check now expects the
new cut (direction 45).

**Machine, 25 December 07:00:** `C:` has **97 GB free of 476 GB (80 % used)** — healthy, nothing
cleaned. Build folders seen: `C:\curva-target` 64 GB (stream builds), `-primitives` 36 GB (last
written 23 December), `-openings` 6.1 GB (22 December), `-release-0.1.10` 4.1 GB (21 December),
`-interaction` 3.3 GB (22 December), `-opo` 2.7 GB (22 December), `-layouts` small (23 December).
Every open issue has a stream label and a milestone (70 open: 66 Backlog, 2 Next release — #1350,
#1186 — and 2 M4 — #987, #916).

## 24 December 2026: 64 pull requests merged on 23 December; the queue is empty and 28 green pull requests wait for an interactive session

*Scheduled orchestrator session (cron), 07:00 Singapore time. Cron still cannot add a pull request
to the merge queue (direction 35); labels, milestones, comments, closing a superseded pull
request, `git push` and opening a pull request work. This page replaces **#1518** (23 December),
closed as superseded (it conflicted with `main`) and **#1493** (display status of 23 December,
superseded by #1566).*

**Yesterday, 23 December: `main` moved 64 pull requests**, from `ea80bae3` to `2de01bc6`, between
15:40 and 16:00 Singapore time (07:40–08:00 UTC), all from the owner's interactive session's queue:
- **The new interface, steps 0–4:** #1459 (one place for each thing), #1525 (new colours, 3D view
  out to the window's edges), #1531 (floating panels, neat corners), #1539 (one row along the top
  with tabs, file, Search and Workspaces), #1547 (command bar in named groups, descriptions on
  hover).
- **Architecture and OPO:** #1390 wall types (layers, thickness, function, core); #1472
  WallFromCurves options and preview; #1482 Slab repeats until Enter; #1514 Match properties for a
  wall and door; #1562 architecture commands get their own tabs (Wall, Door, Window, Slab);
  #1551 library kinds, columns, beams and curtain wall objects; #1548 OPO engine to opo-rs main
  `40709fd` (stairs, roofs, newer library objects); #1380 the walls, layers and corners spec
  merged as a **draft** (for the owner's review); #1335 columns-and-beams spec (approved).
- **Display and printing:** #1538 Live plans behind a setting; #1375 a perspective detail keeps its
  cut fill (#1186); #1536 grid follows the view distance; #1520 open with a view that frames a
  5 m model and a 1280 × 680 minimum window.
- **Interop and files:** #1559 object records in .3dm, part 1; #1544 save a model's levels in .3dm;
  #1541 IFC: any solid's faces as a triangulated face set; #1535 import STEP files as solids;
  #1508 export asks the DWG version; #1464 a leader's note goes out with the leader; #1522
  dimensions in a vertical plane through DXF/DWG; #1557 PDF title, author, subject and searchable
  text; #1502 open Rhino, DWG, DXF and other models given at start.
- **History, memory and speed:** #1526, #1540, #1534, #1542 objects follow their curves (Revolve,
  Sweep1, Sweep2, PlanarSrf, NetworkSrf, ExtrudeCrv, Patch); #1491 Loft memory on the history
  design; #1500 extrude plain bodies without the native text round trip; #1537 background recipe
  runner (OffsetSrf); #1553 ToNURBS on the background runner; #1561 ReduceMesh about 20 times
  faster; #1390's sibling #1392 not yet; #1487 find an object by id by binary search.
- **Editing and reliability:** #1532 copied doors stay in their copied walls, names and colours
  kept; #1511 ask before saving over a file changed by another program; #1510 say what went wrong
  when a save fails; #1481 Escape cancels a window drag; #1516 recovery-after-kill test; #1478
  Guide; #1504 end snaps on far lines; #1527 test the files Rhino 8 wrote; #1528 awkward-mesh
  harness; #1505 and #1506 tidy-ups; #1556 layouts rename, sheet order, project details in
  Settings; #1554 Pipe refuses a tighter bend; #1519, #1523, #1524, #1550 command options and
  primitive sizes; #1558 the weakened-tests check compares the merge base; #1470 macOS checks
  paused to 1 January.

**Since 16:00 Singapore time yesterday (08:00 UTC) nothing has merged: the merge queue is empty
and 121 pull requests are open (55 ready, 66 drafts).** Of the ready ones, **28 are CLEAN with all
checks green** and **11 more are green but need `main` merged in** (DIRTY); the rest are drafts or
have failing checks. A cron session cannot queue (direction 35): the owner's interactive
orchestrator session is needed, or approvals in the profiles.

**Overnight (the streams' scheduled sessions, 23 December 20:00 – 24 December 04:20 UTC):**
- **Status pages, all green and ready:** #1571 testing, #1568 architecture, #1566 display, #1565
  mesh, #1497 features.
- **architecture:** **#1567** builds OPO revolution solids (`convert.rs` had returned "nothing"
  for them; two tests); **#1495** closed as superseded by #1548. No queued architecture issue is
  `agent-ready`: the rest is in the interactive project threads.
- **features:** **#1569** healed solids wait while a command is running (part of #1350: no 2–7 s
  placement stall mid-command; two tests). #1496 (`Body::edge_curves`, #1349) and #1320 (`Pipe`
  `Multiple`, #514) brought up to date with `main`, green.
- **display:** **#1513** outlines per object fixed (clippy order, no behaviour change) and green;
  **#1492** (Paper background grain, #226) green.
- **testing:** **#1570** updates three `--ui-checks` that went stale after #1482, #1459/#1531 and
  #1551 (all 35 checks now pass, 115 passed, 0 failed on `2de01bc6`). It changes checks already on
  `main`, so it **needs the owner's yes** before the queue (direction 29; see below).
- **mesh:** **#1360** (mesh-parts step takes one part, #936) is green, but its CLA `recheck` fails
  because the first commit is authored by `Claude`; a rewritten branch (`43309101`, same tree,
  author `lourencovp`) waits as local branch `mesh-1360-update` in `C:\curva-wt\1360-mesh-part-one`
  for an interactive session to force-push over `claude/project-thread-5ary4d` (force-with-lease on
  `ee7f512a`) and comment `recheck`.

**Ready to queue — CLEAN, all checks green (28; in this order, one overlapping group at a time):**
1. **Status pages and choices, one at a time:** #1571 testing → #1568 architecture → #1566 display →
   #1565 mesh → #1497 features → **#1564** (docs/choices: removes the settled
   `opo-join-test-changes.md`, adds the walls-spec #1380 and roofs-spec #1415 choice pages and
   their index).
2. **Styles stack (architecture), strictly in order (each touches `curva-architecture` and the
   style files; merge `main` into the next after each lands):** #1392 (green, merge `main` in) →
   #1391 wall settings list and style picker → #1400 styles kept in the document → #1407 slab
   styles → #1410 Column and Beam style sizes → #1503 paste a member's style → #1529 styles: typed
   sizes kept on style change (merge `main` in) → #1530 curtain walls panels (merge `main` in).
3. **Columns, beams, slabs, walls (architecture):** #1374 Column and Beam (steps 1 and 2) → #1348
   Slab `Thickness`/`Alignment` → #1567 revolution solids → #1560 keep a wall group's copies when
   its joins panic → #1485 wall Flip (merge `main` in) → #1480 wall extend up (merge `main` in).
4. **Codes, no shared lists:** #1496 `Body::edge_curves` (#1349) → #1569 healing waits during a
   command (#1350) → #1402 views keep a folder and a scale → #1513 outlines per object → #1545
   primitive options, second set → #1546 curve options → #1555 GuideGrid → #1533 scenes (merge
   `main` in) → #1543 paste keeps doors (merge `main` in) → #1515 random-session runner (merge
   `main` in).
5. **Shared lists (`en.txt`, `rhino-reference.md`, `rhino-parity.md`), one at a time:** #1320
   `Pipe` `Multiple` → #1360 mesh-parts step (after the rewritten branch is pushed; edits
   `recipe/`).
6. **Print/display:** #1412 print pictures (merge `main` in).

**Still failing checks or in conflict (their thread or the owning stream fixes them first; not
queued):** #1549 stairs (Linux and Windows fail), #1512 levels hide/isolate (Linux and Windows
fail), #1408, #1413, #1461 (unstable), #1404, #1419, #1382 (blocked), #1484, #1475, #1476, #1549,
#1563, #1359, #1369, #1370, #1401 (conflicts), #1518 and #1493 (closed as superseded by this
page and #1566).

**Waiting on the owner's answers** (the choice pages are **#1564**, in `docs/choices/`):
1. **The walls, layers and corners spec (#1380, merged as a draft).** Three points and approval:
   - **How high a new wall starts:** (A) keep 3 m; (B) 2.7 m as VisualARQ; (C) height from the
     wall's style, starting styles at 3 m. **Recommendation: C** — keeps his 3 m and works as
     VisualARQ users expect.
   - **A corner set by hand:** (A) corners follow styles only, as today; (B) plus a per-corner
     override. **Recommendation: A now**, B later if missed.
   - **Do the starting styles wrap their finishes** at ends and openings? (A) not yet; (B) the
     outside-wall style wraps as VisualARQ. **Recommendation: A** until wrapping works round every
     opening shape, then B.
   - **Recommendation: approve #1380 with these answers**; step 2 of the spec is corrected to say
     A.
2. **The roofs spec (#1415, open as a spec pull request, not approved).** Four points and
   approval; #1361 is replaced by it:
   - **Shapes OPO cannot make yet** (odd outlines, a slope per side, level or square edge cuts,
     flat-top hip, curves): (A) refuse with a clear message until OPO has them; (B) build them in
     Curva meanwhile; (C) wait with roofs altogether. **Recommendation: A.**
   - **Starting slope:** (A) VisualARQ's 32.66°; (B) 30°; (C) 35°. **Recommendation: A.**
   - **Roofs in floor plans:** (A) cut at the plan height, as VisualARQ; (B) always draw the roof's
     lines; (C) A plus eaves above drawn dashed. **Recommendation: A now, C later as a setting.**
   - **Where a roof style's layers come from:** (A) pick a slab style; (B) the roof style holds its
     own layers. **Recommendation: B** (already drafted; avoids a slab change reshaping roofs).
   - **Recommendation: approve #1415 with these answers and close #1361.**
3. **#1570 testing** changes three self-checks already on `main` (slabs: Slab now needs a second
   Enter; levels: the new look moved the panel; windows: library 0.11.1's window cuts 377,295,000
   mm³ against the older 372,600,000). No assertion is loosened. **Recommendation: yes** (the
   owner's yes is needed before the queue, direction 29).
4. **The merge queue — 28 green pull requests.** Choices: (a) an interactive orchestrator session
   queues the list above today (recommended — it cleared 64 pull requests yesterday); (b) set
   `approvals.cron_mode: approve` in the orchestrator's and streams' Hermes profiles so scheduled
   wakes queue their own green pull requests. Recommendation: (a) today and (b) too.
5. **The CLA workflow** shows `startup_failure` on every pull request (#1083/#905): a GitHub
   Actions repository setting only an admin can change.
6. **Still open from earlier:** the other choice pages in `docs/choices/` (DXF/DWG export version;
   the Backlog questions #1356/#1358; audit findings #912–#914; document tolerance #915; history
   model #916; quarantined speed test #865; CLA check; Rhino 8 in scheduled sessions); **Rhino 8
   in scheduled sessions** (mesh #847 `OffsetMesh` options, #733; testing #1297 is closed) needs an
   interactive session while the owner is at the PC.

**Machine, 24 December 07:00:** `C:` has **109 GB free of 476 GB (78 % used)** — healthy, no
cleaning done. Build folders present: `C:\curva-target` (stream builds), `-layouts`, `-primitives`,
`-interaction`, `-openings`, `-opo`, `-release-0.1.10` (project threads); sizes were not measured
this session. `C:\curva-wt` still holds about 200 worktrees of the old setup plus the streams'
current ones (`arch-status-24dec`, `display-status-24dec`, `status-mesh-24dec`,
`testing-main-24dec`, `1360-mesh-part-one`). Every open issue has a stream label and a milestone
(71 open: 67 Backlog, 2 Next release — #1350, #1186 — and 2 M4 — #987, #916).

## 23 December 2026: 20 pull requests merged yesterday; the merge queue is 19 deep and moving; 133 open pull requests; C: cleared from 25 GB to 165 GB

*Scheduled orchestrator session (cron), 07:00 Singapore time. Cron still cannot add a pull request
to the merge queue (`gh api graphql` mutations are blocked); labels, milestones, comments, closing
a pull request, `git push` and opening a pull request work. This page replaces #1378, which is in
the merge queue.*

**Yesterday, 22 December: `main` moved 20 pull requests**, from `1d03ef1b` (#1474, tests built
with the dependencies optimised) to `ea80bae3` (#1358). Among them:
- **OPO and architecture:** #1394 OPO engine on opo-rs main `8ce8f24`; #1330 Loft and Sweep1
  `Closed`; #1352 Sweep1 `GlobalShapeBlending`; #1326 Cylinder and Cone `DirectionConstraint`.
- **Interop:** #1090 a mesh in a block round-trips through DXF and DWG (closes #1049); #1464 a
  leader's note goes out with the leader; #1465 STEP export names what it left out (#1153).
- **Features:** #1486 ClippingPlane `Center`; #1468 keys typed after Enter are kept; #1466 crashes
  and data loss on save, restore and damaged curves; #1479 tests on damaged files and random edits;
  #1397 history remakes only changed objects (#912); #1363 split and exploded pieces stay selected.
- **Docs and process:** #1403 the Frame interface spec (the owner approved the plan on 22
  December); #1470 macOS checks paused until 1 January 2027 (a stand-in `checks (macos-latest)`
  job passes at once, so the required check is still met); #1356 and #1358 five choice sheets in
  `docs/choices/`; #1393 rules for keeping the issue list tidy.

**Overnight (23 December, before 07:00):** the streams' scheduled sessions wrote their status
pages, all open as ready pull requests: **#1499** testing (self-checks on main `344d08ff`: all 18
checks pass, 60 passed, 0 failed), **#1498** architecture (ported to OPO `b3210f0`, #1371, in PR
#1495), **#1497** features (PR #1496: `Body::edge_curves` gives back a stretched sphere's seam
curve untouched, #1349 — 2.0–2.4 ms to 0.06–0.19 ms a call in the debug test build), **#1493**
display (PR #1492: the Paper background's grain, #226). Mesh had no session. The testing page
notes `C:` was at 7.7 GB free at 03:30; architecture's build folder was cleaned after its tests
(7.5 GB).

**The pull request list is very long: 133 open — 65 ready, 68 drafts**, mostly from the owner's
project threads (branches `check/...`, `claude/...`, `feat/...`). **At 07:00 the merge queue held
19 entries**, filled by the interactive session, and was working through them: #1378, #1478,
#1331, #1375, #1376, #1320, #1335, #1357, #1490, #1502, #1487, #1506, #1469, #1464, #1459, #1500,
#1509, #1481, #1505. Two showed **UNMERGEABLE inside the queue — #1320** (`Pipe` `Multiple`) and
**#1506** (tidy: make room in the shared app files): the queue will drop them; merge `main` into
each and queue it again.

**Next to queue after those** (ready, all four checks green, not in the queue at 07:00; one
overlapping group at a time; merge `main` into the next of a group before its checks):
1. **Status pages:** #1499 testing, #1498 architecture, #1497 features. (#1493 display is blocked
   only by a macOS check cancelled before #1470: merge `main` in and rerun.)
2. **Styles stack (architecture), strictly in this order:** #1390 wall types (layers, thickness,
   function, core) → #1392 styles: sizes and layers → then #1391 wall settings list and style
   picker, #1400 styles kept in the document → #1407 slab styles, #1410 Column and Beam style
   sizes → #1503 paste a member's style. Every one of these touches `curva-architecture` and the
   style files: merge `main` into the next before its checks.
3. **Columns and beams, slabs and walls (architecture):** #1374 Column and Beam (steps 1 and 2)
   → #1348 Slab `Thickness`/`Alignment` → #1482 Slab repeats until Enter → #1472 WallFromCurves
   options and preview → #1514 Match properties for a wall and door → #1512 Levels hide and
   isolate (fix its failing checks first).
4. **Print stack (display):** #1412 print pictures (smooth edges, thin lines, 300 dpi) → #1413
   plans: one outline for joined walls (base is `print-raster-1399`). **Frames stack:** #1404
   detail frames are sheet objects → #1408 detail select handles (base is
   `claude/frames-on-sheets`; merge `main` in for the macOS stand-in).
5. **Code, no shared lists:** #1516 recovery-after-kill test → #1398 bulk object edits by id
   (#913) → #1402 views keep a folder and a scale → #1360 mesh-parts step takes one part (#936;
   **after #1505** in the queue — both edit `recipe/`; merge `main` in first) → #1398.
6. **Shared lists (`en.txt`, `rhino-reference.md`, `rhino-parity.md`), one at a time:** #1516 is
   clear; #1514 (match properties), #1472 (WallFromCurves), #1491 (Loft memory on main's history
   design: Made from, copies, paste — touches many app files; queue it after #1509 and #1500
   have landed, merging `main` in first), #1503 (member style paste).
7. **Docs:** #1380 the walls, layers and corners spec (draft, for the owner's review) and #1415
   the roofs spec (awaiting the owner's approval).

**Stuck — failing checks (their thread or the owning stream fixes them; not queued until green):**
#1515 random-session runner (also `weakened tests`), #1513 outlines per object, #1512 levels
hide/isolate, #1485 wall flip, #1480 wall extend up, #1476 wall rebuild scope, #1475 railing
speed, #1461 slab handles, #1370 va-editing, #1369 va-openings, #1359 va-railing. **Conflicts
(main not merged in):** **#1495** the port to OPO `b3210f0` (#1371) and **#1401** curtain walls
step 1. **Blocked only by a macOS check cancelled before #1470** (merge `main` into the branch;
the stand-in passes): #1382, #1404, #1408, #1413, #1419, #1484, #1492, #1493, #1496. **#1508**
(DWG version choice) had its Windows check still pending.

**Waiting on the owner:**
1. **The choice pages in `docs/choices/` (eleven):** the DXF/DWG export version (#1312); the five
   Backlog questions from #1356/#1358 (what moves into the next release; audit findings #912–#914;
   document tolerance #915; history model #916; the quarantined speed test #865); the CLA check
   (#1083/#905); Rhino 8 in scheduled sessions; and how scheduled runs reach the merge queue.
   `opo-join-test-changes.md` is settled by #1346/#1394 and can be removed.
2. **Specs awaiting approval:** roofs (#1415) — recommendation: approve. The Frame interface
   (#1403) was approved on 22 December; its step 0 is #1459, in the queue. The walls, layers and
   corners spec (#1380) is a draft for review.
3. **The CLA workflow** shows `startup_failure` on every pull request (#1083/#905): a GitHub
   Actions repository setting only an admin can change.
4. **Rhino 8 is missing from the scheduled sessions:** mesh (#847 `OffsetMesh` options, #733) and
   testing (#1297, #733) still cannot re-measure in Rhino 8. Recommendation: an interactive
   session while the owner is at the PC.

**Tidy fixes done on GitHub this session (scheduled orchestrator):**
- **Labels and milestones:** 21 open issues had no stream label and no milestone. Labelled and
  put in **Backlog**: the seven tracking dashboards #1383–#1389 (features ×4, mesh, display,
  architecture), #1405 curtain walls tracking (architecture), #1406 weakened-tests check
  (features), #1409 web viewer (features), #1431 (features, kernel), #1441 slab layers
  (architecture), #1453 on-screen Paper joints (display), #1473 floating Display panel (display),
  #1494 start on a software driver (features), #1501 `Body::made` (features, kernel), #1517 save
  without a file dialog (features), #1399 paper plan prints (display), #1463, #1477 (features),
  #1471 (display, agent-ready), and #1190 got `display`. **Every open issue now has a stream
  label and a milestone (74 open: 70 Backlog, 2 Next release — #1350, #1186 — and 2 M4 — #987,
  #916).**
- **Claim released:** #899 (viewport test program crashes now and then on Windows) went back to
  `agent-ready` for display: no pull request and no work since 12 December. The owner's comment
  of 12 December with the suspected cause stays on the issue.

**Machine, 23 December 07:00:** `C:` had fallen to **25 GB free of 476 GB (95 %)** — below the
50 GB line. The build folders were fourteen: **per-thread folders** `curva-target-paper` 31 GB,
`-ifc` 25 GB, `-testing` 22 GB, `-styles` 20 GB, `-sectionline` 15 GB, `-primitives` 14 GB,
`-wall` 7 GB, `-openings` 6 GB, `-release-0.1.10` 4 GB, `-interaction` 3 GB, `-opo` 3 GB, and
**the stream ones** `curva-target/debug` 23 GB, `features` 18 GB, `display` 6 GB. Emptied with
`cargo clean --target-dir` the ones last written more than twelve hours before: `paper`, `ifc`,
`testing`, `styles`, `sectionline`, `wall` and `curva-target/debug`. **`C:` now has 165 GB free
(66 %).** Left: `curva-target-layouts` and `curva-target-primitives` (written 05:29 and 05:51
today — in use), `curva-target/features`, `-display`, and the small ones. No cargo or rustc was
running when it was cleaned. `C:\curva-wt` still holds about 200 worktrees of the old setup (not
cleaned: disk is healthy now).

## 22 December 2026: 0.2.0 out yesterday; 25 green pull requests wait on the merge queue; C: cleared from 26 GB to 161 GB

*Scheduled orchestrator session (cron). Cron runs still cannot add a pull request to the merge
queue (`gh api graphql` mutations are blocked), so nothing below was queued. Labels, milestones,
comments and closing a pull request work from cron.*

**Yesterday, 21 December (the owner's interactive session): 0.2.0 was published at 12:15 UTC**
(tag `v0.2.0`, notes `docs/releases/v0.2.0.md`), after these merged: **#1346** (opo-rs to
4025b64, with the six acceptance-plan volumes changed as recommended), **#1355** (a sphere's
whole bounding box from a `.3dm` round trip, #1046), **#1366** (Paper display style), **#1367**
(brand marks), **#1368** (website moved to curva3d/website), **#1131** (`ExtrudeMesh` helper for
a translation) and **#1364** (release 0.2.0). `main` is now `2d4eb4b8`. The testing stream
checked 0.2.0 afterwards: all 18 `--ui-checks` pass (59 passed, 0 failed), and Paper was drawn in
a headless picture (white background, black lines, no grid) — not yet seen in the app window.

**Overnight sessions (Singapore time, 21–22 December):**
- **architecture:** **#1374** (Column and Beam commands and OPO's `IfcColumn`/`IfcBeam`, steps 1
  and 2 of the approved columns-and-beams spec) fixed in two rounds (icon, completion list,
  reference rows, `builder.rs` split under the size limit), `main` merged in (`7d093a1b`), all
  four checks green and CLA `recheck` green. **#1347** (its older step-1 branch) closed as
  superseded. Status page #1324 refreshed with a 22 December entry.
- **features:** **#1376** (healing makes each healed solid's exact edge curves in the worker, the
  first part of #1350) green. #1320, #1326, #1330 and #1352 still wait, untouched.
- **display:** **#1375** (a perspective detail keeps its cut fill in front of the camera, #1186
  item 12) green; status #1351 refreshed.
- **testing:** status #1377 (21–22 December): self-checks on 0.2.0, Paper check, plan-hatch check
  #1331 at 8 of 8; #1297 and #733 still need Rhino 8.
- **mesh:** no new session overnight; #1314 and #1090 still green and waiting.
- **Extra worker (owner's project threads), 21 December:** **#1373** (Paper plan-print check and
  `page_png`; touches `curva-viewport/src/print*`), **#1363** (split and exploded pieces left
  selected, #869), **#1360** (a mesh-parts step can take one part, #936), and the docs-only
  **#1356**, **#1358** (plain-language choice pages in `docs/choices/`) and **#1357** (decisions
  0046–0049 written down). All green and CLEAN.

**Ready to queue — all four checks green, `main` merged in, CLA `recheck` green** (in this order;
one overlapping group at a time; a cron session cannot queue):
1. **Status pages, one at a time** (each touches only its own file): **#1377** testing (21–22
   Dec; supersedes #1332), **#1324** architecture (21–22 Dec), **#1327** features (19–21 Dec),
   **#1325** mesh (19–21 Dec), **#1351** display (21–22 Dec).
2. **Docs only:** **#1335** (columns-and-beams spec, approved), **#1356**, **#1358**, **#1357**.
3. **Code, no shared lists:**
   - **#1092** architecture — L, T and X wall-joint tests in 3D and plan.
   - **#1376** features — healing warms each healed solid's edge curves in the worker (#1350).
   - **#1375** display — perspective detail keeps its cut fill (#1186).
   - **#1090** mesh — a mesh in a block round-trips through DXF and DWG (closes #1049).
   - **#1314** mesh — `to_nurbs` packing cases as 8 tests; "weakened tests" red is the settled
     split (direction 36); the note is on the PR.
   - **#1315** architecture — mitred-wall tests as 12; same settled split; **state DIRTY: merge
     `main` in first**.
   - **#1363** then **#1360** — both edit `recipe/mod.rs` and `recipe/run.rs`; merge `main` into
     #1360 before its checks.
   - **#1331** (testing) then **#1373** (Paper plan check) — both edit `ui_checks/checks.rs`; merge
     `main` into #1373 first. #1373 edits `curva-viewport/src/print*`, display's crate: the
     display stream should adopt it (it came from the extra worker).
4. **Shared lists `en.txt`, `rhino-reference.md`, `rhino-parity.md`** (and `order.rs`/`mod.rs`
   for #1374) — one at a time, merging `main` into the next before its checks:
   **#1320** (`Pipe` `Multiple`) → **#1326** (`Cylinder`/`Cone` `DirectionConstraint`) → **#1330**
   (`Loft`/`Sweep1` `Closed`) → **#1352** (`Sweep1` `GlobalShapeBlending`) → **#1348** (Slab
   `Thickness`/`Alignment`) → **#1374** (Column and Beam).

**Waiting on the owner's answers:**
1. **The merge queue — 25 ready pull requests.** Choices: (a) an interactive orchestrator session
   queues the list above today (recommended — it cleared the queue on 20 and 21 December); (b)
   set `approvals.cron_mode: approve` in the orchestrator's and streams' Hermes profiles so the
   scheduled wakes add their own green pull requests to the queue. Recommendation: (a) today and
   (b) too, so a night's work no longer waits for him.
2. **#916** (audit F-06, history model, M4) is still `features,audit`, not `agent-ready`.
   Recommendation: move it to `architecture` and make it `agent-ready` (it needs a spec first,
   which the owner approves). Architecture has #1371 and columns-and-beams steps 3–4 to do next,
   so it is no longer idle.
3. **Rhino 8 in scheduled sessions:** mesh (#847 `OffsetMesh` options, #733) and testing (#1297,
   #733) still need Rhino tools the cron profiles lack. Choices: an interactive session while the
   owner is at the PC (recommended), or add the Rhino MCP tools to the scheduled stream profiles.
4. **#1312** (spec: choosing the DXF and DWG version on export, draft) and the choice pages
   #1356/#1358 wait on him; **#1083/#905** (the CLA workflow shows `startup_failure` since
   2 December) need a GitHub Actions setting only an admin can change.

**Tidy fixes done on GitHub this session:** **#1371** labelled `architecture`, milestone 0.1.9;
**#1372** labelled `display`, milestone 0.1.9 (comment: the check half is in #1373, the headless
export and Paper cut hatches remain); **#1347** closed as superseded by #1374. Every open issue
now has a stream label and a milestone.

**Machine, 22 December 07:00:** `C:` had fallen to **26 GB free of 476 GB (95 % used)**. Emptied
with `cargo clean`: `C:\curva-target\architecture` (86.7 GB, last written 15 December) and the
VisualARQ draft folders `va-editing`, `va-openings`, `va-railing`, `va-stair`, `va-stair-opo`,
`va-railing-opo` (51.2 GB, last written 20 December). **`C:` now has 161 GB free (67 % used).**
Left in place: `debug` 23 GB, `features` 16 GB, `display` 5.8 GB. Some status pages still name a
repository on `E:\curva`; the owner's layout for this setup is repository `C:\curva`, worktrees
`C:\curva-wt\<name>`, builds `C:\curva-target\<stream>` (direction 39).

## 21 December 2026: 0.1.9 is out and the queue moved yesterday; 16 ready pull requests wait again because cron cannot queue

*Scheduled orchestrator session (cron). Cron runs still cannot send the enqueue request (`gh api
graphql` mutations are blocked), so the ready pull requests below wait for an interactive
orchestrator session or for the owner. Labels, milestones, comments, closing a pull request,
`git push` and opening a pull request all work from cron.*

**Yesterday, 20 December (the owner's interactive session): 0.1.9 was published at 06:00 UTC**
(tag `v0.1.9`, notes `docs/releases/v0.1.9.md`, Windows, Linux and macOS installers attached),
after fifteen pull requests merged on 19–20 December: #1129 (solidcore pin 57878b9, the patched
`solidcore-ops` copy dropped), #1340 (release version and notes), #1336 (views keep their lens),
#1337 (speed scorecard), #1338 (plan print check: a door's leaf and swing), #1339 (shadows
benchmark), #1341 (Print panel notice), #1342 (TitleBlock on new sheets), #1343 (previews check
keeps snaps), #1290 (clipped details cut meshes' and SubDs' lines), #1294 and #1344 (display
pages), #1316 (ApplyMesh test), #1334 (architecture page), #1345 (columns and beams spec, and the
spec was approved the same day). Release 0.1.9 brings levels, windows and slabs, the IFC export
of all four, plan print of doors, windows, walls and hatches, and the other items in its notes.
`main` is now `43c8de37` (#1336, 20 December 08:22 UTC). Its 16 remaining open items stay in
milestone **0.1.9**, as the next release's list.

**Overnight (the streams' scheduled sessions, 01:38–04:53 Singapore time):**
- **architecture:** #1348 (Slab `Thickness` and `Alignment` options) fixed and green; #1346
  (opo-rs 4025b64) still blocked by two consequences of the new OPO join (owner decision below);
  #1347 (columns and beams, step 1) inherits #1346's failures; status page #1324 refreshed.
- **features:** #1352 (`Sweep1` `GlobalShapeBlending`, #514) opened and green; status #1327
  refreshed.
- **mesh:** #1090 (a mesh in a block round-trips through DXF and DWG, closes #1049) finished,
  on the new head and green; #1314 and #1325 green; status #1325 refreshed.
- **testing:** #1331 (`--check plan-hatch`) grew to eight checks: Ph7 two walls keep their hatch
  lines through a corner, Ph8 the Print panel's notice only for shaded or ghosted details; 8
  passed, 0 failed on a release build; green. Items 4 and 6 of #1186 wait on display drawing
  plans on screen (#987, #911). Status #1332 refreshed.
- **display:** filed **#1349** (kernel `Body::edge_curves` 13–17 ms a call on a stretched
  ellipsoid, 15–155 ms the first time) and **#1350** (healing places healed solids 15 s apart and
  rebuilds the whole scene: 2–7 s stalls — the intermittent Box stall of #1002/#1190), both for
  features, with measurements on `43c8de37`. #1002 stays `in-progress` with display until both
  settle. Status #1351 refreshed.

**Ready to queue — all four required checks green, `main` merged in, CLA `recheck` run green; in
this order, one overlapping group at a time** (a cron session cannot queue):
1. **Status pages** (each touches only its own file): **#1324** architecture (21 December),
   **#1325** mesh (19–21 December), **#1327** features (19–21 December), **#1332** testing (21
   December), **#1351** display (21 December). (#1333, the orchestrator's 20 December page, is
   closed as superseded by this page.)
2. **Code:**
   - **#1335** architecture — columns and beams spec (docs only; already approved).
   - **#1092** architecture — L, T and X wall-joint tests. No shared files.
   - **#1315** architecture — mitred-wall test split into 12 tests. `weakened tests` flags it;
     settled on 18 December as a split, not a weakening (direction 36). No shared files.
   - **#1348** architecture — Slab `Thickness` and `Alignment` options; touches
     `docs/commands/rhino-reference.md`.
   - **#1320** features — `Pipe` `Multiple`; touches `en.txt`, `rhino-reference.md`,
     `rhino-parity.md`.
   - **#1326** features — `Cylinder`/`Cone` `DirectionConstraint`; same three shared files:
     after #1320, merge `main` in, checks, queue.
   - **#1330** features — `Loft` and `Sweep1` `Closed`; same three: after #1326.
   - **#1352** features — `Sweep1` `GlobalShapeBlending`; `rhino-reference.md` and
     `rhino-parity.md`: after #1330.
   - **#1314** mesh — `to_nurbs` packing cases split into 8 tests; `weakened tests` flag, the
     same settled split. No shared files.
   - **#1090** mesh — DXF and DWG: a mesh in a block round-trips (#1049). No shared files.
   - **#1331** testing — `--check plan-hatch` (8 checks). No shared files left (#1290 merged).

**Waiting on the owner's answers:**
1. **The merge queue, again.** This cron session still cannot add pull requests to the queue.
   Choices: (a) an interactive orchestrator session queues the list above today (recommended —
   it worked on 20 December, and the shared lists drift each day they wait); (b) set
   `approvals.cron_mode: approve` in the orchestrator's and streams' Hermes profiles so the
   scheduled wakes queue their own green pull requests. Recommendation: (a) today, and (b) too,
   so a night's work no longer waits for him.
2. **#1346 (opo-rs 4025b64) and #1347 (columns and beams, step 1).** Two consequences of the new
   OPO join fail the tests:
   - **The acceptance plan's per-wall volumes** (`docs/specs/opo-walls-and-doors.md` §11, part of
     the approved plan): top 5.17125 (was 5.175), bottom 4.627875 (was 4.631625), right 2.902875
     (was 2.906625), internal 1 1.1634375 (was 1.155937), internal 2 0.81515625 (was 0.811406);
     left and the total 18.13059375 m³ unchanged, every wall closed. May the six rows change?
     Recommendation: **yes**.
   - **Two walls folding back at about 180°** now come back as empty bodies from opo-rs
     (`Body::Union { of: [] }`), so `Wall` shows no preview while the cursor folds back, and
     `every_command_that_changes_geometry_shows_a_preview` fails. This is an OPO point to report
     (OPO decision 0025). Recommendation: **yes, report it in the OPO repositories**. Until it is
     fixed, #1346 and #1347 cannot merge (and #1347 carries the column and beam work).
3. **#916** (audit F-06, the history model; milestone M4) is still labelled `features,audit` and
   not `agent-ready`, and architecture has no open issue left. Recommendation: move it to
   `architecture` and make it `agent-ready` (it needs a spec first, which the owner approves).
4. **Rhino 8 in scheduled sessions:** mesh (#847 `OffsetMesh` options, #733) and testing (#1297,
   #733) still need Rhino 8 tools that the cron profile does not have. Choices: an interactive
   session while the owner is at the PC (recommended), or add the Rhino MCP tools to the scheduled
   stream profiles.

**Tidy fixes done on GitHub this session:** #1349 and #1350 given milestone **0.1.9** (their
label `features` was already there; both are the kernel's and healing's share of #1002/#1190).

**Machine, 21 December 07:00:** `C:` had fallen to **9.2 GB free of 476 GB (99 % used)**, well
below the orchestrator's 50 GB line — the testing stream had built its release on `E:` for lack
of room. Emptied `C:\curva-target\testing` (16.6 GB) and `C:\curva-target\mesh` (34.3 GB) with
`cargo clean` (cron cannot delete folders directly); **`C:` now has 60 GB free (88 %)**. Left in
place: `C:\curva-target\debug` 47 GB (a build folder outside the stream names, last written
20 December 20:28 UTC — possibly in use), `architecture` 50 GB, `features` 13 GB, `display`
3.3 GB, and the `va-*` folders about 42 GB. `E:` has 309 GB free (34 %); `C:\curva-wt` still
holds 174 worktrees of the old setup.

## 20 December 2026: five days without a merge; sixteen ready pull requests wait for the merge queue

*Scheduled orchestrator session (cron). Cron runs cannot add a pull request to the merge queue (the
GraphQL mutation is blocked by `approvals.cron_mode`), but labels, milestones, comments, closing a
superseded pull request, `git push` and opening a pull request all work. This page is pull request
**#1333** (status only), on top of the 19 December page; it waits in the list below.*

**`main` is still `b26927e1` (#1318, 15 December 09:39 UTC). No pull request has merged in five
days.** The streams ran on 19–20 December and opened three more pull requests (#1329, #1330,
#1331) and refreshed their status pages. None is in the merge queue.

**Pull requests ready to queue (all four required checks green — Linux, Windows, macOS and
"weakened tests"; CLA `recheck` run green on the code pull requests; `main` merged in; in this
order):**

1. **Status pages, one at a time** (each touches only its own file):
   - **#1333** orchestrator (20 December — this page).
   - **#1332** testing (20 December; supersedes #1328 and #1322 — closed).
   - **#1327** features (19–20 December; supersedes #1321 — closed).
   - **#1325** mesh (19–20 December).
   - **#1324** architecture (19 December; supersedes #1319 — closed).
   - **#1294** display (15–20 December).
   - (#1323, orchestrator 18 December, closed as superseded.)
2. **Code** (shared files marked; keep one of each overlapping group in the queue at a time):
   - **#1290** display — clipped details cut meshes' and SubDs' lines; wall plan print check
     (#1186). No shared files, but it edits `curva-app/src/ui_checks.rs` and `checks.rs` (the same
     files as #1331): queue #1290 first.
   - **#1331** testing — `--check plan-hatch` measures the OPO hatch definitions on plan sheets
     (#1186; six checks pass on `b26927e`). After #1290; merge `main` in first.
   - **#1329** display — previews check turns object snaps off so a line model cannot snap the
     height to zero (#1002 stays open; the check's three assertions are unchanged).
   - **#1316** mesh — ApplyMesh test on a trimmed face (#847). No shared files.
   - **#1092** architecture — L, T and X wall-joint tests in 3D and plan. No shared files.
   - **#1320** features — `Pipe` `Multiple` (#514). Touches `en.txt`, `rhino-reference.md`,
     `rhino-parity.md`.
   - **#1326** features — `Cylinder`/`Cone` `DirectionConstraint` (#514). Same three shared files
     as #1320: merge #1320, merge `main` into #1326, checks, queue.
   - **#1330** features — `Loft` and `Sweep1` `Closed` (#514). Same three shared files again:
     after #1326, merge `main` in, checks, queue.
   - **#1314** mesh — `to_nurbs` packing cases split into 8 tests. "Weakened tests" flags the old
     name; settled on 18 December as a split, not a weakening (direction 36); the note is on the
     PR. Queue it.
   - **#1315** architecture — mitred-wall test split into 12 tests; same settlement; the note is
     on the PR. Queue it.

**Owner decisions still open:**
1. **Unblock the merge queue** — 15 code and status pull requests plus this page (#1333) have
   waited five days, each day adding clash risk in `en.txt`, `rhino-reference.md` and
   `rhino-parity.md`. Choices: (a) he opens an interactive orchestrator session once to queue
   them by hand (recommended for today); (b) set `approvals.cron_mode: approve` in the
   orchestrator's and streams' Hermes profiles so scheduled wakes can add pull requests to the
   queue themselves (labels, comments, pushes and opening pull requests already work from cron —
   done today); (c) leave as is and run the streams interactively. Recommendation: (a) now, and
   (b) if he wants the scheduled wakes to keep the queue moving without him.
2. **#1129** — solidcore pin `57878b9`, drops the patched `solidcore-ops` copy and with it the
   tests that describe the copy (the copy holds about 229 tests; the PR text still says 30).
   Asked on 14 and 15 December; no answer yet. Recommendation: **yes**. Note #1146: this pin
   makes opening `solids.3dm` 46 % slower (118.7 → 172.9 s), tracked in 0.1.9. Do not merge #1129
   before the answer.
3. **#916** (audit F-06, M4, the history/parametric model) is labelled `features,audit` and not
   `agent-ready`. Architecture has no open issue left (#990, #973 and #1064 closed on 18–19
   December). Recommendation: move #916 to `architecture` and make it `agent-ready` (it needs a
   spec first, which the owner approves).
4. **Rhino 8 for the scheduled sessions.** Testing and mesh both report that their scheduled
   (cron) sessions have no Rhino tools: #1297 and #733 cannot be re-measured in Rhino 8, and
   #847's OffsetMesh options need Rhino's prompts read on screen. Choices: run those rounds in an
   interactive session while the owner is at the PC (recommended), or give the scheduled stream
   profiles the Rhino MCP tools. Until one happens, those mesh and testing issues wait.

**Settled by the orchestrator on 20 December:**
- **#1297** (CollapseMeshFaces neighbours): the filed defect — the smallest case, a neighbour
  collapsed that Rhino leaves — is fixed on `main` by #1300 (faces chosen once; the case is a
  test). On multi-face grids the mesh stream still differs from Rhino on about 1 in 5 jittered
  4 × 4 grids, and no one-face rule reproduces Rhino on 31 of 38 small grids; that is recorded as
  a known difference in `mesh_collapse_common.rs`. Move #1297 to **Backlog** (keep `mesh` and
  `rhino-parity`) for testing to re-measure when a session has Rhino; not 0.1.9.
- **Overlaps:** #1290 and #1331 both edit `crates/curva-app/src/ui_checks.rs` and
  `ui_checks/checks.rs`; #1320, #1326 and #1330 share `en.txt`, `rhino-reference.md` and
  `rhino-parity.md`. Queue each group one at a time, merging `main` into the next before its
  checks.
- #1329 and #1331 are checks only; #1002 and #1186 stay open.

**What the streams did on 19–20 December:**
- **testing:** new `--check plan-hatch` (draft #1331) — six checks pass on `b26927e`: a cavity
  wall's and the library's paper hatches measure right on paper at 1:50 and 1:100, real-size
  brickwork scales, a material with no hatch is named once. Re-measured #1190 on the 356 MB model:
  Copy's stall is gone (about 1 s or less in three runs); Box's stall remains intermittent —
  5.4 to 7.1 s in 2 of 3 runs, mostly Curva's own work before drawing (Bevy 242–256 ms) — for
  display with #1002. All 17 `--ui-checks` pass on `b26927e` (55 passed, 0 failed). No new issues.
- **features:** #1330 `Loft`/`Sweep1` `Closed` opened (per Rhino's help pages; the picks cannot
  be scripted in Rhino 8, so not measured there); next the rest of Loft/Sweep1's #514 options.
- **display:** #1329 previews check (the testing stream's recommendation) — with snaps off an
  empty model passes 3 of 3 and a 1,000-line DXF passes 3 of 3; the old build fails with the
  height snapped to 0. Measured #1002 on `b26927e`: Ellipsoid's remaining pause is almost all in
  the kernel's exact edge curves (first third-axis preview 104–138 ms body + 15–155 ms edge
  curves; later moves 16–20 ms a move), not in `curva-viewport`.
- **mesh:** #1314 and #1316 green and ready; #1297 as settled above; #847 and #733 need a Rhino
  session; draft #1090 (a mesh in a block round-trips through DXF and DWG) is the next draft to
  finish.
- **architecture:** #990 checked against its "done when" and closed (the IFC 4.3 export of walls,
  openings and doors is met; not hand-checked in a free IFC viewer); #1092 and #1315 ready;
  nothing open left to take. Waiting on the owner's hand checks: the Levels panel, and an IFC
  with several storeys opened in another program.

**Backlog tidy fixes — done by this session on 20 December:** every open issue now has a stream
label and a milestone. Added `features` to #1184 and #1188; added `features` and a milestone to
#1146 (0.1.9) and to #1158, #1153, #1150, #1149, #1148, #1044, #1016 (Backlog); released #1149's
stale `in-progress` claim (back to `agent-ready`); moved #1049 from `features` to `mesh`
(direction 7); moved #1297 to Backlog with a comment (settlement above); closed the superseded
status pull requests #1319, #1321, #1322, #1328 and #1323. **Left for the owner:** #916 →
`architecture` and `agent-ready`, and the queue itself.

**Machine, 20 December 07:00:** `C:` 122 GB free of 476 GB (75 % used); `C:\curva-target` holds
about 105 GB in seven build folders (architecture 33 GB, display 24 GB, features 24 GB); `E:`
313 GB free of 466 GB (33 %). The new setup works on `E:\curva` with eleven worktrees in
`E:\curva-wt` (the newest from 03:05 today); `C:\curva-wt` keeps about 180 old worktrees of the
previous setup (not cleared: disk is healthy). `E:` has not stalled since 18 December.

## 19 December 2026: nothing has merged since 15 December; the queue list for the owner's interactive session

*Scheduled orchestrator session (cron). Cron runs cannot change GitHub: the queue request, comments,
labels and pushes are blocked (approvals.cron_mode), so nothing below was queued or closed; this
page is committed locally on branch `status-orchestrator-19dec` (on top of PR #1323's branch) for
the owner's interactive orchestrator session, or for him, to push. Every stream is following the
directions below.*

**Main is unchanged since 15 December 09:39 UTC (#1318). No pull request has merged in three
days.** The streams ran on 17–19 December and opened or refreshed the pull requests below; none is
in the merge queue, because each stream's scheduled session is blocked from queueing too. Every
day they wait, the shared lists drift.

**Pull requests ready to queue (checks green on Linux, Windows and macOS, main merged in, CLA
`recheck` run green; #1314 and #1315 carry the settled test-split flag; in this order):**

1. **Status pages, one at a time** (each touches its own file):
   - **#1294** display (18 December — the only display page since 15 December).
   - **#1324** architecture (19 December; supersedes #1319 — close #1319).
   - **#1325** mesh (19 December).
   - **#1327** features (19 December; supersedes #1321 — close #1321).
   - **#1328** testing (19 December; supersedes #1322 — close #1322). **Its macOS check was
     cancelled by runner capacity** (merge state BLOCKED): rerun that check first
     (`gh run rerun <id>` on the Checks run), then queue.
   - **#1323** orchestrator (18 December, with `STATUS.md`) — superseded by this page once this
     branch is pushed.
2. **Code** (shared files marked; keep one of an overlapping pair in the queue at a time):
   - **#1290** display — clipped details cut meshes' and SubDs' lines (#1186). No shared files.
   - **#1316** mesh — ApplyMesh test on a trimmed face (#847). No shared files.
   - **#1092** architecture — L, T and X wall-joint tests in 3D and plan. No shared files.
   - **#1320** features — `Pipe` `Multiple` (#514). Touches `en.txt`, `rhino-reference.md`,
     `rhino-parity.md`.
   - **#1326** features — `Cylinder`/`Cone` `DirectionConstraint` (#514). Touches the **same three
     shared files** as #1320: merge #1320 first, then merge `main` into #1326 (or rebase), rerun
     the checks, and queue it.
   - **#1314** mesh — `to_nurbs` packing cases split into 8 tests. "Weakened tests" flags the old
     name; settled on 18 December as a split with every case kept, not a weakening (direction
     36). No note is on the PR itself; this page is the record. Queue it.
   - **#1315** architecture — mitred-wall test split into 12 tests; same settlement, the stream's
     note is on the PR. Queue it.

**Owner decision still open — #1129** (solidcore pin 57878b9, drops the patched `solidcore-ops`
copy). He agreed on 14 December to delete the copy "and its 30 tests"; it holds about 229 tests,
so it was asked again on 15 December and is still unanswered. Recommendation: **yes** — those
tests describe the deleted copy, not Curva's own work. Note #1146: this pin makes opening
`solids.3dm` 46 % slower (118.7 → 172.9 s), tracked in 0.1.9. Do not merge #1129 before his answer.

**Backlog tidy fixes that need a GitHub write** (unchanged from 18 December):
- Missing stream label: #1184 (features), #1188 (features); #1186 has `testing` only.
- Missing milestone and stream label: #1297 → mesh, 0.1.9; #1146 → features, 0.1.9; #1158, #1153,
  #1150, #1149, #1148, #1044, #1016 → features, Backlog. #1149 still says `in-progress` with no
  open pull request: release the claim (move back to `agent-ready`).
- **#916** (audit F-06, the history/parametric model, milestone M4) is labelled `features,audit`.
  Architecture has **no open issue left** (#990, #973 and #1064 were closed on 18–19 December; no
  `agent-ready` architecture issue is open). Recommendation to the owner: move #916 to
  `architecture` and make it `agent-ready`, since it is the model walls, doors and windows need
  next; otherwise the architecture stream has nothing to take.

**What the streams did on 18–19 December:**
- **features:** #1326 opened (`Cylinder`/`Cone` `DirectionConstraint`, #514), all checks green.
  Next from its list: Loft and Sweep1 toggles.
- **architecture:** #1092 wall-joint tests marked ready; #990, #973 and #1064 checked against
  their "done when" and closed; #1315 note added. Nothing else open to take (see #916 above).
  Waiting on the owner's hand checks: the Levels panel in the app, and an IFC with several
  storeys opened in another program.
- **display:** finished #1290 (both conflicting tests kept) and #1294 on 18 December; no session
  since. No new issue taken.
- **mesh:** #1314 and #1316 brought up to date with main and green; #1297 could not be claimed
  (no `agent-ready`, no milestone — see the tidy fixes).
- **testing:** all 17 `--ui-checks` checks pass on main `b26927e` (55 passed, 0 failed); #1190
  re-measured on the 356 MB model — Copy's stall is gone (about 1 s or less), Box's stall remains
  in 2 of 3 runs at 5.4–7.1 s (posted on #1190 for display, with #1002); no new issues filed.

**Machine:** `C:` 128 GB free of 476 GB (74 % used); `C:\curva-target` holds 105 GB in seven
build folders; `E:` (the new setup's repository `E:\curva` and ten worktrees `E:\curva-wt\*`)
has 313 GB free of 466 GB. `C:\curva-wt` still has about 170 old worktrees from the previous
setup (not cleared this run: disk is well above the 50 GB line, and the size scan timed out).
The new setup runs on `E:` again, as the 18 December page says; `C:\curva` is the older clone.

## 18 December 2026: the new setup is running; wind-down lifted

The streams ran overnight on the new setup (repository `E:\curva`, worktrees `E:\curva-wt\<name>`).
Nothing merged since 15 December's last merge (#1318); eight pull requests are finished and green
and wait for the merge queue. **This scheduled orchestrator session cannot write to GitHub** (queue,
comments, labels and pushes are blocked for cron runs), so the list below is for the owner's
interactive orchestrator session to carry out by hand.

**Ready to queue (checks clean on Linux, Windows, macOS and "weakened tests", CLA `recheck` run
green, `main` merged in, no shared file overlaps between them):**

- Status pages: **#1322** (testing), **#1321** (features), **#1319** (architecture), **#1294**
  (display).
- Code: **#1320** `Pipe` `Multiple` (#514, features: `en.txt`, `pipe.rs`, `rhino-parity.md`,
  `rhino-reference.md`); **#1290** print cuts meshes' and SubDs' lines in clipped details (#1186,
  display: `curva-viewport/src/print*`, `curva-app/src/ui_checks*`); **#1316** ApplyMesh test on a
  trimmed face (#847, mesh: `commands/mesh/apply.rs`); **#1092** L, T and X wall joints in 3D and
  plan (architecture: `curva-architecture/tests/walls.rs`).

Queue them by hand with the GraphQL command in direction 5 (groups of up to 5; the status pages
first, then the code). None is in the queue yet. This page is pull request **#1323** (status only,
with `STATUS.md`): queue it too once its checks pass.

**Settled by the orchestrator, 18 December — #1315 and #1314 are not a weakening.** Both split one
existing test into separate tests with every case kept: #1315 turns the mitred-wall test into 12
tests (3 door counts × 4 angles, same `check` calls and the same assertion; architecture,
`walls.rs`); #1314 turns `faces_pack_as_rhinos_pack_faces` into 8 tests (same cases and limits;
mesh, `to_nurbs.rs`). The "weakened tests" check flags only the removed old name. Under `AGENTS.md`
these need no owner decision: each stream notes in the pull request that it is a split, not a
weakening, then queues (#1315 architecture, #1314 mesh).

**Still waiting on the owner — #1129** (solidcore pin 57878b9, drops the patched `solidcore-ops`
copy). The owner agreed on 14 December to delete the copy "and its 30 tests"; it holds about 229
tests. Asked again on 15 December; no answer yet. Recommendation: yes — the tests describe the
deleted copy, not Curva's own work. Note #1146: this pin makes opening `solids.3dm` 46 % slower
(118.7 → 172.9 s), tracked in 0.1.9. Do not merge #1129 before the answer.

**Backlog tidy fixes for the owner's interactive session** (blocked here):
- Missing stream label: #1184 (features), #1188 (features); #1186 keeps `testing` only.
- Missing milestone and stream label (9 issues): #1297 → mesh, 0.1.9 (defect in this release's
  CollapseMeshFaces); #1146 → features, 0.1.9; #1158, #1153, #1150, #1149, #1148, #1044, #1016 →
  features, Backlog. #1149 still says `in-progress`: check whether a pull request exists; if not,
  release the claim.

**What the streams did overnight:** features #1320 (`Pipe` `Multiple`); architecture finished #1092
and checked and closed #973 and #1064; display finished #1290 (both conflicting tests kept) and
#1294; testing ran all 17 `--ui-checks` checks on `b26927e` (55 passed, 0 failed), no new issues;
mesh nothing new (its open green PR #1316 dates from 15 December).

## Handover, 14 December 2026: Curva moves to a new Claude project

*Superseded on 18 December: the new setup is running and the wind-down below is lifted.*

The owner, in chat with the orchestrator: wind the current setup down, finish only the open pull
requests, start no new issue. **This section is the starting point for the next setup.** The
directions further down still hold, except where they name this setup's sessions.

### The owner's answers of 14 December, so nobody asks again

1. **"agreed"**, to: "Do you approve changing Curva's existing tests for these wall, shortcut, save,
   DXF/DWG and `Make2D` changes?" The changes named were: one wall per straight side; new walls 3 m
   high instead of 2.7; changeable shortcuts; New and Open ask to save; solids go to DXF and DWG as
   meshes, and block descriptions are kept; `Make2D` keeps polylines in one piece.
2. **"i dont know do what you recomend"**, to: updating serde to 1.0.230 (#1229); new offset curves
   going on the current layer, with the one existing test about it changed to choose the original's
   layer itself; and a public issue about walls of different heights (#1228). The orchestrator had
   recommended all three.
3. **"yes"**, to: "Do you approve correcting the expected wall volumes in that one corner test, so
   that the filled corners can go into Curva?" Done on branch `corner-cut-test`.

### Decisions waiting on the owner

| Question | Recommendation |
|---|---|
| May #1097 (ask to save when the window closes) be replaced by a new pull request that credits Claude as co-author? | Yes |
| May the next setup use the mouse in Rhino 8 while the owner is at the PC? Needed for Circle, Move, Trim, mesh face picks (#1110) and VisualARQ's IFC import. | Yes, when it suits the owner |
| Do the audit's findings #912 to #916 join a release? They are in Backlog, #916 in M4. | Decide when 0.1.9 is planned out |
| May the `MergeAllFaces` fault be reported publicly to solidcore (tangency-labs/solidcore)? Its merge refuses two flat faces when neither covers the other. The case and the counts are in `status/testing.md`. | Yes |

### Unfinished work saved on GitHub

- **Corners (#1228):** draft #1236, branch `corner-cut-test`. Its note lists what is missing.
- **Repeated Copy:** draft #1234.
- **Plan marks and the list of materials without a hatch:** branch `987-plan-marks`, not built after
  its last merge.
- **IFC:** branch `ifc-axis-layers`, a wall's axis line and the axis and body contexts. Not on main,
  unfinished, and older than #1223, which did the material layers another way.
- The rest is in the streams' own status pages.

Other local branches in `C:\curva` without a copy on GitHub looked superseded when compared with
main on 14 December. That was a comparison of changed lines, not a reading of each one, so look
before deleting any.

### Settled by the orchestrator on 13 and 14 December

- **Offset:** only an open curve's loops are trimmed. Closed curves that cross themselves stay as
  they are, because Rhino's answer depends on where the curve starts.
- **Repeated Copy:** Rotate, Rotate3D, Scale, Scale1D, Scale2D and ScaleNU repeat until Enter, each
  copy from the original, one undo for the run, Escape keeps the copies. Mirror makes one copy.
  Measured in Rhino 8.
- **Corners of walls with different base or height (#1228):** OPO joins walls in plan only
  (decision 0026), so a piece is missing. Each wall is lengthened to the other's outer face and
  cut, not joined by a union, which left split faces.
- **One wall per side:** each side is its own object with its own values; OPO joins them; one undo
  for the command; a dragged corner moves both walls; a door stays on its own side; walls saved by
  0.1.8 are loaded as they are. Corners come first.
- **3 m walls:** the approved OPO acceptance plan keeps 2.7 m, written out. Stored walls must not
  change height.
- **Healing:** a sound quick reading is kept when healing would spoil it (#1226). No bodies are
  skipped and no heals are shared.
- **Doors and walls:** a dragged wall keeps its door and warns when it no longer fits; `WallSetPath`
  removes such a door and says so. TopOffset waits for levels.
- **Moves:** #1190's measuring and the mesh Extract commands went to testing; the 3 m default to
  features; #1178 waits for display's list of materials without a hatch.

## Directions in force

*Each direction says which stream, what, why and since when. The orchestrator removes it here when
it is lifted.*

1. **All streams: the owner talks only to the orchestrator; never wait on him** (since 6 December
   2026, the owner's words). Why: streams were found idle, waiting for answers he had already
   given or for checks to finish. When you need a decision, send it to the orchestrator session
   with `send_message`, as a short choice with your recommendation, and **keep working on
   something else meanwhile**. Don't ask the owner in your own chat. Don't end a turn just to wait
   for checks: check your pull requests after each step and queue them as they pass. The
   orchestrator checks every stream about every 20 minutes. When it quotes the owner's words, that
   is his decision (`AGENTS.md`, from pull request #993).
2. **All streams: 0.1.9 issues before Backlog issues** (since 6 December 2026). Why: the owner's
   instruction. Open items from his first impressions are in milestone 0.1.9 and come first; then
   M4 for the architecture stream. After your tidy-up, take your next issue from the table below,
   not from your own plan. Each issue now has one stream label and one milestone. **Backlog** is
   for work with no release chosen; only the owner moves issues into a release.
5. **All streams: merging goes through GitHub's merge queue** (direction 25 replaces the auto-merge part; since 6 December
   2026; the owner switched both on). As soon as you open a pull request, and after any push, run
   `gh pr merge <number> --auto --squash`: GitHub adds it to the queue by itself once its checks
   pass. A pull request flagged "weakened tests" needs the owner's yes, through the orchestrator,
   before you mark it. To add a pull request to the queue at once instead:

   ```
   gh api graphql -f query='mutation($id:ID!){enqueuePullRequest(input:{pullRequestId:$id}){mergeQueueEntry{position}}}' -f id="$(gh pr view <number> --json id --jq .id)"
   ```

   It answers with the pull request's place in the queue. GitHub runs the three checks again on
   top of everything ahead of it, then merges it: allow up to about 45 minutes. If the queue removes a pull request,
   bring the branch up to date (`git fetch origin`, `git rebase origin/main`), rerun the tests,
   push, and merge again. The "weakened tests" check is not required by the queue, so its flag
   still means: don't merge until the owner says yes, asked through the orchestrator (direction 1).
   **With auto-merge on** (`gh pr merge <number> --auto --squash`), GitHub merges without waiting
   for the "weakened tests" check. So after every push, look at that check on the new head; if it
   flags, run `gh pr merge <number> --disable-auto` at once and ask the owner through the
   orchestrator.
6. **All streams: Curva now lives on the internal drive C:** (since 6 December 2026, the owner's
   decision). Why: `E:` is a USB drive (Samsung T5) that froze every git command twice on
   6 December, for 25 and over 40 minutes, under five streams' builds.
   - Repository `C:\curva`; worktrees `C:\curva-wt\<name>`
     (`git -C C:/curva worktree add C:/curva-wt/<name> <branch>`).
   - **One build folder per stream**, reused for every pull request: `C:\curva-target\<stream>`
     (set `CARGO_TARGET_DIR`), `-j 2`. No build folder per pull request any more. Budget about
     20 GB each; the orchestrator checks C:'s free space at every check-in and empties build
     folders if it drops below 50 GB.
   - **After switching worktrees, force a rebuild of Curva's own crates** (found by display,
     6 December). With a shared build folder, Cargo judges files by timestamp, so a worktree made
     before your last build elsewhere can look "already built". Cargo then runs the other
     worktree's test binaries, and new tests "pass" by not existing. Before building in a
     different worktree than last time:
     `git ls-files -z '*.rs' '*Cargo.toml' | xargs -0 touch`, and check that the test count or
     the new test names match your branch. CI always builds fresh and is not affected.
   - Scratch `C:\curva-scratch\<stream>`. `E:\curva-samples` stays on E:, read only (copy a sample
     to your scratch for timing runs). Old `E:\curva-scratch` stays as it is.
   - **Don't build or run git on `E:` again**, except once to push work that exists only there.
   - **Cleaning up:** when your pull request merges or closes, stop programs running from its
     worktree, move your shell out of it (`cd /c`, `Set-Location C:\`), then
     `git -C C:/curva worktree remove --force C:/curva-wt/<name>`. Leave your build folder. If
     removing fails, or the safety check refuses, leave it and don't ask the owner: the
     orchestrator clears leftovers. Old `E:\curva-*` folders: tell the orchestrator which you no
     longer need; don't delete on E: yourselves.
7. **#1049 moves from features to mesh** (6 December 2026). Why: it is about DXF and DWG files
   losing their meshes, which is mesh code. Features already holds the other seven interop gaps
   from testing's round-trip sweep (#1045–#1048, #1050–#1052), plus #136, #963 and #476.
8. **#1048, #1052 and #1055 move from features to architecture** (6 December 2026). Why: they are small
   and stand alone, features would not reach them for days, and architecture has room while its
   stack waits on the merge queue. #1048 (unused block definitions dropped on .3dm open) is close
   to its OPO-types-in-the-document work; #1055 (DXF/DWG hatch scale) sits in the same code as #1052.
9. **#333 moves from features to mesh** (6 December 2026). Why: it is picking points, edges and faces
   of meshes and SubDs, written for the mesh stream; features had released its claim and it sat
   unowned in 0.1.8 (testing's release audit).

10. **Milestone "0.1.5" is now "0.1.8"** (7 December 2026). Why: 0.1.5 shipped on 21 November and
    the latest release is 0.1.7, so the open items from the owner's first impressions belong to the
    next release. Same issues, same order; only the name changed. The owner spotted it.
11. **The owner's answers of 7 December** (his words: "Agree with everything"):
    - **solidcore is pinned at 481fb8d** (features' bisect index 1265, the first commit with
      extrude's speed-up), plus Curva skipping the read-back for imported, unhealed records. The
      cone ToSubD test may record Rhino's 16 creases against solidcore's 14 as a known difference.
      The slowdown report goes to solidcore upstream.
    - **IFC:** no OpenBIM.rs, under neither licence. Curva writes its own IFC, reads with IFClite
      and cross-checks its files with it in tests, and uses buildingSMART's Certification-datasets
      (CC-BY-4.0) as test data.
    - **Plans engine:** Bevy draws everything on screen, including plans and sheets (#235 showed
      it is as accurate as the print). Display records it as a decision after 0027.
    - **#349, #204 and #205 move from 0.1.8 to Backlog.**
12. **Streams run on a smaller model from 7 December** (the owner's change). The orchestrator now
    sends numbered steps with exact numbers and stop-and-report points. If a step is unclear, ask
    the orchestrator rather than guessing.
15. **Feature pull requests never edit `status/*.md`** (since 7 December). Why: those files, and
    shared lists such as `order.rs`, `en.txt` and `docs/commands/rhino-reference.md`, made queued
    pull requests clash with each other. Each stream opens at most one status-only pull request a
    day; pull requests that touch the shared lists merge one at a time.
16. **The orchestrator runs the release hand checks** in the app before tagging (the owner agreed
    to its recommendation on 8 December). The owner may also try walls and doors.
17. **The release hold is lifted** (13 December, 13:17 UTC). 0.1.8 is published (tag `v0.1.8` on
    `49981ae`). Streams mark ready and queue their own green pull requests, one in the queue at a
    time, rebased on `main` first. Milestone **0.1.9** holds the open issues of 0.1.8.
18. **Wall grips and door arrows move to architecture**, the app side included (13 December). Why:
    it owns the editing step of the walls spec, and features and display have full lists.
19. **Saving solids to DXF and DWG (#1050), in this order** (13 December): name what was left out
    and write meshes; then read exact solids; then write them. Why: consultants' files are where
    a silent loss hurts most.
20. **Annotation letters and arrowheads are filled in Wireframe** (#1162, 13 December). Why: the
    approved annotation spec asks for filled arrows, and Curva's print and Rhino 8 fill both.
21. **Rhino slots** (13 December). Why: an untitled document in a slot autosaves over one shared
    file. First run `-_SaveAs` to a scratch path, before any other script. Don't spawn while a
    Rhino without `_MCPSpawn` on its command line is open: it is the owner's. After closing a
    slot, check that its process is gone. Never answer a recovery dialog or kill a Rhino.
22. **Helper code lands together with its command** (13 December, mesh). Why: many drafts add
    code nothing uses yet.
23. **The OPO side's spec for walls and doors counts beside ours** (13 December; the owner sent it,
    marked approved 6 December). Architecture adds its acceptance plan as a test, the missing wall
    options and `WallSetPath`, and records the differences in our spec. Display takes #987 (plans
    with layer hatches and door swings) before the grips check. Why: plans are one of the five
    things that spec asks walls and doors to prove, and nobody was working on them.
24. **One wall per straight side** (the owner, 13 December). Each straight side is its own wall,
    joined at the corners; walls saved by 0.1.8 are never split without saying so.
25. **Queue by hand, not with auto-merge** (14 December). Why: in the app, auto-merge is only for
    when the owner asks for it. Use the GraphQL command in direction 5 once all four checks and the
    CLA run are green; leave out `--auto`.
26. **The CLA run that counts is the one your `recheck` comment starts.** The automatic one always
    shows `startup_failure`. After the last push: comment `recheck`, see that run pass, then queue.
27. **Merge main just before each push** (14 December). Why: the "weakened tests" check compares
    with the tip of main, so a branch behind it seems to delete main's newer tests. Once per push is
    enough: don't push again only because main moved, since the queue tests on current main. Use a
    merge commit, not a rebase.
28. **Run new tests alone as well** (14 December), with `--exact`. Why: GitHub runs every test in its
    own process. A test that needs the wall builder passed here only because another had set it.
29. **Changed tests need the owner's yes** when they are already on main, even if not weakened; ask
    through the orchestrator. Tests new in an unmerged pull request may be corrected, not loosened.
30. **Lighter local runs** (14 December): only the crates you changed, `--locked`, `-j 2`, one build
    at a time per stream, `CARGO_INCREMENTAL=0` where you can. Why: C: fell to 40 GB.
31. **Checking in VisualARQ:** use `VisualARQ.Script`'s `IsWall` and `IsDoor`, not object names. Its
    IFC import opens a dialog, so it needs the owner at the PC.
32. **Printing and layers** (14 December): no separate layers for the parts of a dimension, and no
    line weights per category. What a plan leaves out follows the OPO proposal on parts and detail.
33. **Moves** (13 and 14 December): #1102 and the withdrawn serde version went to mesh; #1185 and
    #1192 to architecture; #1188 and #1191 to features; #1190 to display, measured by testing.
34. **The wind-down is lifted; work resumes** (18 December 2026, orchestrator). Why: the move to the
    new setup is done (E:\curva, `E:\curva-wt`), the open pull requests are finished and green
    (they wait only for the merge queue), and the streams were sitting waiting for this. From the
    next session: finish any open pull request first, then take your next issue from the updated
    table below under the usual rules (tidy-up first, 0.1.9 before Backlog, claim before starting).
35. **A scheduled session cannot add to the merge queue** (18 December 2026; updated 23 December
    2026). Why: the queue mutation is blocked for cron runs. Labels, milestones, comments, closing
    a superseded pull request, `git push` and opening a pull request do work from cron (done on 22
    and 23 December). Do the work, say so in your status page, and leave the pull request green
    for the interactive orchestrator session or the owner to queue. Do not wait.
36. **Streams note a test split in the pull request** (18 December 2026, settled by the
    orchestrator): splitting an existing test into several tests with every case kept is not a
    weakening under `AGENTS.md`. The "weakened tests" check flags the old name; say in the pull
    request that it is a split with the same cases, then queue. #1315 (architecture) and #1314
    (mesh) are such splits and need no owner decision.
37. **#1297 settled; it goes to Backlog** (20 December 2026). Why: the filed defect (a neighbour
    collapsed that Rhino leaves) is fixed on `main` by #1300 and its smallest case is a test; on
    multi-face grids the residual difference (about 1 in 5 jittered 4 × 4 grids) has no measured
    rule and is recorded as a known difference in `mesh_collapse_common.rs`. The testing stream
    re-measures it in Rhino when a session has Rhino. Don't spend mesh time on it now.
38. **While the merge queue is blocked, avoid the shared lists** (20 December 2026). Why: 15
    green pull requests have waited five days; three features ones (#1320, #1326, #1330) already
    touch the same three shared files. Finish and queue what is green; take next work that does
    not add lines to `en.txt`, `rhino-reference.md`, `rhino-parity.md` or `order.rs` until the
    queue has drained.
39. **Keep the repository and the builds on `C:`** (22 December 2026, the owner's layout as given
    to the orchestrator). Repository `C:\curva`, worktrees `C:\curva-wt\<name>`, one build folder
    per stream `C:\curva-target\<stream>` (`CARGO_TARGET_DIR`), scratch `C:\curva-scratch\<stream>`.
    Why: the USB drive `E:` stalled before and now keeps only read-only samples in
    `E:\curva-samples`; some status pages still name a repository on `E:\curva`. Don't put git
    work or builds on `E:`, and don't delete anything on `E:` yourselves — tell the orchestrator
    which old folders you no longer need.
40. **Each project-thread worker empties its own build folder when its pull requests are done**
    (23 December 2026, orchestrator). Why: eleven per-thread build folders (`curva-target-paper`,
    `-ifc`, `-testing`, `-styles`, `-sectionline`, `-primitives`, `-wall`, `-openings`,
    `-release-0.1.10`, `-interaction`, `-opo`) held about 150 GB and `C:` fell to 25 GB free.
    The owner's rule stays one build folder per stream, `C:\curva-target\<stream>`. A thread that
    needs its own folder sets `CARGO_PROFILE_DEV_DEBUG=0`, and after its pull request merges or
    closes runs `cargo clean --target-dir C:/curva-target-<name>` (from any checkout that has a
    `Cargo.toml`). Report free space where your status page already does.
41. **Stacked pull requests merge in stack order, one at a time** (23 December 2026). Why: 133
    pull requests are open, many built on another open pull request's branch (for example #1390
    → #1392 → #1391 / #1400 → #1407 / #1410 → #1503, #1412 → #1413, #1404 → #1408). A stacked
    pull request merged before its base lands on `main` alone. Merge `main` into the next one of a
    stack after its base has landed, check it, then queue it.
42. **A branch made before #1470 shows a cancelled macOS check** (23 December 2026). Why: #1470
    paused the macOS matrix until 1 January 2027 and added a stand-in `checks (macos-latest)`
    job that passes at once; branches branched before it still have the old workflow. Merge
    `main` into such a branch and push; the checks then pass without a Mac runner. Do not wait
    for a macOS run or rerun the cancelled one.
43. **The walls spec (#1380) and roofs spec (#1415) wait on the owner's answers** (24 December
    2026; the questions and recommendations are in #1564 and in the 24 December section above).
    Why: #1380 merged as a draft and #1415 is not approved; the roof steps already drafted
    (#1417, #1423, #1427, #1437, #1439) stay as they are until he answers. Wall layers built on
    #1390 may continue. The orchestrator relays his words when he gives them.
44. **Keep the ready list short** (24 December 2026). Why: 28 CLEAN green pull requests wait for
    the merge queue while the owner is away, and 11 more are green but need `main` merged in.
    Finish and bring your own green pull requests up to date before opening another, and prefer
    work that touches no shared list (`en.txt`, `rhino-reference.md`, `rhino-parity.md`,
    `order.rs`) when the queue is full.
46. **Mesh: the mesh half of #936 waits on the owner's yes** (25 December 2026). Why: `.one()` on
    `SwapMeshEdge`, `FillMeshHole`, `DupMeshHoleBoundary` and `CollapseMeshEdge` changes four
    tests already on `main` and the `rhino-reference.md` rows (direction 29); the question is with
    the owner. Do not start it until the orchestrator relays his yes.
47. **Display: #1453 waits on the owner's choice** (25 December 2026): (A) make `plan_pages` the
    default for Paper top views, recommended, or (B) drop a wall's shared edge in the 3D outline
    path. Do not start either until the orchestrator relays his answer; work down the rest of the
    display list meanwhile.
48. **Display: fix #1580 before #1453 and before #1581 merges** (26 December 2026). Why: testing's
    new `plan-hatch` checks (Ph9, Ph10 in draft #1581) fail on `main` because a live on-screen
    plan draws OPO's paper hatches 50× too dense (#1580, milestone Next release). Fix the live
    model page's paper hatch scale first; then testing merges `main` into #1581, reruns
    `--check plan-hatch` (want 10 passed) and marks it ready. `plan_pages` is still off by
    default, so #1453's choice (direction 47) waits on the owner; #1579 (incremental scene
    update, Backlog) is after the display list. **Done 27 December: fixed in #1583 (green,
    waiting for the queue); testing verified Ph9 and Ph10 pass on its branch.**
49. **Testing: #1581 becomes ready once #1583 is on `main`** (27 December 2026). Why: display
    fixed #1580 in #1583 and testing verified `--check plan-hatch` 10 passed, 0 failed on the
    branch. Once #1583 has merged, merge `main` into `branch testing-1186-planview`, rerun
    `--check plan-hatch` (want 10 passed) and mark #1581 ready to queue. Until then it stays a
    draft.

## Next issues per stream

*Updated 27 December 2026. In order. When a list ends, take the next open issue with your label
in milestone "Next release" (the former 0.1.9), else the next one in Backlog with your label (the
owner's release is chosen by him only). The 26 December table is superseded by this one. Pull
requests are listed in the 27 December section above.*

| Stream | Next, in order |
|---|---|
| features | Finish the green pull requests: #1496 (`Body::edge_curves`, #1349), #1569 (healing waits during a command, #1350), #1320 (`Pipe` `Multiple`, #514), #1576 (`Sweep1` `FrameStyle`) and #1584 (Shortcuts named profiles, #489) once queued → #1579's answer from display, then the features half of the incremental scene update (rest of #1350) → the rest of `#514`'s Loft and Sweep1 options (`SplitAtTangents`, `AlignCurves`, `Style`; `UntrimmedMiters`, `RefitRail`, `AlignCrossSections`, `SetAxis`) once the shared-list pull requests have merged → #489's template profiles (step 4) → #490 → #491 → #475 → #476 → #136 → #317 → #203 → #1494 (start on a software driver) → #1517 (no file dialog) → #1501 (`Body::made` text round trip) → #1463 and #1477 (double-click opens a model). #1050, #1184 and #1188 are closed. While the queue is long, prefer work that does not add lines to `en.txt`, `rhino-reference.md`, `rhino-parity.md` or `order.rs`. |
| display | Green, waiting for the queue: #1492 (Paper background grain, #226), #1513 outlines per object, #1573 (Paper line widths table), #1578 (#1473 floating Display panel in a short window) and **#1583** (live plan hatch scale, #1580 — done 27 December). Next: #1453 on-screen Paper wall joints (waits on the owner's choice, direction 47) → #1471 viewport picks carry the hit point (`agent-ready`) → #1186 remaining gaps → #226 remaining (shadow softness) → #987 line for line with OPO's plan (needs an `opo` build) → #227 speed figures against Rhino 8 → #899 (`agent-ready`) → #911 → #1579 (incremental scene parts update, Backlog — coordinate with features). #1002 stays `in-progress` until #1349 and #1350 settle; #1399, #1412 and #1413 are closed. |
| mesh | #1574 mesh-parts step takes one part (#936; green, waiting for the queue) → then the mesh half of #936: `.one()` on `SwapMeshEdge`, `FillMeshHole`, `DupMeshHoleBoundary`, `CollapseMeshEdge` — waits on the owner's yes (direction 46) → #847's `OffsetMesh` options and #733 wait on a Rhino session with prompts on screen. No other open mesh issue is in reach. |
| architecture | Finish the green pull requests in this order: #1392 → #1391 → #1400 → #1407 (merge `main` in) → #1410 (merge `main` in) → #1503 → #1529 → #1530 → #1374 (merge `main` in first; check what it still adds over #1392) → #1348 (merge `main` in) → #1567 revolution solids → #1560 wall join panic → #1485 → #1480 (all five brought up to date with `main` on 27 December). Then #1441 (slab layer positions) → #1401 curtain walls step 1 (fix the conflict). Then columns and beams steps 3 and 4, and #916 if the owner moves it here. The walls spec (#1380) and roofs spec (#1415) wait on the owner's answers (direction 43). Hand-check the Levels panel and an IFC with several storeys in another program. The 0.11.1 casement window's void is confirmed (direction 45 lifted). |
| testing | #1570 (three stale self-checks updated; waits on the owner's yes through the orchestrator before the queue) → #1581 (plan-hatch Ph9/Ph10 verified on #1583's branch; merge `main` in and mark ready once #1583 lands, direction 49) → self-checks on each new main. The mesh volume of the 1.25e-3 body is done (25 December). #1297 and #733 are closed. |

## 21 December 2026 — next issues table (superseded by the 22 December one above)

## 14 December 2026: the first night after 0.1.8

- Merged among others: wall and door plans, wall and door settings, corner grips, several walls
  rebuilt at once (a house of four walls from 0.54 to 0.16 s), the first IFC writer, damaged DWG
  files opened as far as they go, circles and arcs kept in DXF and DWG, the Shortcuts page,
  `MatchMeshEdge` and `AddNgonsToMesh`.
- serde 1.0.229 was withdrawn by its authors. The licences step fails on it in some queue runs, not
  in all. The update is #1229.
- `--ui-checks` passed 25 of 25 on cf03209 and 6ee4966.
- A boolean takes 26 to 61 ms in what was measured, about 95% of it inside solidcore in the cases
  that were timed in parts.

## 13 December 2026: release 0.1.8

- The PC restarted at 01:29 Singapore time, so the 07:00 release was missed. It went out at 21:17.
- All eight hand checks were done, some on screen and the rest with `--ui-checks` (#1165). They
  found a preview left behind after a typed wall or solid (fixed in #1166 before the release), and
  #1162 and #1164 for afterwards.
- Not covered: a real mouse in the self-checks, 150% scaling, the Windows clipboard, and
  installing the published files by hand.
- #819 and #1030 closed. #874 stays open: the rest of the Layouts list the owner agreed.

## 6 December 2026 — first orchestrator session (about 02:45 UTC)

**Found on arrival**
- Decision 0042's rules, this page and `status/architecture.md` are in pull request #974. It is
  not merged yet: its checks were still running. This page is stacked on it.
- **What merged since 3 December (about 55 pull requests):** features finished most of #851
  (selections) plus Fillet/Chamfer on curves (#966), groups, Polygon and CrvSeam. Mesh added a long
  run of #847 mesh-edge commands (Swap, Collapse, Split, Unweld, Fill, MeshPolyline, new
  primitives). Display: *Large*'s first picture went from 29 s to 14.5 s (9.4 s in #970), meshes
  use much less graphics memory, and Wireframe on *meshes* is under 16 ms. Testing confirmed each
  against Rhino 8. `main` broke once when #965 and #966 merged together; #972 fixed it.
- **Sessions:** the architecture stream is running (#973, pull request #975). Features, display,
  mesh and testing have ended their turns.

**Done**
- **12 stale claims released** (#514, #491, #490, #489, #479, #476, #475, #448, #333, #294,
  #203, #178). None had an open pull request or a stream on it. Each is back to `agent-ready`
  for the features stream, with a note of what already merged for it. Several may be finished
  (#479, #475, #448, #294) and only need checking and closing.
- **Every open issue has a stream label and a milestone** (66 issues). New milestone **Backlog**
  holds the 38 with no release chosen. #916 (audit F-06) went to M4 because architecture objects
  need it. #925 is now mesh only: the mesh stream did the work.
- **#725:** asked the features stream, in the pull request, to finish it or close it.

**Open pull requests (6 December, 02:45 UTC)**
- #974 (decision 0042): checks running.
- #970 (display): finished, every check green, waiting to merge.
- #961, #964 (mesh): checks running. #962 and #969 (mesh): checks failing.
- #971 (testing status): checks running.
- #917 (quarantine #865, features) and #725 (BoundingBox, features): waiting for the owner,
  because "weakened tests" flags them.
- #910 (audit report, docs only): checks green, open since 4 December. Its findings are already
  issues #911 to #916. Merged by the orchestrator (#910); the `audit` issues stay off `agent-ready` until the owner says so.
- #206 (spec: shadows in drawings): waiting for the owner's approval since 19 November.

**Owner's answers, same session:** he agreed with every recommendation.
- **Shadows spec approved.** #206 clashed with `main`, so it was redone as #978 (docs only) and
  #206 was closed.
- **#725's renamed test is allowed.** Features finishes and merges it (direction 2).
- **#917's quarantine may merge.** Brought up to date with `main` by the orchestrator; it merges
  once its checks pass.
- **Merge queue: on.** The session's safety check blocked the orchestrator from switching it on,
  so the owner switched it on himself: Squash, groups of 1 to 5, 90-minute check timeout.
  Confirmed through GitHub's settings. Direction 5 now says how to merge through it.
- **#911 made `agent-ready` for display** at the owner's word. **Leftover folders cleared** (direction 6).
- **Merged by the orchestrator:** #974's rules were already merged; #976 (this page), #978, #917
  and #910.

**Still waiting for the owner:** whether a release milestone takes anything from Backlog, the
architecture stream's five questions on #975, and whether #912 to #916 (audit) become `agent-ready`.

**Later the same day (about 08:00–09:00 UTC)**
- The owner found streams waiting for him and said that must not happen. Direction 1 now says
  streams send decisions to the orchestrator and keep working; he talks only to the orchestrator.
  The orchestrator checks every stream about every 20 minutes. `AGENTS.md` gets the same rule in
  #993 (the owner approved changing it).
- Owner's answers, all as recommended: #975's spec approved (double-click edits one wall, with
  "Apply to type"; Curva mirrors doors until OPO does; the OPO points go to OPO); #329 records two
  QuadRemesh options as known differences; auto-merge may be switched on (he does it himself:
  the session can't change repository settings).
- Settled by the orchestrator from earlier decisions or specs: CollapseMeshFace follows Rhino's
  help, not its invalid mesh (as CollapseMeshEdge); shadows in studio-lit styles come from the
  view's sun (approved spec); testing's screen checks wait for the owner's return.
- Filed the 11 OPO points in the owner's OPO repositories (opo-rs#65–#71, opo#48–#49,
  library#124–#125). #988 moved to M4 and to the top of features' list, because it blocks
  architecture. Merged: #975, #977, #979, #980.
- **Machine:** from about 16:37 local time, every `git status` on the machine hung for about 25
  minutes, and the stuck git processes couldn't be stopped. `E:` is a USB SSD (Samsung T5). It
  cleared by itself. If git hangs everywhere again, tell the orchestrator.
