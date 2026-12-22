# Files made by Rhino 8 (check, not for merge)

Written by Rhino 8 (8.36.26296) through RhinoCommon (`File3dm.Write`, version 7), headless, in millimetres.
Only the first file is here; the rest of the list is not made yet.

## made-mm.3dm (21 911 bytes)

Units: millimetres.

| Object | Layer | Name | Expected in Curva |
|---|---|---|---|
| Planar plate, 10 x 10 with a 2 x 2 hole | Parent (index 0) | Holed plate, orange | 1 brep; area 96.0 |
| Box face (open face of a 2 x 2 x 2 box, x 20 to 22) | Parent (index 0) | Open face | 1 brep, planar |
| Circle r=1 extruded 4 | Child locked (index 1) | Cylinder extrusion, green | 1 brep, volume 12.5664 |
| SubD from a 2 cube mesh | Child locked (index 1) | Cube SubD | 1 SubD, 6 faces, 13 edges as read back |
| Mesh of a 2 cube, vertex colours alternating | Child hidden (index 2) | Vertex coloured mesh | 1 mesh, 8 vertices, 6 faces |
| Two-line text "Round two" / "second line", height 2.5 | — | — | not added: the text API differs in this binding |

Layers: Parent (red), Child locked (green, locked), Child hidden (blue, hidden). The parent link between layers was not set.

Document user text ("project" = "round two") and object user text ("material" = "oak" on the holed plate) were not written: the `Strings` call and the attribute call were not verified.

## Not in this file

Nested layers with the parent set, nested and uneven-scale blocks, mirrored placements, a hole-free trimmed surface, a SubD crease, dimensions in their own style, a hatch with a hole, a leader, a layout with a detail, named views, and the two-line text. The feet and metres versions, and the DWG 2018 and DXF copies, are not made yet.
