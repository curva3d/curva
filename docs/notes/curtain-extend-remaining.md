# What check/curtain-extend still has that main lacks

Checked by search on origin/main on 27 December 2026, not by compiling. Grouped by feature; each
line names the commits of check/curtain-extend that carry it.

1. Styles storage: keep styles in the document with stable layer ids, a values map, a railing kind, changing one style in place (63ef411d3, 532849e96, dd97c28f2, 1d3a5afef, eb14cfbaf, 199b65c02, 42544e559, 120730b1f). Covered by the joined styles model, check/styles-main-review-2.
2. Wall types with layers and their thickness, function and core flag (77bedefac). Covered by the same model.
3. Slab styles: own thickness, load-bearing flag, layer rules, a slab built from its style's layers (9f3698f95, 17fd5d4f6, f65c9f138, e67102134, d7bf2e28e). Covered by the same model.
4. Columns and beams: IfcColumn and IfcBeam build, Column and Beam commands with live preview, icons, reference rows, a named size from a style (3f050c227, a3b28e2fb, 5cc3eb3ab, 10feed7e7, 12944748b, 1d26cc84b, b40bf78850). Covered by the member branches.
5. Curtain wall: a style option taking frame profiles from a curtain style, Across and Up from the style spacing, fixed counts, panel place, anchor and lean, the plan following the lean and the cut height (e2946face, 39c00a53b, 47654f931, 43ee957b2, 7b58bdb69, ff7f37e49). To be written fresh on main after the wall follows.
6. Curtain wall on a level, reaching the level above, ToLevelAbove in the reference row (ec1ba9ef2, 01831fb73). To be written fresh on main after the wall follows.
7. Corner precedence for walls of different styles (b3ad29a51). To be written fresh on main after the wall follows.
8. Wall following the object above: WallExtend, WallUnextend, top_line, follow.rs (640e922c5, 22481e8c9, 3301545fe, f2cca7c76, cb24a21f2, 8046a6743, 7d4558536, 5de8f2403, cdae72581, 93e1f8837). In progress on check/wall-follows.
9. Templates: IfcWall and IfcSlab regenerated from the OPO library HEAD, and the OPO engine bump to opo-rs 8ce8f24 (6d4536319, f52472ea8). Check before taking 1 to 3, because they may need the newer engine.
10. Specs only: slab styles, curtain walls, the curtain wall approval (ec1ba9ef2, 2736423e9, 81546940b, 13595c446, 556eedda9). Nothing to build; useful for the design.
11. Formatting and CI fixes (49d10bbed, 15d77506d, 4b204e927, 548489b14, 4a993a0f1, c2e70eb40, f3334c986). Only with the code they tidy.
