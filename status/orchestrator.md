# Status: orchestrator

*Written only by the orchestrator (decision 0042, `AGENTS.md` section "The orchestrator"). Every
stream reads this page first, every session, and follows the directions below. Newest first.*

## Directions in force

*Each direction says which stream, what, why and since when. The orchestrator removes it here when
it is lifted.*

1. **All streams: 0.1.5 issues before Backlog issues** (since 6 December 2026). Why: the owner's
   instruction. Open items from his first impressions are in milestone 0.1.5 and come first; then
   M4 for the architecture stream. After your tidy-up, take your next issue from the table below,
   not from your own plan. Each issue now has one stream label and one milestone. **Backlog** is
   for work with no release chosen; only the owner moves issues into a release.
2. **Features: finish and merge pull request #725 (BoundingBox, #688)** (since 6 December 2026).
   Why: no commits since 25 November. **The owner allowed the renamed test** on 6 December: Rhino's
   BoundingBox adds a box, so the old test checked the wrong behaviour. Bring the branch up to date
   with `main`, rerun the tests and merge. The weakened-tests flag is expected; the owner's yes is
   noted in the pull request.
3. **Display: merge #970 at the start of your next session, before new work** (since 6 December
   2026). Why: it is finished and every check passes. Finished pull requests left open overnight
   cause clashes.
4. **Mesh: get #969 (Weld) and #962 (CollapseMeshVertex) green and merge #961, #962, #964 and #969
   one at a time before starting another command** (since 6 December 2026). Why: four mesh pull
   requests are open together. #969 and #962 fail checks. All four add to the same shared lists
   (`order.rs`, `en.txt`, `rhino-reference.md`).
5. **All streams: merging now goes through GitHub's merge queue** (since 6 December 2026; the
   owner switched it on). **`gh pr merge` doesn't work here**: it fails with "Auto merge is not
   allowed for this repository" (found by the architecture stream). Once your own checks pass, add
   the pull request to the queue with:

   ```
   gh api graphql -f query='mutation($id:ID!){enqueuePullRequest(input:{pullRequestId:$id}){mergeQueueEntry{position}}}' -f id="$(gh pr view <number> --json id --jq .id)"
   ```

   It answers with the pull request's place in the queue. GitHub runs the three checks again on
   top of everything ahead of it, then merges it: allow up to about 45 minutes. If the queue removes a pull request,
   bring the branch up to date (`git fetch origin`, `git rebase origin/main`), rerun the tests,
   push, and merge again. The "weakened tests" check is not required by the queue, so its flag
   still means: stop and ask the owner first (`AGENTS.md`).
6. **All streams: cleaning up worktrees and build folders** (since 6 December 2026). The
   orchestrator cleared 26 leftover folders on 6 December: E: went from 24 GB free to 140 GB. Many
   had been left because deleting them failed. When your pull request merges or closes:
   1. Stop any Curva or test program still running from that worktree.
   2. **Move your shell out of the folder first** (`cd /e` in Bash, `Set-Location E:\` in
      PowerShell). Windows refuses to delete a folder that a program, your own shell included,
      has as its current folder. That is the "Permission denied" the streams kept hitting.
   3. From `E:\`, run `git -C E:/curva worktree remove --force E:/curva-<name>`, then delete its
      build folder `E:\curva-target-<name>`.
   4. **If it still fails, or the safety check refuses, leave it and don't ask the owner.** The
      orchestrator clears leftovers every session: anything under `E:\curva-*` that no open pull
      request uses. Keep files you want kept in `E:\curva-scratch\<stream>\`, which is never
      cleared.

   One build folder per open pull request. Don't start a second full build while another stream
   is building.

## Next issues per stream

*In order. Tidy-up first: each session starts with one open `tidy-up` issue in code it owns, then
takes the first issue here that nobody has claimed.*

| Stream | Next, in order |
|---|---|
| features | #725 (finish or close, direction 2) → tidy-up #178 → **0.1.5:** #475 and #479 (check whether #499, #500 and #580 already fixed them; close if so) → #477 (.3dm hatches) → #478 (.3dm layout details) → #476 (.3dm opening speed and accuracy). Then the rest of 0.1.5 (#488, #294, #514, #381, #203/#204/#317, #136), then Backlog, starting with your plan: #874, #849, #842, #846, #851 |
| display | Merge #970 (direction 3) → **0.1.5:** #226 (Bevy step 5, under way) → #227 (Bevy step 6: measure and report) → #235 (can Bevy draw plans and sheets as accurately as the print?) → #205 (live plans in viewports). Then #911 (audit F-01, critical: the sheet on screen and the PDF drawn by separate code; made `agent-ready` by the owner on 6 December), then #899 |
| mesh | Merge #961, #962, #964, #969 (direction 4) → **0.1.5:** #270 (mesh primitives, What, Properties, Join, Explode: check what's left, close if done) → #329 (QuadRemesh on quadrs, part 1) → #349 (back to quadrs from crates.io, when its author releases the fix). Then Backlog: the rest of #847, #733, #938 (closes with #961), #925 (check that #928 and #929 finished it, then close) |
| architecture | **M4:** #973 (OPO walls and doors; pull request #975 open). Next, file M4 issues from what #973 finds: the building-model spec and `crates/curva-architecture`. #916 (audit F-06: the history model is too small for smart objects) is in M4 but belongs to the features stream, and like every `audit` issue waits for the owner to make it `agent-ready`. Ask there if the work needs it sooner |
| testing | Confirm against Rhino 8 and close if fixed: #925 (after #928 and #929), #906 (after #907; Flip still to check), #938 (after #961 merges), #688 (after #725 merges) → the 0.1.7 hand checks still open (snapping, typing after a viewport click, previews, gumball, clipboard, orbiting during Box's preview, closing and restoring a panel) → rerun the Same\* rows in Rhino |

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
