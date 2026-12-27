# Transforms on architecture objects: audit (check/transform-daily)

Status: reading of the code. Nothing compiled or run on this PC. Partial pass: the items marked
"not checked" need the running app, or the work on `check/opening-transforms`, which is not merged.

## Done on this branch

- **Scale refuses doors, windows, slabs and beams** with a message that says to scale the walls or
  move these. The model is unchanged. Walls still scale: their path scales, their thickness and
  height stay. Test: `a_door_is_refused_by_scale_and_nothing_moves`.

## What the code already does

- **Copy with its wall:** `copy_details` in `curva-document/src/copying.rs` rehosts a copied door or
  window onto the copy of its wall, so the copies are independent. A wall copied alone has no
  openings, because only doors in the copied set are rehosted.
- **Move and Copy of a wall:** `Shape::translated` moves the wall's path points and its placement;
  a door keeps its distance along the path.
- **Mapping (Rotate, Mirror, Scale) of a door's host:** `Shape::mapped` scales the host distance by
  the factor. It does not change a door's hand on a mirror, and does not move a door onto another
  wall. Both are on `check/opening-transforms` (commits 86832f90 to d216da41), which covers
  openings after transforms, including the swing side and the sill on a window. Not merged.

## Not checked, or known gaps

- **Dimensions and tags tied to architecture objects:** the ties of an architecture object are
  forgotten (`untie_unless_own` in the viewport), so a dimension tied to a wall corner may not
  follow the wall when it moves. Needs the running app to confirm.
- **Mirror and hand of a door:** handled on `check/opening-transforms`, not here.
- **A slab with a hole, a stair with its railing, a space, a section line:** not read in this pass.
- **Objects on another level:** the level of a wall is an OPO field; not read in this pass.
- **Locked and hidden parts of a selection:** not read in this pass.
- **Array, ArrayPolar, Orient, Align, SetPt, Rotate3D, Scale1D and the gumball** on architecture
  objects: not read in this pass.

## Round 2

- Merged `check/opening-transforms` (d216da41) into this branch; the one conflict was copy_with's tail in copying.rs, resolved keeping both the openings' places and the section lines.
- Scale: a selection with only doors, windows, slabs or beams is refused with a reason. A mixed selection scales the walls and others, and the line says how many were left as they are (`done.scale_skipped`). Tests: `a_door_is_refused_by_scale_and_nothing_moves`, `a_mixed_selection_scales_what_it_can_and_names_the_rest`.
- Not done yet, in the order the brief gives: Array and ArrayPolar (walls with doors, joins); objects on another level; locked and hidden parts of a selection; slab holes; stairs with railings; spaces and section lines; Orient, Align, SetPt; Rotate3D (refuse a wall tilt); Scale1D; the gumball.

## Round 3 (by reading; nothing compiled or run)

- **Slab holes:** a slab's holes are inputs of the slab object ("hole {n}"). `OpoObject::placed` moves every input, so holes follow the slab under Move, Copy, Mirror, Rotate and Array. Scale refuses slabs. No code change needed; no test added yet.
- **Stairs with railings:** no stair or railing object exists in the Rust code (only library assets). Nothing to transform yet.
- **Spaces:** no space object exists in the Rust code. Nothing to transform yet.
- **Section lines:** a copy gets its own section-line record (`copy_section_lines`, section_line.rs). A moved section line keeps its record with its object id. No change needed.

## Round 4 (nothing compiled or run)

- **Slab hole test:** `a_slab_hole_moves_with_its_slab` (slab.rs): the hole's first corner moves with the slab.
- **Rotate3D:** a wall turned about a non-vertical axis is refused with `error.tilt_wall`; test `a_wall_is_refused_a_tilting_turn_with_a_reason`.
- **Orient:** hidden and locked objects are left out of its move, turn and stretch. Not tested. Orient's Scale option on a wall still scales its height (it bypasses the change helper that keeps the storey height): open.
- **Align:** goes through the shared change helper, so it gets the hidden and locked skip and the storey-height rule.
- **SetPt:** works on nurbs curves only; architecture objects are not moved by it. Its refusal message for them is not read yet.
- **Gumball (curva-app):** `Document::movable_selection` is used by its moves, turns, stretches and drawn shapes. Not built.
- **Scale1D:** not done.

## Round 5: branch check/transform-daily-2 (nothing compiled or run)

- **Orient with Scale:** its even stretch goes through `Document::transform`, which now keeps a wall's storey height (`keep_storey_height`). Its along-axis stretch (`stretched_objects`) still bypasses it: open.
- **Scale1D:** a wall's path stretches with its points; height stretches only for a vertical axis; storey rule kept; thickness stays. Doors, windows, slabs and beams are left and counted (`done.scale_skipped`). Locked and hidden are skipped. Test: `a_wall_stretched_along_its_path_keeps_its_height`.
- **SetPt:** walls, doors, text and other architecture are refused with `error.setpt_architecture`; nothing moves. Moving a whole wall to a coordinate is not built. Column: no column type in the code yet.
- **Commands that change objects outside the shared helper, and what they do today:**
  - Mirror: uses the shared helper. Walls mirror; a door's hand is handled on opening-transforms; locked and hidden skipped.
  - Bend, Twist, Taper, Flow (deform_all): walls and doors are not bent; now counted and named in the line (`done.bend_skipped` and its siblings (main's keys)). Locked and hidden now skipped. Not run.
  - Flip: changes curves and surfaces only; a wall or door is silently skipped; a locked object is still flipped. Open: needs the skip and a line.
  - Stretch (stretch.rs): stretches curves, bodies and blocks; OPO objects are skipped (a wall with a Stretch does nothing silently). Locked objects not checked. Open.
  - ProjectToCPlane, Smooth, ArrayCrv, Offset, Fillet corners, Close, Insert and Remove knots, Boolean difference, Loft, Revolve: curve and surface commands. A wall or door is silently skipped or refused by their own rules; locked objects are not checked. Not read one by one. Open.
  - Slab: rebuilds its own slab, as its own command.

## Round 6 corrections

- **Stretch: dropped from the list.** There is no box Stretch command in the code; the name came from round five's list. The stretch helper in `edit/stretch.rs` is used by Orient, Scale1D and Flow.
- **Flip:** a selection mixing curves or surfaces with walls or doors flips the curves and surfaces and counts the walls and doors left (`done.flip_left`). A selection of only walls or doors is refused with `error.flip_architecture`. The wall flip itself is PR #1485's.
