# Spec: one interaction layer for OPO objects

**Status:** Draft for the coordinator's review, 22 December 2026. Not built yet.
**Sources:** `docs/commands/visualarq-interaction.md` (PR #1382), the tested notes in `docs/commands/visualarq-tests/` (PR #1381), and Curva's code on `origin/main`: `crates/curva-app/src/grips.rs` (`paint_wall_marks`, `paint_grips`, `grips_hit`), `wall_edit.rs` (corner grips, door arrows), `slab_edit.rs`, `panels/opo_properties.rs`.

## 1. The rule

Every OPO object kind plugs into one layer. The layer knows nothing about walls or doors. A kind says what its handles are, and the layer does the rest: picking, dragging, undo, and the Properties and insert pages.

The layer has four parts, each one its own module:

1. **Handles.** Plain data: a position in the model, a shape (grip, side arrow, top arrow, bottom arrow, direction arrow, flip arrow), and what a drag does to the object's values.
2. **Insert dialog.** Pages built from the kind's settings list, with a plan and a 3D preview of the kind's style.
3. **Properties page.** The same settings list, in the Properties panel, with the groups General, Display, Geometry and Location.
4. **Dimensions** (later step). Labels built from the handles' positions and the object's values.

## 2. Main choices

**C1. Handles are data, not drawing.** A kind returns `Vec<Handle>` from its object and its view. Each handle has `id`, `at` (model point), `kind`, `drag` (a function from the new point to a set of value changes), and `pick_radius`. The layer draws and picks from that list. A new display architecture would replace only the drawing of handles, not the list.

**C2. Drawing goes through the existing overlay.** Handles are painted by `paint_wall_marks` in `grips.rs`, next to the corner grips. No renderer change is needed for walls. If the overlay cannot draw a shape (a side arrow or a top arrow), the first step adds the shape to the overlay and does not touch the renderer. If that would need renderer changes, I will stop and report what it needs.

**C3. One undo step per drag.** A drag builds the value changes once and commits them as one undo step, with Esc restoring the model, as `wall_edit.rs` does now.

**C4. Settings are one list per kind.** Each kind has one list of settings, with a group (General, Display, Geometry, Location), a type, a label and a default. The insert dialog and the Properties page both read that list. A setting is written once. This follows the tested notes: the same settings afterwards in the panel as in the insert dialog.

**C5. Insert dialog for walls first.** The dialog opens when the wall command starts, shows the style and options, and follows typed options on the command line. The live preview is the wall being placed, with its length beside it. Values come back for the next wall (remembered until the file closes; tested in VisualARQ to come back on restart as well, which is a later step).

**C6. Properties page for walls.** The panel shows the wall page with the groups from C4, a "Varies" marker for different values, and changes all selected walls in one step.

**C7. Handles for walls, in order:** start and end point (stretch and turn), side arrows (stretch without turning), top arrow (height), bottom arrow (move up), and the door arrows that already exist. Extend and unextend come later, when extension to other objects exists.

**C8. Dimensions last.** Dimensions use the handles' positions. They draw through the overlay and wait on no display decision. They are listed as a separate step so that the insert dialog and the Properties page can ship first.

## 3. What this layer does not do

- It does not change the OPO format. Missing geometry (arcs, curved paths, core and normal joins with slabs and columns, layer top and bottom offsets) waits on opo-format, with issues filed there.
- It does not add a renderer. Where the overlay cannot draw something, the step stops and reports what it needs.
- It does not cover the object commands (walls, slabs, curtain walls, levels; columns, beams, roofs; doors, windows, stairs). Those belong to the other threads. This layer is what they plug into.

## 4. Order of work

1. Settings list for walls (C4), with a test that every setting is in both pages.
2. Insert dialog for walls, with the live preview (C5).
3. Properties page for walls (C6).
4. Handles for walls, start and end, then side, top and bottom arrows (C1, C2, C3, C7).
5. Dimensions (C8).

Each step is its own pull request, with tests that fail without it.

## 5. Questions for the coordinator

- Is C2 right: the overlay in `grips.rs` is the drawing for handles, and the renderer is not changed?
- Is C4 right: one settings list per kind, read by both the insert dialog and the Properties page?
- Should the walls' insert dialog ship before the Properties page, as in the order above?
