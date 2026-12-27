# Openings, and more options for doors and windows

Status: written 20 December 2026 under the owner's order to bring every VisualARQ 3D BIM command
into Curva (the spec-approval step is waived for this work). Follows `windows.md` and
`opo-walls-and-doors.md`.

## What you do

- `Opening`: move over a wall and click. A hole is cut in the wall with nothing in it. Options:
  `Width`, `Height`, `Sill`, `Horizontal` (Left, Center, Right: which part of the opening the
  pointer holds, seen from the side of the wall the pointer is on) and `Vertical` (Bottom, Top:
  whether `Sill` is the height of its bottom or its top).
- `OpeningFromCurves`, `DoorFromCurves`, `WindowFromCurves`: pick closed curves that stand in a wall's
  plane. Each curve's bounding rectangle gives the width, height and sill, and the wall nearest its
  middle holds it. `DeleteInput` takes the curves away. A curve that is not a rectangle gives its
  bounding rectangle: shaped openings wait for OPO (opo-format/library#153).
- `OpeningArray`: pick doors, windows and openings of one wall, then `CountAlongPath`,
  `CountAlongElevation`, `SpacingAlongPath`, `SpacingAlongElevation`. Copies that would not fit in
  the wall are left out; doors stand on the floor, so they are copied along the wall only.
- `Window` gains `Opens` choices `Sliding`, `Awning` (hung at the top, swings out) and `Hopper`
  (hung at the bottom, tilts in), as the casement object allows; `Alignment` (Interior, Center,
  Exterior: the frame flush with a face of the wall) with `Offset`; `Horizontal` and `Vertical`.
- `Door` gains `CutDepth` and `Horizontal`.

## Where it comes from

The library's `opening-niche` is only planned (no object). An opening takes the void of the
built-in casement window and draws only an outline, so it can be seen and picked. It is stored as
type `opening-niche`, so it moves to the library's own object when that is built. In IFC it is an
`IfcOpeningElement` with nothing filling it.

## Not here yet (waits for OPO)

- Door types double swing, sliding, pocket, folding, garage and entrance assembly: the library has
  sheets, no objects (opo-format/library#147).
- Hung windows (opo-format/library#148) and sliding sashes that pass each other (#158): `Sliding`
  here is the casement object's sliding operation.
- Arched and round openings (#153), recess (niche) openings with a depth.
- Door `Alignment` and `Offset`, and `CutDepth` for windows and openings: the objects have no
  such setting; filed as opo-format/library#159 (doors) and #160 (windows, openings).
- Hosting in curtain walls, slabs and roofs.
