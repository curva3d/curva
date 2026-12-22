# Stairs

Status: spec stub. The owner's order of 20 December 2026 (every VisualARQ 3D BIM command in
Curva) waives the approval step for this work. Follows `slabs.md` and `levels.md`.

## What you do

- Type `Stair`, click where the first riser is and where the stair goes, and it follows the
  cursor. A third click and more bend it (each corner is a landing, or winders with the
  `Balanced` style). Enter finishes.
- The number of steps comes from the `Height` and the OPO maximum riser (180 mm). The treads
  share the length you drew, or take the `Tread` you typed, and then the drawn length only
  gives the direction.
- Options: `Height` (rise, from the current level up), `Tread`, `Width`, `Elevation`
  (the stair's bottom above the level), `Alignment` (Center, Right or Left: which part of the
  stair the drawn line is), `Style` (Default: a landing at each corner; Balanced: winders, a
  tread at the corner's centre).
- The 2R+T check: twice the riser plus the tread should be 540 to 700 mm. A stair outside it is
  still made, and the command line says so.
- In Properties you change OPO's own settings of the stair: structure, nosing, railings.
- Grips move the points of the path.

## Where the stairs come from

OPO's library has `stair-straight`, `stair-l-shaped` and `stair-walkline` (CC0), with the
`railing-guard` they nest. Curva builds them in with `opo build`, as the slab. Curva does not
change OPO.

## Not in OPO yet (VisualARQ options left)

- `Spiral`: the library's `stair-spiral` and `ramp` are catalogue sheets only (status
  `planned`), with no parameters or geometry. Issues are filed in `opo-format/library`.
- Per-flight Landing/Steps, landing boundary Straight/Curved, step starting number, Pass-slope
  rule, top/bottom stair slab thickness: not parameters of OPO's stairs.

## Steps

1. Build OPO's stairs into Curva and test them.
2. The `Stair` command with its preview.
3. Properties and grips.
4. IFC export, then `SlabSubtractStairClearance`, `StairClearanceContour`, `Ramp`.
