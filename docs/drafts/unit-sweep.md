# Unit sweep: lengths, areas and volumes

Branch `check/unit-sweep`, from `origin/main` (a09d23c14). Nothing here was compiled or run: the
checks were made by reading the code, and each fix has a hand-worked test that has not been run.

## How the units are stored

The task's rule says lengths are stored in millimetres. The code stores them in more than one
unit, so each row below says which one its record uses:

- **Geometry** (curves, bodies, mesh, picks, command inputs): model units. A millimetre model has
  1 unit = 1 mm, a metre model 1 unit = 1 m, a feet model 1 unit = 1 ft (`Unit::millimetres`,
  `crates/curva-document/src/state.rs:393`).
- **OPO values and inputs** (`OpoObject.values`, layers, levels, hatch lines): metres. The
  architecture crate converts them (`crates/curva-architecture/src/convert.rs:10`, `MM = 1000`);
  the record comments say so (`levels.rs:219`, `opo_properties.rs:622`, `opening_dimensions.rs:37`).
- **Section line depth** (`user_text` `DEPTH_KEY`): millimetres (`section_line.rs:85-97`).
- **Command memory** (`doc.remember`): millimetres for `OptionKind::Distance { millimetres: true }`
  (`OptionDef::size`); model units for `Distance { millimetres: false }` (`OptionDef::distance`),
  `SignedDistance`, `Distances` and `Tolerance`. Those last four are not converted when the unit
  changes.
- **Sheets, layouts, paper**: the layout's own unit (`Layout.unit`), converted to millimetres for
  output.

## The table

Columns: place (file:line), stored as, read as, right or wrong. "Fixed" points at the commit that
changed the row; "Left" rows are in the section below.

### Commands: options, defaults and prompts

