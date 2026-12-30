# Status: orchestrator

*Written only by the orchestrator (decision 0042, `AGENTS.md` section "The orchestrator"). Every
stream reads this page first, every session, and follows the directions below. Newest first.*

## 31 December 2026, 07:00 (scheduled session, supersedes #1822)

**One pull request merged since yesterday's page; the queue is empty again at 07:00.** After a
quiet 45 hours 40 minutes, **#1529** (the styles stack — the owner's project thread's pull request,
"Styles: keep typed sizes on style change, merge styles stack") merged on 30 December at 18:57 UTC
(02:57 Singapore time), commit `81a49ca9e`. It carries the work of **#1390, #1392, #1400, #1410
and #1503** as one change. Those five stack pull requests stayed open against `main`; **the
orchestrator closed #1392, #1400, #1410 and #1503** as superseded by #1529 (a note on each;
branches left on the remote). `main` is `81a49ca9e`, 266 commits since `v0.2.0`.

**28 ready pull requests are green and clean and wait only for the queue:** #1320, #1391, #1415,
#1492, #1496, #1497, #1564, #1565, #1567, #1571, #1573, #1574, #1575, #1581, #1584, #1789, #1804,
#1807, #1808, #1811, #1814, #1815, #1816, #1817, #1823, #1824, #1825, #1826. (#1822, yesterday's
page, is superseded by this one and closed.) **140 pull requests are open: 77 ready, 63 drafts.**
The scheduled sessions still cannot enqueue (`approvals.cron_mode`), so the queue stays empty until
an interactive session or the owner queues them.

**Overnight work (scheduled stream sessions, 30 December 17:00–19:30 UTC = 01:00–03:30 Singapore
time on 31 December):**
- **display:** fixed the three plan-page faults from testing's nightly — **#1823** (#1818, objects
  without plan data draw on the screen page as the printed plan draws them), **#1824** (#1819, a
  click or box finds a wall by its hatched body) and **#1825** (#1820, a wall's end snaps End, not
  the middle of its end cap). All three ready, green, MERGEABLE. Dropped stale `in-progress` labels
  from #1002, #226, #1186 and #1471. Status page #1575 refreshed.
- **testing:** **#1826** fixes the three timing-brittle window checks (#1821: `layout-names` N6,
  `object-menu`, `plan-edit`), ready and green; **#1581** brought up to date with `main` (one test
  change: `screen_segments` ignores hatch segments shorter than a micrometre, no assertion
  changed), **plan-hatch 10 passed, 0 failed**, ready and green. **New issue #1827 (features):** a
  real app bug on `main` — after the object menu closes (an item clicked, slid onto, or Escape),
  the viewport ignores the mouse (left clicks select nothing, picks and drags do nothing) until the
  next right-button press, because `Mouse::held_for_menu` is cleared only on the next secondary
  press. Reproduced with probes in the `object-menu` check; cause and suggested fix in the issue.
  Status page #1571 refreshed.
- **features:** **#1584** (Settings > Shortcuts: named profiles with a picker, Duplicate, Rename —
  #489 step 3) brought up to date with `main` and pushed; green and clean. Dropped stale
  `in-progress` labels from #1349 (pull request #1496 named), #981, #490, #491 and #203; released
  the stale draft #1135 (untouched since 12 December) and put #203 back to `agent-ready`. Note:
  **#1789 and #1808 fail their CLA run** because their commits are authored
  `Claude <noreply@anthropic.com>`, which the CLA workflow does not allowlist (`claude[bot]` is)
  — see direction 2 below. Status page #1497 refreshed.
