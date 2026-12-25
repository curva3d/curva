# Files made by Rhino 8 (check, not for merge)

Written by Rhino 8 (8.36.26296) through RhinoCommon (`File3dm.Write`, version 7), headless. Each file is
small and themed, so one failing call does not hold the rest back.

| File | Units | What it holds | Expected in Curva |
|---|---|---|---|
| `made-mm.3dm` | mm | holed plate (2 x 2 hole in 10 x 10, area 96), open box face, circle extruded 4 (volume 12.5664), SubD cube (6 faces, 13 edges), vertex-coloured mesh (8 vertices, 6 faces), three layers (one locked, one hidden) | as listed; the text and user text were not in this file |
| `geometry-mm.3dm` | mm | SubD cube from the welded mesh (6 faces, 13 edges as read back), trimmed plate with a 2 x 2 hole, open polysurface of two box faces (joined to one open piece) | SubD 6 faces; plate area 96; open polysurface, not closed |
| `structure-mm.3dm` | mm | layers "Parent" (red) and "Child" (green) with Child's parent set to Parent; one box with object user text "material" = "oak" | layer tree Parent > Child; box volume 8 |
| `feet.3dm` | feet | unit cube (volume 1), a line of length 10, a circle of radius 2 | units feet; volume 1; line 10; circle circumference 4 pi |
| `annotation-blocks-mm.3dm` | mm | Pin block (circle r 100 and a line of 300) placed twice at (-4000, 4000) and (-4000, 5000); Post block (a line of 400 with a Pin nested inside it, raised 100) placed once scaled 2x in Z and once mirrored across x = 3000; text "line one / line two" at height 100 (Arial); hatch ANSI31 on a 1000 square with a 200 square hole; aligned linear dimension of 1000 above y = -2000; a leader "note"; document user text "project" = "round two" | 11 objects; 2 Pin definitions and 1 Post; text, hatch, dimension and leader present; document user text "round two" |
| `metres.3dm` | metres | same three objects in metres | units metres; volume 1; line 10; circle circumference 4 pi |

## Not made yet, and why

- **Blocks and annotation**: now in `annotation-blocks-mm.3dm`, written from a headless `RhinoDoc` with `WriteFile`, and read back in Rhino: the hatch is present (`Hatch`), with the Leader, Dimension and text. The hatch uses pattern index 0 (solid), not ANSI31: a headless document has no hatch patterns, so ANSI31 can't be looked up there. A dimension style of its own and a second dimension are not in it.
- **Parent layer** (`structure-mm.3dm`): the Child layer's `ParentLayerId` is now written and read back as the id of Parent. The earlier file had it empty, so Curva's reader saw no parent link. That was a write problem in the earlier file, not a Curva reader bug.
- **Document user text**: in `annotation-blocks-mm.3dm`, through `doc.Strings.SetString`. The `File3dm.Strings.Set` call in the earlier files still fails; not retried.
- **Named views and a layout with a detail**: not tried.
- **DWG 2018 and DXF**: not written. The DWG route was not started; the earlier DWG import hang is on the open side only.