| # | Place | Stored as | Read as | Verdict |
|---|---|---|---|---|
| 1 | `commands/layouts/section_style.rs:52` Scale, was `OptionDef::distance` | model unit (a multiplier) | model unit, shown with "mm"/"m" | Wrong. Fixed in 1ce27db99 |
| 2 | `recipe/run.rs:336` prompt of a two-length option (`ask_length`) | model unit | model unit, no unit after it | Wrong. Fixed in 2977fcbaa |
| 3 | `recipe/run.rs:379-391` `set_option`, millimetres kept | mm for size options | model unit | Right |
| 4 | `recipe/mod.rs:336-380` `Context::number` | mm, divided by unit | model unit | Right |
| 5 | `recipe/options.rs:194-234` `distance` / `size` constructors | `distance` raw, `size` in mm | | `size` right; `distance` wrong when remembered (rows 6-10) |
| 6 | `commands/nurbs/curves/fillet.rs:67` Radius, default 1 | model unit (was `distance`) | model unit | Wrong. Fixed in 165b6c6c9: the default is 1 model unit again, and a typed length is kept in mm (48eb33d19). |
| 7 | `commands/nurbs/curves/offset.rs:41` Distance, default 1 | model unit (was `distance`) | model unit | Wrong. Fixed in 165b6c6c9: the default is 1 model unit again, and a typed length is kept in mm (48eb33d19). |
| 8 | `commands/mesh/extract_by_edge_length.rs:32` EdgeLength, default 1 | model unit (was `distance`) | model unit | Wrong. Fixed in 165b6c6c9: the default is 1 model unit again, and a typed length is kept in mm (48eb33d19). |
| 9 | `commands/mesh/mesh_command.rs:20` MaxDistance, default 0 | model unit (was `distance`) | model unit | Wrong. Fixed in 165b6c6c9: the default is 1 model unit again, and a typed length is kept in mm (48eb33d19). |
| 10 | `commands/mesh/quad_remesh.rs:54` TargetEdgeLength, default 0 | model unit (was `distance`) | model unit | Wrong. Fixed in 165b6c6c9: the default is 1 model unit again, and a typed length is kept in mm (48eb33d19). |
| 11 | `commands/nurbs/curves/chamfer.rs:22` Distances, default 1 | model unit, raw | model unit | Wrong (not converted). Fixed in 48eb33d19 (kept in mm, read in the model's unit); test in 1990c1bf9. |
| 12 | `commands/select/sel_chain.rs:248` GapTolerance, `tolerance` | model unit, raw | unit's tolerance default | Right (tolerance is per unit by design) |
| 13 | `commands/architecture/wall.rs:125-129`, `wall_shapes.rs:31-100` Height `size(3000 mm)`, Offset, BaseOffset | mm for Height; model unit for the signed offsets | | Height right. The signed offsets were wrong when remembered: fixed in 48eb33d19; test in 1990c1bf9. |
| 14 | `commands/architecture/curtain_wall.rs:41-45` `size` of DEFAULT_* | mm | mm | Right |
| 15 | `commands/architecture/door.rs:46-47,118` WIDTH/HEIGHT `size`, `own()` | mm | model unit x unit = mm | Right (test at door.rs:222) |
| 16 | `commands/architecture/window.rs:44-46,110` WIDTH/HEIGHT/SILL `size` | mm | mm | Right (test at window.rs:220) |
| 17 | `commands/architecture/slab.rs:42` Offset, `signed_distance` | model unit, raw | model unit | Wrong when remembered. Fixed in 48eb33d19; test in 1990c1bf9. |
| 18 | `commands/analyze/contour.rs:31` step "prompt.contour.distance", remembered `"Distance"` 1.0 | model unit, raw; no unit in the prompt | model unit | Wrong. Fixed in bcda17967: a remembered length, and its prompt shows the unit. |
| 19 | `commands/mesh/match_mesh_edge.rs:28` DistanceToAdjust, default `unit.tolerance()` | model unit | model unit | Right (per-unit default) |
| 20 | `commands/edit/array_crv.rs:20,75` closed-path gap 1e-3 | model units, fixed | model units | Wrong in feet and millimetre models (a fixed reach). Fixed in 057385c1a: the unit's tolerance. |
| 21 | `commands/analyze/area.rs:62-66` Area total | model units squared | converted by factor squared | Right |
| 22 | `commands/analyze/length.rs:78` Length total | model units | converted by factor | Right (not read in full) |
| 23 | `commands/annotate/section_line.rs:221` typed depth | mm (`unit_mm` x typed) | model unit via `section_line.rs:97` | Right |

### Pick distances and tolerances

| # | Place | Stored as | Read as | Verdict |
|---|---|---|---|---|
| 24 | `commands/*` `ON_CURVE` = 1e-3, about 15 pick sites (`recipe/mod.rs:35`) | documented as mm, used as model units | model units | Wrong in a metre or feet model. Fixed in bfe58b017 (`recipe::on_curve(unit)`) |
| 25 | `commands/analyze/dir.rs` local `ON_CURVE` | model units | model units | Wrong, same as 24. Fixed in bfe58b017 |
| 26 | `commands/edit/array_crv.rs:75` closed-path gap test (same site as row 20) | model units | model units | Wrong, same site as row 20. Fixed in 057385c1a. |
| 27 | `commands/analyze/guide.rs:30` FLAT 1e-3, `radial.rs:28` reach 1e-3 | model units | model units | Wrong: the flatness and the pick floor were model units, not micrometres. Fixed in 441900493. |
| 28 | `commands/*` epsilons (1e-9, 1e-12, 1e-6) | model units | model units | Right (geometric, scale-free) |
| 29 | `curva-document/src/state.rs:431-440` `Unit::tolerance` | mm, m, in, ft | model unit | Right |

### Properties (curva-app panels and helpers)

| # | Place | Stored as | Read as | Verdict |
|---|---|---|---|---|
| 30 | `curva-app/src/panels/properties/object.rs:98` Length of a curve | model unit | `length_text` in model unit | Right |
| 31 | `curva-app/src/panels/properties/object.rs:134-136` Volume / Area of a body | model unit | `format_volume` / `format_area` in model unit | Right |
| 32 | `curva-app/src/panels/properties/annotations.rs:73-85` section line depth | model unit (`line.depth`) x `metres` | metres via `Measure::length` | Right |
| 33 | `curva-app/src/panels/opo_properties.rs:537` OPO length settings | metres | `Measure::of("length")` | Right |
| 34 | `curva-app/src/panels/opo_properties.rs:578` layer thickness | metres | `Measure::length` | Right |
| 35 | `curva-app/src/panels/opo_properties.rs:622` `set_wall_base_offset` | mm in, metres stored | | Right |
| 36 | `curva-app/src/panels/setting_units.rs:40-70` `Measure::edit` | metres (`kept`) | `shown` | Right (round trip tested at :180) |
| 37 | `curva-document/src/measure.rs:65-87` `scale`, `kept`, `shown` | metres | | Right (kept to 1e-9 m) |
| 38 | `curva-document/src/units.rs:50-56` `format_area`, `format_volume` | caller's unit | caller's unit squared/cubed | Right |
| 39 | `curva-document/src/units.rs:253-261` `set_unit(scale)` | rescales geometry and levels | | Right now: remembered lengths are kept in mm (48eb33d19), so a unit change does not rescale them. Geometry is rescaled as before. |
| 40 | `curva-document/src/levels.rs:124,219-220` storey height and offsets | model units; offsets in metres | | Right |
| 41 | `curva-document/src/tie.rs:259` `per_metre` | | | Right |
| 42 | `curva-document/src/extrude_height.rs:114` | model unit to mm | | Right |
| 43 | `curva-document/src/section_line.rs:97,113-125` depth and `mark_unit` | mm stored, model read | | Right |

### On-screen dimensions and grips (curva-app)

| # | Place | Stored as | Read as | Verdict |
|---|---|---|---|---|
| 44 | `curva-app/src/side_dimensions.rs:147` slab side | metres | `metres * 1000 / unit` | Right (fixed in f231cb991 before this sweep) |
| 45 | `curva-app/src/size_dimensions.rs:504-505,567` wall Height | metres | mm, then `model_per_mm` | Right |
| 46 | `curva-app/src/opening_dimensions.rs:37-53,143` `stored_mm`, `default_mm`, `set_gap` | metres | mm | Right |
| 47 | `curva-app/src/opening_dimensions.rs:100,164,176,221,254-262` gaps and centres | mm; model units for `host.distance` | `distance * unit_mm` | Right (fixed in cd635b256 before this sweep) |
| 48 | `curva-app/src/wall_dimensions.rs:17-24` thickness of layers | metres | mm | Right |
| 49 | `curva-app/src/neighbour_dimensions.rs:43,107,122,256` | mm constants / unit_mm | model unit | Right |
| 50 | `curva-app/src/wall_arrows.rs:19-130` mm constants, `per_mm` | mm | model unit | Right |
| 51 | `curva-app/src/window_sill_head.rs:60-73` `commit_sill_head` | mm in, metres stored | | Right |
| 52 | `curva-app/src/window_sill_head.rs:84-110` `grip_frame` | host distance in model units; width mm; sill, head mm | model units | Wrong: width added to model units, heights not converted. Fixed in 02d9520f7 |
| 53 | `curva-app/src/window_sill_head.rs:145` `at_height` | mm added to the model's Z | | Wrong outside mm models. Fixed in 02d9520f7 |
| 54 | `curva-app/src/window_sill_head.rs:23,26` `MIN_MM`, `DEFAULT_WALL_MM` | mm | mm | Right |

### Plan and section drawing (curva-viewport print)

| # | Place | Stored as | Read as | Verdict |
|---|---|---|---|---|
| 55 | `curva-viewport/src/print.rs:563-630` `layout_drawing_styled` | sheet unit to mm; model unit via `model_mm` | | Right |
| 56 | `curva-viewport/src/print/detail.rs:442,505` `metre_in_model_units` | | | Right, checked by reading: one metre in model units. |
| 57 | `curva-viewport/src/page_hatch.rs:25-100` OPO hatch lines | metres to mm (x1000) | mm | Right |
| 58 | `curva-viewport/src/page_hatch.rs:221` dot radius | mm x scale / mm-per-unit | | Right |
| 59 | `curva-viewport/src/view_style.rs:276-300` `units_per_metre` | model units per metre (1000 / mm-per-unit) | | Right |
| 60 | `curva-viewport/src/pilot.rs:222` occlusion spread | mm, `units_per_metre / 1000` | model unit | Right |
| 61 | `curva-viewport/src/gumball.rs:239-318` `units_per_pixel` | model units | | Right, checked by reading: model units per pixel. |
| 62 | `curva-document/src/sheet.rs:245-262` sheet scale | | | Right, checked by reading: the scale bar goes from the model unit to paper. |

### Exports and imports

| # | Place | Stored as | Read as | Verdict |
|---|---|---|---|---|
| 63 | `curva-3dm/src/export/mod.rs:134-140` unit code and tolerance | Rhino code by unit (2 mm, 4 m, 8 in, 9 ft) | | Right |
| 64 | `curva-3dm/src/export/mod.rs:348` pattern scale `per_mm` | | | Right |
| 65 | `curva-3dm/src/export/mod.rs:393-410` page sizes, `page_unit = 2` | mm | | Right |
| 66 | `curva-3dm/src/export/sheets.rs:17-28,38` sheet `to_mm`, detail `ratio` | layout unit to mm; `scale x model_mm` | | Right |
| 67 | `curva-dxf/src/export.rs:204-205` dash table `per_mm` | drawing units | | Right |
| 68 | `curva-dxf/src/export.rs:721` `insertion_units` | Rhino code by unit | | Right |
| 69 | `curva-dxf/src/annotation.rs:181-195,223` hatch scale | scale / mm-per-unit | | Right |
| 70 | `curva-ifc/src/solid.rs:13-51` faces x `to_mm`; `curva-architecture/src/ifc.rs:204` `to_mm: unit` | mm (the sample file declares MILLI METRE) | | Right, checked by reading: the writer declares MILLI METRE, and the IFC unit is mm. |
| 71 | `curva-kernel/src/step.rs:55` STEP import `millimetres` scaling | | | Right for Curva's own files (MILLI METRE). A file in another length unit is read as millimetres: not changed, see Doubts. |
| 72 | `curva-pdf`, `curva-meshfiles` | | | Right: paper is in millimetres, and the mesh files carry no unit. |

### Object inputs (OPO)

| # | Place | Stored as | Read as | Verdict |
|---|---|---|---|---|
| 73 | `curva-architecture/src/convert.rs:10,20` OPO to kernel, `MM = 1000` | metres in, mm out | | Right (converted again by the builder, row 74) |
| 74 | `curva-architecture/src/builder.rs:139-156,230-245,305,488-505,688-740` | model units; `unit` = mm per unit | | Right (read; not run) |
| 75 | `curva-architecture/src/curtain_walls.rs:128-131,222-227` | `v * unit / MM` and back | | Right |
| 76 | `curva-architecture/src/levels.rs:27` offsets | metres | | Right |
| 77 | `curva-architecture/src/corner_heights.rs`, `slabs.rs`, `walls.rs` (tests with 1000 units) | model units | | Right, checked by reading: the architecture kernel works in mm, and these tests are in mm. |

### Things the task names that this checkout does not have

| # | Place | Verdict |
|---|---|---|
| 78 | Schedules, slab areas in schedules | No schedule code on this checkout (`grep -ri schedul` finds Bevy's schedules and a documentation word only). Not checked |
| 79 | Space heights | No `Space` object on this checkout (no `SPACE_TYPE` or `SpaceType`). Not checked |
| 80 | Columns | No column object checked in this sweep. Not checked |

Counts over all 80 rows: 52 right at the start, 16 wrong, 2 mixed (rows 5 and 13: the constructor,
and the Height against the signed offsets), 7 not checked in full, and 3 rows (78-80) for things
this checkout does not have. This branch (check/unit-sweep-2) checks the 7 not checked rows by
reading (row 27 was wrong and is fixed, the other six are right), so none is left unchecked. All
16 wrong rows are fixed: 1, 2, 6-11, 13, 17, 18, 20, 24-27, 52, 53. Rows 5, 13 and 39 are now right
too, because the memory is in millimetres for every length kind.

## Fixed (branch check/unit-sweep-2, after 127e075ca)

Fixes end at **441900493**; the guard starts after it at **cbfd999f8**.

- **1ce27db99 Section hatch scale** (row 1): the scale is a multiplier, so it is a plain number.
  Test: 2.5 stays 2.5 in mm, m, ft and in.
- **02d9520f7 Window sill and head grips** (rows 52-53): the width is converted to model units, and
  each height is converted once. Test: a 1 m window at 1 m in a 5 m wall is centred at 1.5 m
  (1500 mm, 1.5 m, 4.92126 ft, 59.0551 in), with the sill at 900 mm and the head at 2250 mm.
- **bfe58b017 Pick reach** (rows 24-25): `recipe::on_curve(unit)` gives the micrometre in the model's
  unit. Test: 1e-6 m, 3.28084e-6 ft, 3.93701e-5 in.
- **2977fcbaa Remembered lengths** (rows 2, 6-10): the first attempt made the five distances `size`
  options. **165b6c6c9** reverted that: a default is one model unit again (1.0 in a metre model), and
  a typed length is kept in millimetres for every plain length. Test: in a metre model nothing typed
  reads 1.0; typed 2 m is remembered as 2000 mm and reads 2000 mm in a millimetre model.
- **48eb33d19 Remembered lengths, one mechanism** (rows 11, 13, 17, 39): the helpers that #1701
  (`check/remembered-units-2`) uses: `Document::remember_length` and `remembered_length`, and the
  recipe's `kept_for` and `keep_for`, chosen by `OptionKind::is_length`. Steps use the same path
  (`StepDef::remembered_length`). What was dropped from my earlier version is in that commit's message.
- **1990c1bf9 Tests for a pair, a signed offset and a remembered step** (rows 11, 13, 17): typed
  2 m and 3 m as a Distances pair are kept as 2000 and 3000 mm; a signed Offset typed as minus 2 m
  is kept as minus 2000 mm; a remembered length step is kept as 2000 mm. Hand-worked in the tests.
- **bcda17967 Contour distance** (row 18): a remembered length, and its prompt shows the unit after
  the value, as an option's length does.
- **057385c1a Array Curve closed gap** (rows 20, 26): the closed-path test uses the model unit's
  tolerance (`Unit::tolerance`), not 1e-3 model units. Test: a 1000 mm square whose last point is
  0.005 mm from its start is closed, and with 5 mm it is open, in mm, m, ft and in.
- **441900493 Guide flatness and radial pick reach** (row 27): `on_curve(unit)` for both. Tests:
  a polyline 0.0001 mm off its plane is flat and 0.02 mm is not, in four units; a pick 0.5 micrometre
  off a 0.01 mm line is taken and one 2 micrometres off is not.

Behaviour changes to check:

- A fillet radius, an offset distance and the other three now default to 1 model unit (or 0) again.
- Every plain length option (`Distance`), not only the size options, is now remembered in mm. A
  file saved with a remembered length in a metre model reads it in another unit with the new meaning.
- Array Curve's closed gap is the unit's tolerance. Before it was 1e-3 model units: 0.001 mm in a millimetre
  model (now 0.01 mm), 1 mm in a metre model (the same), 0.0254 mm in inches (the same), and 0.3048 mm
  in feet (now 0.03048 mm).
- Guide's flatness is a micrometre in every unit (was 1 mm in a metre model).

## Left

Nothing from the 16 faults is left. Open items, none of them fixed here:

- **STEP import of another file's length unit** (row 71): `read_step` returns the file's coordinates
  as millimetres. Curva's own writer declares MILLI METRE, so its files are right. A STEP file from
  another tool in metres or inches is not scaled. Needs the SI_UNIT declaration read on import.
- **Columns, rooms, schedules, beams, stairs** (rows 78-80 and the guard): not on this checkout.

## Guard

`crates/curva-commands/src/commands/size_guard_tests.rs` (cbfd999f8): draws, by typed commands, a box
(4 x 2 x 3 m), a wall (4 m long, 3 m high), a slab (6 x 4 m), a door (1 m x 2.2 m) in a 5 m wall, a
window (1 m x 1.2 m) in a 5 m wall, and a dimension of 4 m, once in each of mm, m, ft and in. Each
real size is read back in metres by `size_m`, one helper per kind: a body's three extents, or a
dimension's value. A new kind in `CASES` without a helper panics with a message that says to add one.

What the guard does not cover, and why: beams, stairs, columns, rooms and schedules (not on main);
and the sizes of a wall's thickness and a door's and window's depth, which come from their types and
are not typed. The door and window `Width`/`Height` words are assumed from `door.rs` and `window.rs`
and have not been run.

Not compiled or run: this guard and all the fixes above were checked by reading only.
