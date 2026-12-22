# Columns, beams and roofs: what OPO can do today

Checked against OPO's library at `opo-format/library`, in `objects/structure-column`, `objects/structure-beam`
and `objects/roof-pitched` (`object.yaml`). Read on 22 December 2026. This corrects the first list, which
had some points marked "not verified". The gaps are numbered as in [09-columns.md](09-columns.md),
[10-beams.md](10-beams.md) and [14-roofs.md](14-roofs.md).

## What OPO has

- **Column and beam** (`structure-column` 0.1.0, `structure-beam` 0.1.0): `profile_kind` (rectangle, circle,
  i_section, rect_hollow, circ_hollow, channel, angle, drawn) with web, flange and wall thickness;
  `justification_h` and `justification_v`; `roll`; start and end extension; `start_cut` and `end_cut`
  (square, vertical, horizontal, or a plane with a normal `nx`, `ny`, `nz`); `material`; `load_bearing`.
- **Pitched roof** (`roof-pitched` 0.3.0): `form` (shed, gable, hip); `slope_mode` (angle or height), with
  `slope` or `ridge_height`; `ridge_along` (auto, x, y); `shed_direction`; `reference` (top, core_top, centre,
  bottom); `elevation_offset` (-20 to 20 m); `load_bearing`; `is_external`; `layers`.

## What OPO does not have

- No mirror input on columns or beams.
- No edge cut and no top cut height on the pitched roof.

## Gaps, most useful first

| # | Object | Part | Gap | OPO today |
|---|---|---|---|---|
| 1 | Roof | Command | Height (`slope_mode` height, `ridge_height`) | Yes |
| 2 | Roof | Command | Alignment (`reference`) | Yes |
| 3 | Roof | Command | Elevation offset (`elevation_offset`) | Yes |
| 4 | Roof | Command | Ridge direction (`ridge_along`, `shed_direction`) | Yes, as x and y in the roof's own frame. Angle needs Curva to map its rotated rectangle to that frame. |
| 5 | Roof | Command | Load bearing | Yes |
| 6 | Roof | Command | Edge cut (flat, plumb, square) | No. Needs an OPO request. |
| 7 | Roof | Command | Top cut height | No. Needs an OPO request. Related to open issue #276 (added and subtracted solids). |
| 8 | Column, beam | Settings | Load bearing | Yes |
| 9 | Column, beam | Settings | Alignment: nine places and two offsets | Yes (`justification_h`, `justification_v`, offset) |
| 10 | Column, beam | Settings | Mirrored | No. Needs an OPO request. |
| 11 | Column, beam | Style | Every profile kind in the style's sizes | Yes, all eight kinds |
| 12 | Beam | Drawing | Cut ends where beams meet | Yes (`end_cut` as a plane). Curva must choose which beam wins; see the approach note on #1410. |
| 13 | Column, beam | Settings | Name, description and tag | Yes (name and description on the object, tag as a property) |
| 14 | Beam | Settings | Elevation and Link to level | Partly: the level is on the object. Elevation of the lower end not verified. |
| 15 | Column | Command | Rotation around the insertion point | Probably a rename of `roll`. To confirm. |
| 16 | Roof | Command | 3Point mode and the RoofAdd, RoofSubtract, RoofChangeSlopeAngle and RoofExplode commands | Not verified |
| 17 | Roof | Style | RoofStyles window | Needs the slab style, which the roof already takes by its style link |
| 18 | Column, beam | Drawing | Filled cut column; dash-dot beam above the cut | Probably: plan paths and bands are in the templates. Not verified. |

## Open issues in opo-format/library

- #136 is open for the pitched roof itself (shed, gable and hip). The OPO requests for the roof's edge cut
  and top cut height should link to it.
- #276 (added and subtracted solids, after the recipe) may cover the top cut height. Check before filing.
- No open issue asks for a mirror input on columns or beams. That is the one to file.
