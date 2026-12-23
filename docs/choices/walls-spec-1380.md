# Choice: the walls, layers and corners spec

**For:** the owner, through the orchestrator · **Spec:** #1380 (`docs/specs/walls-layers-corners.md`,
merged into `main` on 23 December 2026 as a **draft**, not yet approved) · 23 December 2026

## The question

The spec describes the whole wall family as VisualARQ has it: layers from the wall's style, how
layered walls meet at corners, finishes wrapping round ends and openings, `WallExtend`,
`WallFromSolid`, `WallSetPath`, and name, description, tag and load bearing. Most of it follows
what was tried in VisualARQ 3.2 and needs no answer. Three points do, and the spec needs your
approval as a whole.

Building has already started on it: step 1 (wall layers, #1390) is merged, and wall pull requests
#1480 (extend up), #1460 (WallExtend), #1485 (flip) and #1484 (quantities) are open. Your answers
below tell them what to aim for.

## 1. How high a new wall starts

The spec says 2.7 m, from VisualARQ's starting style. Curva has started walls at **3 m** since
0.1.9, because you agreed on 14 December (decision 0048).

| Option | What happens |
|---|---|
| **A. Keep 3 m** | Nothing changes. Differs from VisualARQ by 30 cm. The spec is corrected to say 3 m. |
| **B. Change to 2.7 m** | Same as VisualARQ. Reverses your 14 December answer; tests that rely on 3 m change. |
| **C. Height from the wall's style, starting styles at 3 m** | Each style carries a height, as in VisualARQ, and a new wall takes it. Your 3 m stays as the start; an office could make a 2.7 m style and draw with it. Needs a height added to wall styles (they hold only layers today, #1392). |

**Recommendation: C.** It keeps your 3 m and works the way VisualARQ users expect (pick a style,
get its height). Each wall can still have its own height, as now.

## 2. Whether one corner can be set by hand

The spec contradicts itself. Its main text says corners **follow the walls' styles**, as tried in
VisualARQ 3.2: same style meets in a mitre, layer to layer; different styles meet in a butt, core
to core. Its build order then lists a per-corner choice of none, mitre or butt as step 2.
VisualARQ's public list mentions such a choice; the tests did not find one.

| Option | What happens |
|---|---|
| **A. Corners follow styles only (as VisualARQ behaved)** | What `main` does today. No extra setting. A corner that looks wrong is fixed by changing a style. |
| **B. Corners follow styles, plus a per-corner override** | You can force a mitre, a butt, or no join on one corner. More to build, test and draw in plans; one more thing to check when a corner looks odd. |

**Recommendation: A now**, and the spec's step 2 is corrected to match. B can come later if you
miss it in real drawings.

## 3. Whether the starting styles wrap their finishes

A finish layer can wrap round a wall's ends, round openings, both or neither. VisualARQ's first
style wraps at both. Curva's starting styles (Generic 300 mm, an outside wall, a partition) wrap
at neither, so a new layered wall shows plain ends and plain reveals until you switch wrapping on.

| Option | What happens |
|---|---|
| **A. Starting styles do not wrap (today)** | Simple plans and sections. You switch wrapping on per layer when you want it. |
| **B. The outside-wall starting style wraps at ends and openings, as VisualARQ** | Reveals and wall ends look finished straight away. Curva draws the wrap only round straight-sided holes today, so an arched or round window would show none, which may look like a fault. |

**Recommendation: A** until wrapping works round every shape of opening; then B.

## 4. Approving the spec

**Recommendation: approve it with your answers to 1 to 3**, so the open wall pull requests have
an approved spec behind them.

## Not checked yet

- **How many core layers VisualARQ allows in one wall.** The tests never showed two. Curva's
  model allows several; the rule "the wall with a core runs through" assumes at most one matters.
  Needs a try in VisualARQ 3.2.
- **A layer's own top and bottom offset** (a plaster stopping 100 mm above the floor) waits on
  OPO (library issue 154). Curved walls wait on OPO (library issue 255). Neither needs an answer.
- Nothing on this page was built or run. The 2.7 m and 3 m figures were read from the spec, the
  VisualARQ notes (`docs/commands/visualarq-tests/behaviour/01` and `03`) and `walls.rs` on `main`.
