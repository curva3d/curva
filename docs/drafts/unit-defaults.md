# Unit-dependent default sizes: audit

Branch `check/unit-defaults`, from `origin/main` (211871676). Read-only audit: nothing was compiled or run.

## How a default reaches the model

- `OptionDef::size(name, default_mm, zero)` declares a length in millimetres. `Recipe::number()` in `crates/curva-commands/src/recipe/mod.rs` divides it by the model's mm-per-unit (`Unit::millimetres()` in `crates/curva-document/src/state.rs`: mm 1, m 1000, ft 304.8, in 25.4). A metre model reads 3000 mm as 3.0.
- `OptionDef::distance`, `signed_distance`, `number`, `distances` and `tolerance` declare a default already in the model unit.
- A remembered typed value for a `size` option is stored in mm (`set_option` in `recipe/run.rs` multiplies by the unit) and read back as `kept / unit`. Plain distances are stored in the model unit and read back unchanged.
- Model coordinates are in the model unit. Walls, slabs and levels convert to mm only at the OPO boundary (`walls_made` in `architecture/wall.rs`, `slabs.rs` `ring`).

Figures below: metre model = mm default / 1000; inch model = mm default / 25.4. Inch figures are rounded to 4 places.

## Architecture

| Command | Option | Declared default | Metre model gets | Inch model gets | Right? |
|---|---|---|---|---|---|
| Wall, WallRectangle, wall shapes (`architecture/wall.rs`, `wall_shapes.rs`) | Height | `size`, 3000 mm | 3.0 m (stored 3000 mm) | 118.11 in (stored 3000 mm) | Yes. Reference case. `with_type` multiplies by the unit once. Test at `wall.rs` ~l.492 compares a mm and a metre model. |
| Wall | Offset | `signed_distance`, 0 | 0 | 0 | Yes (zero is unit-free). |
| Wall | BaseOffset | `signed_distance`, 0 | 0 | 0 | Yes. Stored in metres as `number * unit / 1000`, which matches `opo_properties.rs` and `wall_arrows.rs`. |
| Slab | Offset | `signed_distance`, 0 | 0 | 0 | Yes. `slab.rs` multiplies by the unit once. |
| Slab thickness and layers | (library type) | OPO template, in metres | per layer, unit-free | per layer, unit-free | Yes. Layer thicknesses are in the OPO library, not an option. |
| Door | Width | `size`, 900 mm | 0.9 m | 35.4331 in | Yes. `size()` in `door.rs` converts back to mm. |
| Door | Height | `size`, 2100 mm | 2.1 m | 82.6772 in | Yes. |
| Door | pick reach (`REACH`) | constant, 1000 mm | 1.0 m | 39.3701 in | Yes. Divided by the unit in `host()`. |
| Door | placement margin | 50 mm plus half width | 0.5 m plus half width | 1.9685 in plus half width | Yes. Converted with `/ unit`. |
| Window | Width | `size`, 1200 mm | 1.2 m | 47.2441 in | Yes. |
| Window | Height | `size`, 1350 mm | 1.35 m | 53.1496 in | Yes. |
| Window | Sill | `size`, 900 mm, zero allowed | 0.9 m | 35.4331 in | Yes. |
| Window | pick reach, placement margin | as Door | as Door | as Door | Yes. |
| Levels | new level height (`STOREY_MM`, `offered_elevation`) | 3000 mm | 3.0 m | 118.11 in | Yes. Divided by the unit. |

## Annotation

Dimension, leader, ordinate, radial, angle and arc-length sizes come from the annotation style (`crates/curva-document/src/annotation/style.rs`), not from `OptionDef`. Each style stores its height in mm (ISO) or inches (ANSI). `scale_to` and `height_in` convert them to the model unit.

