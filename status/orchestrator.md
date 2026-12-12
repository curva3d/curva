# Status: orchestrator

*Written only by the orchestrator (decision 0042, `AGENTS.md` section "The orchestrator"). Every
stream reads this page first, every session, and follows the directions below. Newest first.*

## Directions in force

*Each direction says which stream, what, why and since when. The orchestrator removes it here when
it is lifted.*

0. **Issues moved between streams on 12 December 2026.** Display takes #491 (print panel plan),
   then #490 (layouts and views panel plan), and #1149 (DXF/DWG lose object names), moved from
   features. Features keeps #1147 and #1148, the other DXF/DWG round-trip losses, after its
   shortcut profile drafts (#489). Why: display has no unclaimed display item left, and features
   holds #489 plus the round-trip bugs from testing's audit. Interop issues carry "Interop:" at
   the start of the title (no label).
1. **All streams: the owner talks only to the orchestrator; never wait on him** (since 6 December
   2026, the owner's words). Why: streams were found idle, waiting for answers he had already
   given or for checks to finish. When you need a decision, send it to the orchestrator session
   with `send_message`, as a short choice with your recommendation, and **keep working on
   something else meanwhile**. Don't ask the owner in your own chat. Don't end a turn just to wait
   for checks: check your pull requests after each step and queue them as they pass. The
   orchestrator checks every stream about every 20 minutes. When it quotes the owner's words, that
   is his decision (`AGENTS.md`, from pull request #993).
2. **All streams: 0.1.8 issues before Backlog issues** (since 6 December 2026). Why: the owner's
   instruction. Open items from his first impressions are in milestone 0.1.8 and come first; then
   M4 for the architecture stream. After your tidy-up, take your next issue from the table below,
   not from your own plan. Each issue now has one stream label and one milestone. **Backlog** is
   for work with no release chosen; only the owner moves issues into a release.
3. **Features: merge pull request #725 (BoundingBox, #688)** (since 6 December 2026). **The
   owner allowed the renamed test** on 6 December: Rhino's BoundingBox adds a box, so the old test
   checked the wrong behaviour. His words to the orchestrator: "I agree with all your
   recommendations, keep working". #993 has merged, so the orchestrator's relay is his decision.
4. **Mesh: rebase #962 and #969 and queue them one at a time** (since 6 December 2026). Why: all
   four mesh pull requests add to the same shared lists (`order.rs`, `en.txt`,
   `rhino-reference.md`); #961 and #964 merged first, and the other two now clash.
5. **All streams: merging goes through GitHub's merge queue, with auto-merge** (since 6 December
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
13. **0.1.8 ships Tuesday 8 December at 18:00 Singapore = 10:00 UTC** (the owner's words:
    "Singapore 6pm"). In UTC: last pull requests queued by 02:00; **main frozen at 04:00**, with
    nothing merging until the tag; testing re-runs the parity tests on frozen main from 04:15 to
    07:00; notes to the owner at 07:30; tag at 08:30 on his yes. Keep working all the time (the
    owner's words: "keep the other streams working"). Work on later issues may be pushed and
    opened as **draft** pull requests, but never queued and never set to auto-merge until the
    orchestrator lifts the hold after the release.
14. **What is in and out of 0.1.8** (8 December). In: BoundingBox (#725), if the owner confirms in
    the features chat that its test `it_reports_the_size_and_changes_nothing` may be rewritten
    (his words to the orchestrator: "Ok to modify the test so it makes more sense"). Out until
    after the release: #1073 (solidcore 481fb8d; re-measure and run the cone test first) and
    #1025 (door width and height; to be redone on top of #1021's door code, not merged).
    Unfinished 0.1.8 issues move to milestone 0.1.9 after the release (the owner agreed to the
    orchestrator's recommendation).
15. **Feature pull requests never edit `status/*.md`** (since 7 December). Why: those files, and
    shared lists such as `order.rs`, `en.txt` and `docs/commands/rhino-reference.md`, made queued
    pull requests clash with each other. Each stream opens at most one status-only pull request a
    day; pull requests that touch the shared lists merge one at a time.
16. **The orchestrator runs the release hand checks** in the app before tagging (the owner agreed
    to its recommendation on 8 December). The owner may also try walls and doors.

## Next issues per stream

*In order. Tidy-up first: each session starts with one open `tidy-up` issue in code it owns, then
takes the first issue here that nobody has claimed.*

| Stream | Next, in order |
|---|---|
| features | Merge #725 once #993 merges (direction 3); queue #982–#985 as they pass → #294 (under way) → **#988 (M4: a shape kind for OPO objects and host-following placements; it blocks architecture's step 2)** → **the owner's hand-check findings, 0.1.8:** #1004 (Alt-drag gumball copy, + cursor), #1005 (Tab through overlapping objects), #1003 (layouts and details) → tidy-up #178 → **0.1.8:** #475 and #479 (check whether #499, #500 and #580 already fixed them; close if so) → #476 (.3dm opening speed and accuracy) → the rest of 0.1.8 (#514, #381, #203/#317, #136), then Backlog, starting with #996 (closing with unsaved changes loses the work) and your plan: #874, #849, #842, #846, #851 |
| display | Queue #1001 and the Bevy warm-up as they pass → **0.1.8:** #1002 (the owner's finding: a pause of about 1 s before the second step's preview in Box and Ellipsoid) → #227 (display-on-Bevy step 5: speed targets and Rhino figures, under way) → #226 (step 6: styles as settings; shadows come from the view's sun in every style, by the approved spec) → #235 (done: Bevy is as accurate as the print). Then #911 (audit F-01, critical: the sheet on screen and the PDF drawn by separate code; made `agent-ready` by the owner on 6 December), #997 (tab names for screen readers), then #899 |
| mesh | #961, #962, #964, #969 through the queue (direction 4) → **0.1.8:** #329 (QuadRemesh: the owner chose to record AdaptiveSize and guide curves as known differences, not to patch quadrs further). Then Backlog: the rest of #847 (CollapseMeshFace as Rhino's help describes, not its invalid mesh, decided from the CollapseMeshEdge precedent), #733, #938 (closes with #961), #925 (check that #928 and #929 finished it, then close) |
| architecture | **M4:** spec approved by the owner on 6 December (#975, merged). #995 and #998 done. Rebase draft #1021 (document builder, Wall, Door) once #1007, #1008 and #1011 merge, then queue it → joining separate wall objects → layer hatches once display reaches #987 → the rest of M4 from #987–#991. The 11 OPO points are filed in the OPO repositories (blockers opo-rs#65, opo#48, opo-rs#66). #916 (audit F-06: the history model is too small for smart objects) is in M4 but belongs to the features stream, and like every `audit` issue waits for the owner |
| testing | Done on 6 December: #906, #925 closed; #938 confirmed (open only for other options); Shear Copy (#1009) matches headless (#1024 filed); #479 can close (#1020 filed). Next: #1007 against VisualARQ → rerun the Same\* rows in Rhino 8 → confirm or close 0.1.8 issues marked fixed. Waiting: #688 (after #725), #962/#969 (mesh), #475 (needs the owner's 483 MB file). Screen checks wait for a live display: #1002 frame log, #1003 points 1/4/5, #1001 shadows, and the five 0.1.7 hand checks |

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
