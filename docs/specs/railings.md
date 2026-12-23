# Railings

Status: **spec step waived by the owner's order of 20 December 2026** (every VisualARQ 3D BIM
command in Curva, with its options). Milestone M4. Follows `slabs.md`.

## What you do

- Type `Railing` and click the points of the path, then Enter. The railing shows as you draw.
  Or choose `FromCurves` and pick open lines and polylines: one railing for each.
- It starts one metre high, with posts, a round top rail and vertical balusters, as OPO's railing
  / guard does.
- Options: `Height` (top rail above the path), `Elevation` (the path's height above the level),
  `Alignment` (Center, Right, Left of the clicked path) with `Offset` sideways from that, and
  `Style` (Balusters, Rails, Glass, Mesh, Handrail), which is VisualARQ's rail, post and baluster
  styles taken together. `PostSize`, `RailDiameter`, `BalusterDiameter`, `BalusterSpacing` and
  `PostSpacing` set the parts' sizes.
- In Properties you change the same values, and the infill.
- Grips drag the points of the path.
- A railing belongs to its level: raising the level raises it.

## Where the railing comes from

OPO's library has `railing-guard` (CC0): posts at the corners and between them, a top rail and an
infill, or a handrail alone on wall brackets (`mount: wall`, which is the library's planned
`handrail-wall`). Curva builds it in with `opo build`. Curva does not change OPO.

## VisualARQ rows (`vaRailing`, `vaRailingStyles`)

| VisualARQ | Curva | State |
|---|---|---|
| Path points, `FromCurves` | `Railing`, `FromCurves` | done |
| Height, Elevation, Alignment C/R/L + offset | options of the same names | done |
| Load bearing | Properties, a flag | done as Curva's own value (`load_bearing`, off by default), kept with the railing; not yet written to IFC (waits for the solid writer) |
| Rail, Post, Baluster style components | `Style` and the size options | partly: styles are the library's four infills |
| Rail joints, ends style and margin, rotation, profile | not in OPO's railing | blocked: opo-format/library#157, #156 |
| Post none, baluster justify and margins | not in OPO's railing | blocked: opo-format/library#156, #139 |

## Files

- `.curva` saves railings. IFC export writes each as an `IfcRailing` on its level's storey.

## Steps, each a commit

1. Build OPO's railing into Curva and test it.
2. The `Railing` command with its options and preview.
3. Levels, Properties and path grips.
4. IFC export.