| Command | Setting | Declared default | Metre model gets | Inch model gets | Right? |
|---|---|---|---|---|---|
| Dim, DimAligned, DimRotated, leader, ordinate, radial, angle | Text height | ISO 3.5 mm, or ANSI 1/8 in | 0.0035 m, or 0.003175 m | 0.1378 in, or 0.125 in | Yes. `scale_to` uses `unit.millimetres()`. |
| Same | Arrow size | text height unless set | as text height | as text height | Yes. |
| Same | Extension offset, extension extension, text gap | 0.3, 0.4, 0.3 times text height | scaled as text height | scaled as text height | Yes. |
| Text (`annotate/text.rs`) | Height | style text height, `usual_height` | 0.0035 m | 0.1378 in | Yes. Paper sizes on a layout divide by the paper unit. |
| SectionLine (`annotate/section_line.rs`) | Depth | `DEFAULT_DEPTH_MM` 10 000 mm | 10 m (stored 10 000 mm) | 393.7 in (stored 10 000 mm) | Real size is right. The label prints the raw mm value (`Depth=10000`) in every unit. See judgement calls. |
| Layouts | Detail margin | 10 mm, paper units | 0.01 paper units | 0.3937 paper units | Yes. Divided by the paper unit. |
| Layouts | Title block | 180 by 36 block units, ISO in mm | scaled to paper | scaled to paper | Not checked in depth (paper, not model). |

## Not in this codebase

Columns, beams, roofs, curtain walls, furniture and spaces have no command, option or default in `crates/`. Nothing to audit.

## Plain model-unit defaults (judgement, not changed)

These are declared as a length or number already in the model unit. Each gives 1 unit (or 0 or 10), so a metre model gets 1000 times the mm value and an inch model 25.4 times. Whether that is wrong depends on intent, which the code does not record, so none is changed.

| Command | Option | Declared default | Metre model gets | Inch model gets |
|---|---|---|---|---|
| Fillet (`nurbs/curves/fillet.rs`) | Radius | `distance`, 1.0, zero allowed | 1 m | 1 in |
| Offset curve (`nurbs/curves/offset.rs`) | Distance | `distance`, 1.0 | 1 m | 1 in |
| Chamfer (`nurbs/curves/chamfer.rs`) | Distances | `distances`, 1.0 | 1 m | 1 in |
| Subd offset (`subd/offset_subd.rs`) | Distance | `number`, 1.0 | 1 m | 1 in |
| Extract by edge length (`mesh/extract_by_edge_length.rs`) | Length | `distance`, 1.0, zero not allowed | 1 m | 1 in |
| Mesh offset, Contour | Distance | step default, 1.0 | 1 m | 1 in |
| Extend (`nurbs/curves/extend.rs`) | Length | step default, 10.0 | 10 m | 10 in |
| Fair (`nurbs/curves/fair.rs`) | Tolerance | step default, 1.0 | 1 m | 1 in |
| SelChain (`select/sel_chain.rs`) | GapTolerance | `tolerance` (model absolute tolerance) | 0.001 m (1 mm) | 0.001 in |
| SectionStyle (`layouts/section_style.rs`) | Scale | `distance`, 1.0 | 1.0 (a ratio, unit-free) | 1.0 |
| Mesh MaxDistance, QuadRemesh EdgeLength | | `distance`, 0 | 0 | 0 |

Note: the plain model-unit defaults above (fillet radius, offset distance, chamfer distances, subd offset, extract by edge length, mesh offset, contour, extend length, fair tolerance and mesh max distance) are kept on purpose. They are to be confirmed in Rhino. Kept as is, to confirm in Rhino: Rhino also starts these at 1 in whatever unit the model has, and remembers the last value.

Section hatch scale (SectionStyle Scale) is a factor, not a length, so a metre or inch model at 1.0 is fine. No change is needed there.

## Judgement calls and doubts

1. SectionLine's Depth label and typed answer are in mm in every unit (`section_line.rs` `ask` and `Answer::Number` branch). The default is the right real size, but a metre model shows `Depth=10000`, not `10`. This matches the stored mm value, so it is a display choice rather than a wrong default.
2. The absolute tolerance (`state.rs` `Unit::tolerance`) is 0.01 mm for millimetres but 0.001 m (1 mm) for metres. That follows the Rhino template values the code cites, so it is left as it is.
3. SectionStyle Scale is a hatch ratio declared as a `distance`. It has no unit effect, but the declaration suggests a length.
4. The plain model-unit defaults in the table above are the main open question. Converting any of them to mm would change how metre and inch models behave, so that needs a decision on intent.
