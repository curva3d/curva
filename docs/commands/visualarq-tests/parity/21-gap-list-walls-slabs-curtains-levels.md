# Gap list: walls, slabs, curtain walls and levels

Checked on 22 December 2026 against the parity notes in this folder (`01-walls`, `05-levels`,
`07-slabs`, `13-curtain-walls`) and the OPO library's own `object.yaml` files, not only the copies
Curva bundles. Each gap says where it sits: **Command**, **Style**, **Properties** or **Drawing**.
"OPO ready" means the library already has the input; "waits on OPO" means it does not yet.

## Curtain walls

1. **Fixed count or size of columns and rows, with their anchors** — missing from the command.
   **Command, OPO ready.** The stick has `columns_mode` (module, count, size) and `rows_mode`
   (storeys, count, size), with start, centre and end anchors. The parity note "waits on OPO
   (library 140)" is out of date for these.
2. **Panel place (interior, centre, exterior)** — missing from the command. **Command, OPO ready**:
   the stick has `panel_place` and `glass_plane`; our Alignment sets only the glass plane.
3. **Lean of the top point** — missing. **Command, OPO ready**: the stick's surface input has `lean`.
4. **Extend up to what is above, extend down, and unextend** — missing. **Command.** Extending to a
   level top works now. A sloped surface needs an outline that is not a rectangle (OPO issue 67).
5. **Frame profile of your own, and its turn** — missing. **Style, waits on OPO** (library 140 for
   profiles; 157 for the turn). The stick takes a width and a depth only.
6. **Types 3 and 4 (parts stacked, or side by side)** — missing. **Command, to check**: the library
   has `curtain-wall-unitised` and `curtain-wall-structural-glass`, which may cover them. Their
   inputs are not checked yet.
7. **Open properties, style properties, and the short cuts in the right-click menu** — missing.
   **Properties.**
8. **Start style** — differs: ours uses cells of about 1.5 m and storeys of 3 m; VisualARQ starts at
   1000 mm cells. **Command, a default change, left as it is for now.**
9. **Curved curtain walls, and their points** — **waits on OPO** (issue 65; issue 70 for arcs).

## Walls

1. **Extend up to what is above, and unextend** — missing. **Command.**
2. **Joints: no Properties page** — the command sets them, nothing shows or edits them there.
   **Properties.**
3. **Layer order** — differs: VisualARQ lists the first layer on the inside, ours on the outside.
   **Style.** Only the list in the Styles panel changes; layers are stored as they are.
4. **Layer function, layer attributes, and each layer's own hatch** — missing. **Style, Drawing.**
5. **Wrapping** — differs: each layer sets its own wrap, where VisualARQ sets it per style.
   **Style.**
6. **Top and bottom offset** — the library has `top_offset` and `bottom_offset` on the wall types,
   for the whole wall (not checked per layer). **Style, OPO partly ready.** The parity note's
   "waits on OPO (library 154)" applies to the per-layer offsets only.
7. **Area, volume and length shown** — missing. **Properties.**
8. **Plan visibility (hidden, projection, overhead), and the section style of one wall** — missing.
   **Drawing.**
9. **Joint sort order, for three walls with one at a sharp angle** — differs. **Command.**
10. **Joints between wall and slab layers** — **waits on OPO** (issue 68).

## Slabs

1. **The command goes on with the next slab until Enter** — ours ends after one. **Command.**
2. **Edge cut (plumb, square, flat) for a slope** — **waits on OPO**: the library has no slab
   template (the parity note cites library 145; the slab in Curva is bundled from an older copy).
   **Style.**
3. **Layer attributes, and each layer's own hatch** — missing. **Style, Drawing.**
4. **Plan visibility, and the section style of one slab** — missing. **Drawing.**
5. **Link to guides** — the other way round from VisualARQ. **Properties.**
6. **Joints between slab and wall layers** — **waits on OPO** (issue 68).

## Levels

1. **Plain Rhino objects, and curtain walls and columns, do not follow a level** the way VisualARQ
   does. **Command.**
2. **The last level can be deleted on main already** (`levels.rs`, the test deletes all three levels
   of a house). The parity note that said ours keeps it is out of date. **No gap.** There is no
   building model on main, so there is no last building to keep or delete.
3. **Level marks in front and side views, the align and ceiling plans, and a plan inserted as a
   drawing** — missing. **Drawing.**
4. **Isolate a building, show a building, and a level boundary** — missing. **Properties** or view.
5. **Bottom offset of a level** — missing. **Properties.**
6. **Sub-levels, and saved level states** — missing; listed as "later" in VisualARQ's notes.
   **Command.**
