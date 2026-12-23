# Choice: the new OPO wall join changes six tested numbers and one preview

**For:** the owner, through the orchestrator · **Pull requests:** #1346 (opo-rs moved to
`4025b64`) and #1347 (columns and beams, step 1, built on #1346) · **Source:**
`status/orchestrator.md`, 21 December 2026, item 2 · 21 December 2026

## The question

Moving Curva to the newer OPO engine (`opo-rs` at `4025b64`) changes how walls join. Two tests
then fail, and both need your answer because one is the approved acceptance plan and the other is
a rule you set: every command shows a preview. Until they are settled, #1346 cannot merge, and
neither can #1347, which carries the first columns and beams.

## Part 1: six volumes in the acceptance plan

The approved plan (`docs/specs/opo-walls-and-doors.md` §11) lists each wall's volume in the test
house. With the new join:

| Wall | Was (m³) | Now (m³) |
|---|---|---|
| Top | 5.175 | 5.17125 |
| Bottom | 4.631625 | 4.627875 |
| Right | 2.906625 | 2.902875 |
| Internal 1 | 1.155937 | 1.1634375 |
| Internal 2 | 0.811406 | 0.81515625 |
| Left, and the total | unchanged | total 18.13059375 |

Every wall is still a closed solid. The three outside walls each lose 0.00375 m³ and the two inside
walls gain the same amount between them, so the total is unchanged. A reading of the numbers, not checked on
screen: the small block where an inside wall meets an outside wall now belongs to the inside wall.

| Option | What happens |
|---|---|
| **A. Accept the new numbers** | #1346 can merge once part 2 is settled. Quantities per wall follow OPO's new rule. |
| **B. Keep the old numbers** | OPO's join would have to change back; columns and beams wait for that. |

**Recommendation: A.** The total is the same and the walls are sound; only which wall owns each
corner block moved.

## Part 2: a wall folding back on itself

While you draw walls, if the cursor turns the next wall back along the previous one (about 180°),
the new engine returns an empty shape, so the preview disappears at that moment. This breaks the
rule that every command shows a preview, and its test.

| Option | What happens |
|---|---|
| **A. Report it to OPO and wait** | Clean, but #1346 and #1347 (columns and beams) wait until OPO is fixed and Curva moves to that fix. |
| **B. Report it to OPO, and meanwhile Curva draws the two walls unjoined while they fold back** | The preview never disappears and the test stays as it is. Columns and beams can go ahead. A little extra code in the architecture stream, removed once OPO is fixed. |
| **C. Allow the empty preview for now** | Fastest, but it weakens a test and breaks your preview rule. |

**Recommendation: B.** Under OPO decision 0025 the architecture stream writes up the OPO point and
you decide whether to open it in the OPO repositories.

## Not checked yet

- Whether option B is easy: the architecture stream has not tried it.
- What Rhino with VisualARQ does when a wall folds back on the one before it.
- The volumes come from the orchestrator's page; nobody has looked at the corners on screen.
