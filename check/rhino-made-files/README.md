# Files made by Rhino 8 (check, not for merge)

Written by Rhino 8 (8.36.26296) through RhinoCommon (`File3dm.Write`, version 7), headless. Each file is
small and themed, so one failing call does not hold the rest back.

| File | Units | What it holds | Expected in Curva |
|---|---|---|---|
| `made-mm.3dm` | mm | holed plate (2 x 2 hole in 10 x 10, area 96), open box face, circle extruded 4 (volume 12.5664), SubD cube (6 faces, 13 edges), vertex-coloured mesh (8 vertices, 6 faces), three layers (one locked, one hidden) | as listed; the text and user text were not in this file |
| `geometry-mm.3dm` | mm | SubD cube from the welded mesh (6 faces, 13 edges as read back), trimmed plate with a 2 x 2 hole, open polysurface of two box faces (joined to one open piece) | SubD 6 faces; plate area 96; open polysurface, not closed |
| `structure-mm.3dm` | mm | layers "Parent" (red) and "Child" (green) with Child's parent set to Parent; one box with object user text "material" = "oak" | layer tree Parent > Child; box volume 8 |
| `feet.3dm` | feet | unit cube (volume 1), a line of length 10, a circle of radius 2 | units feet; volume 1; line 10; circle circumference 4 pi |
| `metres.3dm` | metres | same three objects in metres | units metres; volume 1; line 10; circle circumference 4 pi |

## Not made yet, and why

- **Blocks** (nested, uneven scale, mirror): `File3dm` in this binding has no instance-definition add call with that signature. Needs a route through a headless `RhinoDoc`.
- **Annotation** (text, dimension, leader, dimension style, hatch with a hole): not written. The text call needs `Rhino.Display.Text3d`, not `TextEntity`; the rest was not tried.
- **Document user text**: `File3dm.Strings.Set` raised "an integer is required" and was not retried. Object user text was written.
- **Named views and a layout with a detail**: not tried.
- **DWG 2018 and DXF**: not written. The DWG route was not started; the earlier DWG import hang is on the open side only.
