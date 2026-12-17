# Windows in walls

Status: **approved by the owner, 15 December 2026**.
Milestone M4 (`docs/architecture.md`). Follows `opo-walls-and-doors.md` and `levels.md`.

## What you do

- Type `Window`, move over a wall and click. The window follows the pointer along the wall, with
  its opening cut, before you click. A typed number is the distance from the nearer end.
- Options: `Width` (1200 mm), `Height` (1350 mm), `Sill` (900 mm above the wall's base),
  `Panels` (1, 2 or 3), `Opens` (Fixed, Side, TiltTurn), `Hinge` (Left, Right) and `Flip`
  (the other side of the wall).
- The window belongs to its wall. It slides along it, moves and copies with it, and is deleted
  with it, as a door does.
- In Properties you change its size, sill, panels and how it opens. Grips drag it along the wall.
- In plan and elevation it draws as OPO draws it: frame and glass in plan, the opening triangle in
  elevation.
- With levels, the window comes with its wall: raising a level raises it.

## Where the window comes from

OPO's library already has a window (`window-casement`: one to three panels, each fixed, side-hung
or tilt-turn, with frame, sashes, glass and sills, CC0). Curva builds it in, as it does the wall
and the door, rather than writing its own. The sizes above are that object's own defaults.

Step 1 checks that the OPO engine version Curva uses can build it. If it cannot, what is missing is
written here and sent to the owner for the OPO side. Curva does not change OPO and does not draw
a window of its own instead.

## Files

- `.curva` saves windows with their walls, and they come back from a `.3dm` Curva wrote.
- IFC export writes each as an `IfcWindow` in an opening of its wall, on the wall's storey.
- DXF and DWG carry the geometry, as for doors.

## Not in this step

The fixed, sliding, hung and roof windows as separate types, shaped (arched or round) windows,
shutters, window schedules, and choosing glazing bars or handles beyond the object's defaults.

## Steps, each a small pull request

1. Build OPO's window into Curva and test it in a wall: solids, plan lines, opening cut.
2. The `Window` command, its preview, and moving it with its wall.
3. Properties and grips.
4. IFC export.
