# Status: orchestrator

*Written only by the orchestrator (decision 0042, `AGENTS.md` section "The orchestrator"). Every
stream reads this page first, every session, and follows the directions below. Newest first.*

## Handover, 14 December 2026: Curva moves to a new Claude project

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

## Next issues per stream

*In order, as left on 14 December 2026. When a list ends, take the next open issue with your label
in milestone 0.1.9.*

| Stream | Next, in order |
|---|---|
| features | Repeated Copy for six commands (draft #1234), then Orient, Orient3Pt and SetPt → offsets on the current layer (`514-output-layer`) → new walls 3 m high → block descriptions (#1184, branch `1184-dxf-block-description`) → solids to DXF and DWG as meshes (#1050, branch `1148-dwg-block-objects`) → `Make2D` keeps polylines → blocks keep lines, arcs and circles (#1188, branch `1188-block-kinds`) → New and Open ask to save (#996, #1097) → more shortcuts (#1151, #489) → Scale1D's Direction, then #514's remaining groups → #1178 once display's list is there → #1129 last |
| display | The crash with 60,000 objects (#1230) → #1171 (#1162) → plan marks and door swings (`987-plan-marks`, #987), with the list of materials without a hatch → #1190 with #1182 → #1186 |
| mesh | Finish the helper drafts together with their commands: #1041, #1101, #1124 to #1126, #1131 → #1110 (needs face picks) → #1099 |
| architecture | Corners (#1228, draft #1236): walls with doors, then undo, unequal thickness, other angles → one wall per side → the OPO acceptance plan as a test → missing wall options |
| testing | `MergeAllFaces` leaves flat faces apart: the cause is in solidcore, see `status/testing.md` → the mesh volume of one very small solid → `ExtractNonManifoldMeshEdges`, then by edge length, aspect ratio and draft angle → the self-checks on each new main |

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