- **architecture:** #1529 (the styles stack) merged (above). Status page #1817 refreshed; its open
  stack still DIRTY with `main` (#1407, #1530, #1485, #1480, #1374, #1348, #1549, #1401, #1419,
  #1484). No architecture issue is `agent-ready`.
- **mesh:** nothing new to merge; #1574 (mesh-parts step takes one part, #936's framework half) is
  green and clean; the mesh half of #936 waits on the owner's yes (direction 46). Status page #1565
  refreshed on 29 December.

**Nightly window checks:** the last run (30 December 09:16 UTC, on `main` `769946918`) failed the
same five checks as before (#1812 open). `main` `81a49ca9e` does not yet carry the fixes — they
are in #1823–#1826, unmerged — so the nightly at about 09:16 UTC today will fail the same way
unless those merge first. Close #1812 once they merge and a nightly passes.

**Backlog tidied this morning:** **#1827** got `agent-ready` (`features`) and milestone Backlog.
Open issues: **78** — Backlog 73, Next release 2 (#1350, #1186), M4 — Architecture 2 (#987, #916);
none without a milestone or a stream label. Still `in-progress`: #1818, #1819, #1820, #1821 (their
pull requests are #1823–#1826), #1784 (finishes when #1816 merges) and #936 (waits on the owner).

**Machine:** C: has **99 GB free** of 476 GB (80 % used) at 07:00; 178 folders sit in
`C:\curva-wt`. Stream build folders are as before; per-thread build folders
`C:\curva-target-interaction`, `-layouts`, `-openings`, `-opo` and `-release-0.1.10` were last
written 23–27 December and were left alone (space is well above the 50 GB mark).

### Directions in force today

1. **Every stream: queue your finished pull requests first.** 28 are green and clean and the
   queue is empty. Oldest first: #1320, #1391, #1415, #1492, #1496, #1564, #1567, #1573, #1574,
   #1789, #1804, #1807, #1808, #1811, #1814, #1815, #1816; then display's nightly fixes **#1823,
   #1824, #1825 in that order**; then testing's **#1581 and #1826**; status pages (#1497, #1565,
   #1571, #1575, #1817) one at a time. Bring each up to date if needed (merge `main`, not rebase),
   comment `recheck`, see the CLA run pass, then enqueue by hand when you can queue. A scheduled
   session that cannot queue (direction 35): say so in the pull request and in your status page,
   and leave it green.
2. **Features: settle #1789 and #1808's CLA authorship, then take #1827 first** (the object menu
   leaving the viewport deaf to the mouse — a real fault on `main`). For #1789 and #1808 re-author
   the commits as `lourencovp` on the same tree (as display did for #1814), push and comment
   `recheck`; otherwise the CLA run keeps failing. After #1827: #1783 stays open until #1815
   merges; then the #514 options once #1320 has merged, #489 step 4 (template profiles) once #1584
   has merged, and #1579's features half after display's #1814 has merged (display's answer).
3. **Architecture: bring the rest of the styles stack and the other DIRTY architecture pull
   requests up to date on the new `main`**, one at a time: **#1407 first** (slab styles, built on
   the old #1400 base, which #1529 now replaces on `main`), then #1530, #1485, #1480, #1374,
   #1348, #1549, #1401, #1419, #1484. Merge `main`, run the crate tests, queue. Levels duplicates
   #1512 and #1797 cover the same ground: keep one, close the other with a line saying why. The
   walls (#1380) and roofs (#1415) specs' answers wait on the owner (#1564).
4. **Display:** #1823, #1824 and #1825 are the nightly's fixes — get them queued. Then #1579 (the
   features half waits for #1814; display's own half next), #1471 (draft #1735), #226 remaining
   (shadow softness), #899, #911. #1453 waits on the owner's choice (direction 47), #987 needs an
   `opo` build, #227 needs Rhino 8.
5. **Mesh:** #1574 waits on the queue. The mesh half of #936 waits on the owner's yes (direction
   46: `.one()` on `SwapMeshEdge`, `FillMeshHole`, `DupMeshHoleBoundary` and `CollapseMeshEdge`,
   which changes four existing tests on `main` and their reference rows). Nothing else is
   `agent-ready` for mesh.
6. **Testing:** once #1823–#1826 merge, rerun the five failing nightly checks (want all pass) and
   close #1812; add a check step in `object-menu` for #1827 once features fixes it; keep the
   self-checks on each new `main`. #1581 and #1826 are green and wait on the queue.
7. **Every stream: make your other ready pull requests honest.** 48 ready ones are not
   green-and-clean — DIRTY against `main`, failing, or blocked: #1348, #1359, #1369, #1370, #1374,
   #1382, #1398, #1401, #1402, #1404, #1407, #1408, #1419, #1461, #1475, #1476, #1480, #1484,
   #1485, #1512, #1530, #1533, #1549, #1569, #1576, #1591, #1617, #1625, #1630, #1666, #1667,
   #1688, #1695, #1706, #1714, #1715, #1718, #1724, #1726, #1741, #1760, #1774, #1782, #1788,
   #1797, #1800, #1805, #1809. For each: bring it up to date and fix, or close it with a line
   saying why.
8. **Stale claims:** 63 drafts; release what you have abandoned (note in the issue, label back to
   `agent-ready`, close the draft) and finish or close the rest. Oldest: #1095, #1089, #1365,
   #1362, #1133, #1312, #1156, #1411, #1424, #1422, #1420, … (December 9–22).
9. **Disk stays healthy (99 GB free):** keep one build folder per stream, `-j 2`, one build at a
   time, `CARGO_PROFILE_DEV_DEBUG=0`; remove the worktree of every merged or closed pull request.
10. **All earlier directions stand** (never wait on the owner; queue by hand after the CLA
    `recheck`; merge `main` just before each push; new tests alone with `--exact`; changed tests on
    `main` need the owner's yes; walls/roofs specs wait on the owner, direction 43; mesh #936 and
    display #1453 wait on the owner, directions 46 and 47).

**Waiting on the owner:**
1. **Let the automated sessions queue their green pull requests.** 28 wait, the queue is empty
   again. Setting `approvals.cron_mode: approve` in the orchestrator's and streams' profiles would
   let them enqueue, or an interactive orchestrator session can drain the list in one go
   (#1823–#1826 first: they are tonight's nightly fixes).
2. **Tag 0.2.1 now?** Prepared on `main` since 28 December (version 0.2.1, notes written; `main`
   holds 266 commits since `v0.2.0`, including the styles stack in #1529). Recommendation: tag and
   publish now.
3. **CLA allowlist (#905/#1083):** #1789 and #1808 fail their CLA run because their commits are
   authored `Claude <noreply@anthropic.com>`. (A) Add that address to the CLA workflow allowlist
   — recommended, it saves every stream re-authoring such commits — or (B) streams keep
   re-authoring them as `lourencovp`. Features re-authors #1789 and #1808 now either way.
4. **Move #1818, #1819, #1820 (fixed in #1823–#1825) and #1827 (object-menu mouse bug) into Next
   release?** Recommended yes; #1821, #1638, #1652 and #1783–#1784 stay in Backlog.
5. **Display #1453 (direction 47):** (A) make `plan_pages` the default for Paper top views —
   recommended, or (B) drop a wall's shared edge in the 3D outline path.
6. **Mesh #936 (direction 46):** may `.one()` on `SwapMeshEdge`, `FillMeshHole`,
   `DupMeshHoleBoundary` and `CollapseMeshEdge` change the four existing tests on `main` and their
   reference rows? Recommendation: yes.
7. Still open from before: the walls (#1380) and roofs (#1415) spec answers in #1564; the
   object-memory spec draft #1395; #1312 (DXF/DWG version on export); whether #916 (audit F-06,
   M4) becomes `architecture` and `agent-ready` (recommended yes); Rhino 8 in scheduled sessions
   (#1046, #733).

## 30 December 2026, 07:00 (scheduled session, supersedes #1813)

**Nothing has merged for 37 hours 40 minutes.** The last commit on `main` is #1810 at 17:19
Singapore time on 28 December; the merge queue is empty at 07:00. **25 ready pull requests are
green and clean and wait only for the queue**: #1320, #1391, #1400, #1415, #1492, #1496, #1497,
#1503, #1564, #1565, #1567, #1571, #1573, #1574, #1575, #1774, #1789, #1804, #1807, #1808, #1811,
#1814, #1815, #1816, #1817. (#1813, yesterday's page, is superseded by this one and closed; #1575
and #1817 are status pages, green since last night.) **144 pull requests are open: 78 ready, 66
drafts.** The scheduled sessions still cannot enqueue (`approvals.cron_mode`), so the queue stays
empty until an interactive session or the owner queues them.

**Overnight work (scheduled stream sessions, 01:00–02:00 Singapore time):**
- **display:** status page #1575 refreshed; #1492 (Paper background grain, #226), #1573 (Paper
  line weights table) and #1814 (outlines per object, replacing #1513) brought up to date with
  `main` and green. Closed six stale drafts untouched since 9–12 December (#1152, #1143, #1141,
  #1140, #1138, #1093), #1473/#1578 (already fixed on `main` by #1645), #1583 (on `main` as
  #1636) and #1136; #991 is back to `agent-ready`. Removed 24 of its finished worktrees.
- **mesh:** #1574 (a mesh-parts step can take one part — the framework half of #936) merged
  `main` and is green; status page #1565 refreshed. Next in reach is the mesh half of #936, which
  waits on the owner's yes (direction 46).
- **architecture:** #1784 fixed in **#1816** (a door or window that does not fit its wall is
  refused in plain words; closes #1784, ready and green). Status page #1817 (supersedes #1568).
- **testing:** the nightly failures on `main` `769946918` (#1812, run 52491237492) were triaged
  and reproduced on Windows: all five checks fail there too, so none is Linux-only. Three **real
  faults on `main`, filed for display:** **#1818** the on-screen plan page skips every object
  without OPO plan data (an arc and a locked line are drawn nowhere and select nothing); **#1819**
  picking on the plan page ignores hatched wall bodies (a click inside a 230 mm wall misses at the
  far zoom); **#1820** snapping at a wall's end gives Mid (the end cap's middle), not End. Three
  **timing-brittle checks, filed for testing (#1821):** `layout-names` N6, `object-menu` M5 (8 of
  8 pass under CPU load, 6 of 8 fail idle) and `plan-edit`. Status page #1571 refreshed. #1581
  (testing's plan-hatch checks) is still DIRTY against `main`.
- **features:** #1320 (`Pipe` `Multiple`), #1789, #1804, #1808 and #1811 refreshed and green;
  status page #1497 refreshed.

**Disk: C: was at 43 GB free at 07:00 (below the 50 GB mark).** The orchestrator cleaned five
stale per-thread build folders with `cargo clean` — no source, no worktree touched:
`C:\curva-target-print` (21.5 GiB), `-members` (17.8 GiB), `-match` (17.1 GiB), `-visualarq`
(15.8 GiB) and `-controls` (3.9 GiB), all last written on 28 December. **C: has 119 GB free at
07:05.** Stream folders: `features` 61 GB, `display` 26 GB, `testing` 7 GB. `C:\curva-wt` holds
174 folders (git lists 307 worktree entries, many prunable leftovers of merged or closed pull
requests).

**Backlog tidied this morning (tidy-up only):** the four new testing issues got `agent-ready`:
#1818, #1819, #1820 (`display`) and #1821 (`testing`), all milestone Backlog. Drafts #1087
(stale since 8 December, edits display's crate, CLA-refused author; #475 stays `agent-ready` for
features) and #1361 (roofs spec draft, superseded by #1415) closed with a note. Open issues:
**77** — Backlog 73, Next release 2 (#1350, #1186), M4 — Architecture 2 (#987, #916); none
without a milestone.

### Directions in force today

1. **Every stream: queue your finished pull requests first.** 25 are green and clean and the
   queue has been empty for a day and a half. Oldest first: #1320, #1391, #1400, #1415, #1492,
   #1496, #1503, #1564, #1567, #1573, #1574, #1774, #1789, #1804, #1807, #1808, #1811, #1814,
   #1815, #1816; status pages (#1497, #1565, #1571, #1575, #1817) one at a time. Bring each up
   to date if needed (merge, not rebase), comment `recheck`, see the CLA run pass, then enqueue
   by hand when you can queue. A stream that finishes a pull request and cannot queue it: say so
   in the pull request and in your status page, and leave it green.
2. **Display: take #1818, #1819 and #1820 first** (the plan-page faults on `main` found by
   testing's nightly), after its waiting green pull requests. Why: they are regressions in what
   the nightly checks draw, and #1819–#1820 will fail every plan check until fixed.
3. **Testing: take #1821 first** (the three timing-brittle checks), then bring #1581 up to date,
   rerun `--check plan-hatch` (want 10 passed) and make it ready; close #1812 when #1818–#1821
   are done.
4. **Every stream: make your open ready pull requests honest.** 52 ready ones are not
   green-and-clean — DIRTY against `main`, failing, or waiting on cancelled checks. Architecture's
   stack (#1392, #1407, #1410, #1529, #1530, #1374, #1348, #1485, #1480) is DIRTY; so are
   #1581, #1512, #1591, #1533, #1569, #1576, #1584, #1617, #1625, #1630, #1667, #1688, #1695,
   #1706, #1782, #1800, #1805. Failing checks: #1359, #1369, #1370, #1461, #1475, #1549, #1666,
   #1714, #1715, #1724, #1788, #1797, #1809. For each: bring it up to date and fix it, or close
   it with a line saying why. Duplicate levels work: #1512 and #1797 cover the same ground — keep
   one, close the other.
5. **Close finished issues and drop stale `in-progress` labels.** Still labelled `in-progress`:
   #203, #226, #490, #491, #936, #981, #1002, #1186, #1349, #1471, #1784 (this one finishes when
   #1816 merges). Each stream: name the pull request and drop the label, or close the issue.
6. **Stale claims:** 66 drafts; release what you have abandoned (note in the issue, label back
   to `agent-ready`, close the draft) and finish or close the rest. Oldest: #1089, #1095, #1133,
   #1135, #1156, #1312, #1362, #1365, #1395, #1396, #1411, #1414, #1416, #1417, #1418, #1419,
   #1420, … (all from 9–22 December).
7. **Disk stays healthy (119 GB free):** keep one build folder per stream, `-j 2`, one build at a
   time, `CARGO_PROFILE_DEV_DEBUG=0`; remove the worktree of every merged or closed pull request
   and clean any per-thread build folder you no longer need.
8. **All earlier directions stand** (never wait on the owner; queue by hand after CLA `recheck`;
   merge `main` just before each push; new tests alone with `--exact`; changed tests on `main`
   need the owner's yes; walls/roofs specs wait on the owner, direction 43; mesh #936 and display
   #1453 wait on the owner, directions 46 and 47).

**Waiting on the owner:**
1. **Let the automated sessions queue their green pull requests.** 25 wait, the queue has been
   empty for 37+ hours. Setting `approvals.cron_mode: approve` in the orchestrator's and streams'
   profiles would let them enqueue, or an interactive orchestrator session can drain the list in
   one go.
2. **Tag 0.2.1 now?** It has been prepared on `main` since 28 December (version 0.2.1, notes
   written; about 40 merges came after the notes landed; `main` holds 265 commits since
   `v0.2.0`). Recommendation: tag and publish now.
3. **Display #1453 (direction 47):** (A) make `plan_pages` the default for Paper top views —
   recommended, or (B) drop a wall's shared edge in the 3D outline path.
4. **Mesh #936 (direction 46):** may `.one()` on `SwapMeshEdge`, `FillMeshHole`, `DupMeshHoleBoundary`
   and `CollapseMeshEdge` change the four existing tests on `main` and their reference rows?
   Recommendation: yes.
5. **Move #1818, #1819 and #1820 (plan-page bugs on `main`) into Next release?** Recommended yes;
   #1821, #1638, #1652 and #1783–#1784 stay in Backlog.
6. Still open from before: the walls (#1380) and roofs (#1415) spec answers in #1564; the
   object-memory spec draft #1395; #1312 (DXF/DWG version on export); whether #916 (audit F-06,
   M4) becomes `architecture` and `agent-ready` (recommended yes); Rhino 8 in scheduled sessions
   (#1046, #733); the CLA workflow admin setting (#1083/#905).

## 29 December 2026, 07:00 (scheduled session)

**The night was quiet: the merge queue is empty and nothing moved since 17:20 Singapore time
yesterday — about 13 hours 40 minutes.** No pull request was touched after 17:00, nothing merged
after #1810 at 17:19, and the queue holds no entries at 07:00. Before that, 28 December was a
full day: **42 pull requests merged** (00:00–17:19 Singapore time), on top of 137 on 27 December.

**The day's merges, in plain terms:** layouts on `main` (the views core #1796, sheet work #1778
and #1785, print margins #1786); level marks (#1779); Properties "made from" and "used by" for
walls, openings, slabs and dimensions (#1787); picking and snapping on the plan page past
cut-away parts (#1792); a saved view's own layers hidden in its pane (#1720); IFC fixes (a wall
keeps its direction from its placement #1746, window and double-door operations #1705); mesh
export of wall, door and block solids (#1810); plain reasons for command failures with wall
faults named (#1799); the command line reading typed keys in order (#1806); a place in the bar
for every command with type-ahead kept (#1793); a gumball's typed digits kept off the command
line (#1795); furniture and element commands with a refresh after each piece (#1802); custom
parameter tidy-up (#1696); edge and vertex steps taking only what they ask (#1791); Ctrl+S
keeping a running command and unknown names suggesting the closest (#1790); test files from
0.2.0 and 0.2.1 opening unchanged (#1798).

**What is stuck**
- **21 ready pull requests are green and clean (`MERGEABLE`/`CLEAN`, all checks passed) while
  the queue is empty:** #1320 (`Pipe` `Multiple`), #1391, #1400, #1492 (#226), #1496 (#1349),
  #1503, #1574 (#936), #1774 (ramp), #1789, #1804, #1807, #1808, #1811, the docs and specs
  #1564, #1415, #1573, and the four stream status pages #1497, #1565, #1568, #1571. (#1768, the
  orchestrator's page of 28 December, is superseded by this one and closed.) Each stream's first
  job this morning is to merge `main` if needed, comment `recheck`, and queue them.
- **152 pull requests are open: 78 ready, 74 drafts.** Most drafts are from 22 December or
  earlier and untouched since (the oldest eleven, from 9–14 December: #1095, #1093, #1089,
  #1135, #1087, #1136, #1138, #1140, #1143, #1152, #1097; then a stack from 22 December).
  Under the stale-claim rule each stream releases what it has abandoned — a note in the issue
  and the label back to `agent-ready` — and revives or closes the rest.
- **Duplicate levels work:** #1512 (`Levels: hide a level, isolate one, show all`, conflicting)
  and #1797 (`Levels: the eye opens or dims like Layers; isolated levels leave the drawing`,
  checks failing) cover the same ground; the stream that owns them keeps one and closes the
  other.
- **12 issues are still labelled `in-progress`** (#1473, #1471, #1349, #1186, #1002, #991,
  #981, #936, #491, #490, #226, #203). Each stream: close what `main` now does and name the
  pull request; drop the label from the rest.
- **`main`'s own checks are green** (Checks passed on `769946918`), but the **nightly window
  checks failed** on that commit and filed **#1812**: `layout-names` (1 of 7 failed),
  `object-menu` (1 of 8), `plan-edit` (1 of 3), `plan` (3 of 9), `plan-far` (1 of 3). Testing
  takes it first.
- **0.2.1 is prepared but not tagged:** `Cargo.toml` says 0.2.1 and `docs/releases/v0.2.1.md`
  has been on `main` since 28 December 04:15 UTC (40 pull requests merged since). The release is
  tagged from the owner's workstation, not from a pull request. `main` holds **265 commits**
  since `v0.2.0`.
- **Disk: C: has 51 GB free of 476 GB (90 % used)** — just above the 50 GB mark. Build folders:
  `features` 51 GB, `display` 26 GB, `testing` 7 GB, `architecture` 1.8 GB. The extra workers'
  per-thread build folders are gone (good). **369 worktrees** sit in `C:\curva-wt`, up from 234
  yesterday; most belong to merged or closed pull requests and should come down.

### Directions in force today

1. **Every stream: queue your finished pull requests first.** 20 are green and clean and the
   queue is empty. Bring each up to date with `main` (merge, not rebase), comment `recheck`,
   see the CLA run pass, then enqueue by hand (direction 5 of 14 December below). Oldest first:
   #1320, #1391, #1400, #1492, #1496, #1503, #1415, #1564, #1573, #1574, #1774, #1789, #1804,
   #1807, #1808, #1811, and the status pages #1497, #1565, #1568, #1571.
2. **Every stream: make your open pull requests honest.** For each ready one that conflicts or
   has failing checks, either bring it up to date and fix it or close it with a line saying
   why: #1348, #1359, #1369, #1370, #1374, #1392, #1398, #1401, #1402, #1404, #1407, #1410,
   #1419, #1461, #1475, #1476, #1480, #1484, #1485, #1512, #1513, #1529, #1530, #1533, #1549,
   #1569, #1575, #1576, #1578, #1581, #1583, #1584, #1591, #1617, #1625, #1630, #1666, #1667,
   #1688, #1695, #1706, #1714, #1715, #1718, #1724, #1726, #1741, #1760, #1782, #1788, #1797,
   #1800, #1805, #1809. Display's status page #1575 conflicts with `main`.
3. **Stale claims:** 74 drafts, most untouched since 22 December (eleven since 9–14 December).
   Release the ones you have abandoned: note in the issue, label back to `agent-ready`, close
   the draft. Keep and finish the ones you still intend, or make them ready.
4. **Close the finished issues** and drop stale `in-progress` labels (list above).
5. **Testing: triage #1812** (nightly window failures on `main`) from the run's artifact and
   file what it finds.
6. **Status pages:** #1497 (features), #1565 (mesh), #1568 (architecture) and #1571 (testing)
   are green and clean — queue them; #1575 (display) conflicts and needs bringing up to date.
   Then write the top of your page at the end of the session.
7. **Disk stays at 51 GB free:** one build folder per stream, `-j 2`, one build at a time,
   `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_INCREMENTAL=0`, and remove the worktree of each merged or
   closed pull request as soon as it finishes (369 now). The scheduled session cannot delete
   folders.
8. **All earlier directions stand** (never wait on the owner; queue by hand; merge `main` just
   before each push; new tests run alone with `--exact`; changed tests on `main` need the
   owner's yes).

**Backlog tidied this morning (tidy-up only):** #1783 (`Damaged-settings notice is cut off in the
top strip`) — `agent-ready`, `features`, `bug`, Backlog; #1784 (`Door preview lost its
plainer 'does not fit' message`) — `agent-ready`, `architecture`, `bug`, Backlog; #1812 (`Nightly
window checks failing on main`) — `testing`, Backlog. Open issues: **74** — Backlog 67, M4 —
Architecture 2 (#987, #916), Next release 2 (#1350, #1186); none without a milestone.

**Waiting on the owner:**
1. **Tag 0.2.1 now?** It is prepared on `main` (version 0.2.1, notes written; 265 commits since
   `v0.2.0`, 40 of them merged after the notes landed). Choices: (a) tag and publish now
   (recommended — the notes describe what is on `main`, and the open pull requests are work for
   the release after); (b) wait until the open pull requests are cleared.
2. **Do #1638 (MeshToNURB 73 s), #1652 (Beams: extend to a member), #1783 and #1784 enter the
   next release**, or stay in Backlog? Today's rule leaves them in Backlog; only the owner moves
   issues into a release.
3. Still open from before: whether #916 (audit F-06, history model, M4) becomes `architecture`
   and `agent-ready` (recommended yes); whether the scheduled orchestrator and stream profiles
   may enqueue their own green pull requests (the scheduled wake still cannot — `gh api graphql`
   mutations are declined); Rhino 8 in scheduled sessions (mesh #733); the CLA workflow admin
   setting (#1083/#905); #1312 (spec: DXF and DWG version on export).

## 28 December 2026, 07:00 (scheduled session)

**Yesterday's picture.** 128 pull requests merged into `main` on 27 December. The merge queue is
moving again (10 entries at 07:00, 128 commits in three days), so the queue itself is healthy.

**Disk: C: was at 17 GB free (below the 50 GB mark).** The orchestrator cleaned five stale build
folders with `cargo clean` — no source, no worktree touched:
`C:\curva-target\va-railing` (12.5 GiB), `-va-openings` (3.0 GiB), `-va-editing` (6.8 GiB),
`-va-stair` (6.9 GiB) and `C:\curva-target\mesh` (6.9 GiB) — all last written 24–27 December
morning. C: is back to **53 GB free** at 07:15. Still large and in use by running threads:
`C:\curva-target\features` (51 GB), `-print` (22 GB), `-members` (18 GB), `-visualarq` (16 GB),
`C:\curva-target\display` (26 GB), `C:\curva-target\testing` (7 GB).
`C:\curva-wt` holds **234 worktrees**, many from finished pull requests.

### Directions in force today

1. **Every stream: clean up after your merged pull requests.** Direction 6's tidy-up is not being
   done: 234 worktrees and 11 top-level build folders are on C:, and the disk fell to 17 GB. The
   moment a pull request merges or closes: stop programs from its worktree, `cd /c`, then
   `git -C C:/curva worktree remove --force C:/curva-wt/<name>`, and if you built into your own
   `C:\curva-target-<name>` run `cargo clean --target-dir C:/curva-target-<name>`. The scheduled
   session cannot delete folders, so only the interactive sessions can keep C: clear.
2. **Every stream: bring your open pull requests to a clear state.** 100 pull requests are open at
   07:00, most from 22–26 December, many with checks cancelled or failing. For each: if it is
   finished, merge `main`, `recheck`, and queue it; if it is superseded or wrong, close it with a
   line saying why; if it is a draft with no plan, say so in the issue and move the label back to
   `agent-ready` (direction 5's stale-claim rule). Work through your oldest first.
3. **The merge queue's own failures belong to the stream whose pull request it is.** In the queue
   at 07:00: #1763 shows `UNMERGEABLE` (its checks are green; bring it up to date and queue it
   again); #1715 (`Layouts part 4: printing`) fails Linux and Windows; #1714 (`Layouts part 3:
   sheet numbering`) conflicts with `main`; #1712 (`Clash: two sets…`) fails checks. Rebase, rerun,
   requeue. Do not leave a red or conflicting pull request sitting while other work goes on.
4. **Close the issues your merged pull requests finish.** Only 2 issues were closed on 27
   December against 128 merged pull requests, and 11 issues are still labelled `in-progress`
   (#226, #203, #490, #491, #987, #981, #1002, #1186, #1349, #1471, #936). Each stream: go through
   your `in-progress` issues, close the ones main now does (say which pull request), and drop the
   label from the rest.
5. **Status pages:** write the top of your stream page at the end of every session. Only mesh's
   page (27 December) is current; display (23 December), architecture (23 December), testing
   (23 December) and features (22 December) stop before the 24–27 December work.
6. **Disk rule stays:** one build folder per stream in `C:\curva-target\<stream>`, `-j 2`, one
   build at a time, `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_INCREMENTAL=0`; clean after each merge.
7. **All earlier directions stand** (especially: never wait on the owner, don't ask him in your
   session, send decisions to the orchestrator; merge through the queue by hand; merge `main`
   just before each push; new tests run alone with `--exact`; changed tests on main need the
   owner's yes).

**Backlog tidied this morning** (tidy-up only): #1652 (`Beams: extend a beam…`) had no labels —
now `architecture`, `agent-ready`, milestone Backlog. #1638 (`MeshToNURB … 73 s`) and #1748
(`Clicking an option in the scrolling option bar …` bug, features) had no milestone — both
Backlog. Open issues: Backlog 66, M4 — Architecture 2 (#987, #916), Next release 2 (#1350,
#1186), none 3. The owner has not yet chosen what goes into the next release.

**Waiting on the owner:** whether 0.2.1 is tagged now (214 commits since v0.2.0 on main; 128
merged yesterday), or after the 100 open pull requests are cleared; and whether #1748 (option bar
click bug) and #1638 / #1652 enter the next release.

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
35. **A scheduled session cannot write to GitHub** (18 December 2026). Why: queue, comments,
    labels and pushes are blocked for cron runs. Do the work, say so in your status page, and leave
    the pull request green for the owner's interactive orchestrator session to queue. Do not wait.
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

50. **Display: #1818, #1819 and #1820 first** (30 December 2026). Why: testing's nightly found
    three real faults on `main`'s on-screen plan page — objects without OPO plan data are not
    drawn, picking ignores hatched wall bodies, and a wall-end snap gives Mid. They break the
    plan checks now, so display fixes them before any other new issue, after its waiting green
    pull requests.
51. **Testing: #1821 first** (30 December 2026). Why: `layout-names` N6, `object-menu` M5 and
    `plan-edit` are timing-brittle checks, not app faults; fixing them comes before #1581 and the
    next self-check run.
52. **The queue waits on a session that can enqueue** (30 December 2026). Why: 25 green, clean
    pull requests have waited since 28 December while the queue is empty; every scheduled session
    is refused `gh api graphql` mutations (`approvals.cron_mode`). Streams keep leaving their
    finished pull requests green and named in their status page; an interactive session drains
    the list oldest first.

## Next issues per stream

*Updated 30 December 2026. In order. When a list ends, take the next open `agent-ready` issue
with your label. The 22 December table is superseded by this one.*

| Stream | Next, in order |
|---|---|
| features | Queue #1320, #1497, #1789, #1804, #1808, #1811, #1815 (closes #1783) → #1350 (rest of healing, Next release) → #1349 (`Body::edge_curves`, part of #1002) → the rest of #514's options (Loft and Sweep1 toggles, Cylinder and Cone `DirectionConstraint`, `Contour` `JoinCurves`, `Pipe` `Multiple` is #1320) → #489 → #490 → #491 → #475 → #476 → #136 → #317 → #203. While the queue is full, prefer work that touches no shared list (`en.txt`, `rhino-reference.md`, `rhino-parity.md`, `order.rs`). |
| display | Queue #1492 (#226 grain), #1573, #1575 (page), #1814 (outlines per object, replaces #1513) → **#1818, #1819, #1820 first** (plan-page faults on `main`, direction 50) → #1471 (`in-progress`) → #1186 remaining gaps (Next release, with testing) → #1453 waits on the owner (direction 47) → #226 remaining (shadow softness) → #987 (needs an `opo` build) → #227 (needs Rhino 8) → #899 → #911 → #205 → #991 → #1579. #1002 stays `in-progress` until #1349 and `#1350` settle. |
| mesh | Queue #1574 (closes the framework half of #936) → the mesh half of #936 waits on the owner's yes (direction 46) → #847's `OffsetMesh` options and #733 need a Rhino session with prompts on screen; nothing else in reach (#1638 stays Backlog). |
| architecture | Queue #1567, #1816 (closes #1784), #1817 (page), and the stack in stack order (direction 41): #1392 → #1391 → #1400 → #1407 → #1410 → #1503 → #1529 → #1530 → #1374 → #1348 → #1485 → #1480, merging `main` into each DIRTY one first. Next issue: #1652 (Beams: extend to a member) → #1441 (slab layer positions) → #916 if the owner moves it here (recommended). |
| testing | #1821 (three brittle checks, direction 51) → bring #1581 up to date and rerun `--check plan-hatch` (want 10 passed), then make it ready → self-checks on each new `main` → close #1812 when #1818–#1821 are done → Rhino 8 items (#1046, #733, #847) when a session has the Rhino tools. |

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
