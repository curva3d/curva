# PlanDrawing and SectionDrawing (draft spec, for approval)

Based on VisualARQ 3.2's public help and the tests in Curva Lite's `docs/commands/visualarq-tests/behaviour/08-plan-and-section-drawings.md` (PR #1381). Points marked **(to confirm)** are not tested there yet.

## Model

A drawing is one flat object: the linework and fills of a plan or a section, made from the 3D model. It is made once and updated when asked. It is not a live view.

## Commands

- `PlanDrawing`: choose a level, give two corners of the area, then the point where it goes.
- `SectionDrawing`: choose a section line, then the point where it goes.
- `UpdateDrawings`: remakes the selected drawings, or all when none is selected. One undo step.

## What it shows

- Cut outline with a heavier line and a fill. Wall layers show as lines.
- Visible edges beyond the cut with a thinner line. Hidden edges are left out.
- Doors show the open leaf and swing in plan. Openings show as a gap.
- Objects that are hidden, or on a layer that is off or does not print, are left out.

## Settings

| Setting | Meaning | Starts as |
|---|---|---|
| Title | Text under the drawing | level name; for a section, the reference (`A - A'` once A/A' exists) |
| Level or Section | What is drawn | current level or the picked section line |
| Cut plane height | Plans only; follows the level or its own height | follows the level |
| View depth | Plans only: Level, Level below, Unlimited, No projection | Unlimited (our choice; VisualARQ's start is **(to confirm)**) |
| Show boundary | Plans only: the area outline | on (as VisualARQ 3.2) |

## Line weights

The VisualARQ notes (`docs/commands/visualarq-tests/behaviour/08-plan-and-section-drawings.md`, PR #1381) do not set line weights. The widths available are in `docs/specs/line-weights.md`. The three weights the coordinator named are 0.35, 0.18 and 0.13 mm. Which one is the cut, the beyond-the-cut edges and the fill edge is **(to confirm)**: the notes give a heavier cut and a thinner beyond-the-cut line, not the values. Until that is tested, the spec uses 0.35 for the cut, 0.18 for beyond the cut, and 0.13 for fill edges, marked to confirm.

## Gaps against the current code

Not written yet in this branch. The plan and section drawing commands are the next PRs; this spec is their starting point. Show boundary is on in the first version, not off as one of the earlier notes had it.

## Decisions for the coordinator to approve

1. Plan drawings start with Unlimited view depth, so the drawing shows what the live floor plan shows (recommended).
2. Show boundary starts on, as VisualARQ 3.2 does once.
3. A drawing whose level was deleted stays as it is and cannot be updated; a message says why. VisualARQ's behaviour is **(to confirm)**.
4. Deleting a section line also deletes its drawings, in one undo step, and the command line says how many. (VisualARQ 3.2 does this; the earlier Curva note said it keeps them. I recommend following VisualARQ.)
5. Drawings are built after SectionLine and the live section are merged; they depend on the section line's reference and layer.
