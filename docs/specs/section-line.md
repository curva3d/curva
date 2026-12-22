# SectionLine (draft spec, for approval)

Based on VisualARQ 3.2's public help and the tests recorded in Curva Lite's `docs/commands/visualarq-tests/behaviour/07-sections.md` (PR #1381). Points marked **(to confirm)** are not tested there yet.

## First version (this PR)

- Command `SectionLine`. Steps: first point, next points, Enter. A straight section takes two points. Jogs come later.
- Then the viewing side: the cursor moves to the side to look towards, a click sets it. Its distance from the line is the depth.
- Then the reference text. The suggested text is the next free one: S1, S2, and so on.
- Drawn on the layer `Sections` at the construction-plane height. It shows the line, an arrow at each end in the viewing direction, and the reference at both ends (same text at both ends for now; A and A' is later, description 37).

## Settings (user text on the line, so they round-trip in .3dm and .curva)

| Setting | Meaning | Starts as |
|---|---|---|
| Reference | Text at the ends | next free S-number |
| Name, Description | Free text | empty |
| Elevation | Height of the line in the model; does not change the cut | construction plane |
| Depth | How far behind the line the cut sees | 10 m (**to confirm**; VisualARQ's value not tested) |
| Viewer side | +1 or -1, the side the viewer is on | set by the click |

## Gaps against the current WIP (checked by reading the code, not run)

1. No viewing-side click: the WIP always sets the side to +1.
2. No depth setting.
3. No reference text: the WIP has no reference step and no S-number.
4. No arrows or reference labels: the WIP makes only the line.
5. `ReverseSection` is not written.
6. The Sections panel is not written; it belongs in the next PR, with the live section.

## Decisions for the coordinator to approve

1. Viewer side is set by a click after the line, as VisualARQ does (recommended), not a default of +1.
2. Reference text is a free step after the depth, with the next free S-number suggested (recommended).
3. Depth starts at 10 m, marked **(to confirm)**, until a VisualARQ 3.2 test gives its value.
4. The reference shows the same text at both ends in this PR; A and A' waits for description 37.
5. The Sections panel and the live section go in the next PR, not this one.
