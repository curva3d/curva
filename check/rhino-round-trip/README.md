# Rhino round-trip set (check, not for merge)

Made by `crates/curva-formats/tests/rhino_round_trip_set.rs` from the code on this branch (based on
main c790e6c). Run it with `CURVA_RHINO_SET_DIR=<folder> cargo test -p curva-formats --test
rhino_round_trip_set -- --nocapture`. Units: millimetres for every file.

## What the model holds

| Object | Layer (colour) | Details |
|---|---|---|
| Solid (box) | Solids (green) | 1000 x 1000 x 1000 at the origin; volume 1 000 000 000 mm³ |
| Mesh (tetrahedron) | Solids (green) | 4 vertices, 4 triangles; volume about 166 666 667 mm³ |
| SubD (cube cage) | Solids (green) | cage 1000 mm cube at x 5000 to 6000; cage volume 1 000 000 000 mm³ (the smooth limit is smaller) |
| Line | Notes (blue) | (0,-2000,0) to (1000,-2000,0): 1000 mm |
| Arc | Notes (blue) | centre (2000,-2000), radius 1000, a quarter turn: about 1571 mm |
| Spline | Notes (blue) | through (4000,-2000), (4500,-1500), (5000,-2000), (5500,-1200): open, longer than its chords: about 2 360 mm for the chords alone, so the curve is 2 400 mm or more (check in Rhino) |
| Block "Pin" | Notes (blue) | a circle of radius 100 and a line of 300; placed twice at (-4000,4000) and (-4000,5000) |
| Block "Post" | Notes (blue) | a line of 400 and a Pin nested inside it; placed once at the origin |
| Hatch | Notes (blue) | ANSI31, scale 1, square 1000 at (7000,0) |
| Text | Notes (blue) | "Curva round trip", height 250, at (0,-500) |
| Dimension | Notes (blue) | horizontal, 1000 mm, above the line at y -800 |
| Wall (stand-in) | Default | a plain polyline of 4000 mm at y 8000, built as an OPO wall stand-in. Not a real architecture wall; the Walls layer has no objects |

Layers: Walls (red, empty), Solids (green), Notes (blue).

## Files

| File | Written as | Expected in Rhino 8 |
|---|---|---|
| `rhino-set.3dm` | Curva's own .3dm (Rhino's native) | everything above, as objects: 1 solid, 1 mesh, 1 SubD, 3 curves, 3 block instances in the model (Pin, Pin, Post), Pin nested in Post, 1 hatch, 1 text, 1 dimension, 1 wall |
| `rhino-set-dwg2000.dwg` | DWG AutoCAD 2000 (AC1015) | the solid and the SubD come in as meshes (DWG cannot hold them); the mesh stays a mesh; 3 curves; 3 Pin inserts + 1 Post insert; hatch, text, dimension present; the wall as a block instance "OPO wall" |
| `rhino-set-dwg2013.dwg` | DWG AutoCAD 2013 (AC1027) | as the 2000 file |
| `rhino-set.dxf` | DXF | as the 2000 file, with the layers and colours |
| `rhino-set.stp` | STEP | 1 solid only; the other 14 objects are left out and named in the write summary |
| `rhino-set.obj` | OBJ | 3 meshes (the solid, the tetrahedron, the SubD cage); 10 other objects left out, named in the summary |

FBX: Curva does not write FBX (no FBX format on the list), so there is no FBX file.

## What to check in Rhino

- Units show millimetres; the solid is 1000 mm on each side.
- Layers Walls (red), Solids (green), Notes (blue) exist, with those colours.
- Blocks Pin (2 placed) and Post (1 placed, Pin nested inside) in the block table.
- The three curves have the lengths above.
- Hatch, text and dimension show at the positions above.
- Report any object that is missing, moved, mirrored, or in the wrong layer or colour.
