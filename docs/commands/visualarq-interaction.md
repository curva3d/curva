# How VisualARQ objects are used, and what Curva has

The interaction gaps behind the architecture commands: for each VisualARQ object, how a person edits it on screen, and whether Curva has the same. It is the companion to `visualarq-reference.md` (which lists the commands) and is written the same way: clean room, from VisualARQ's public help (help.visualarq.com) and Curva Lite's research (`docs/visualarq-capabilities.md`, curva-lite commit ad87ff2). Nothing is copied from VisualARQ's code, icons, images or text, and it has not been decompiled.

**What was checked and how**

- **Curva today** was read from the code in `crates/curva-app` and `crates/curva-commands/src/commands/architecture` on `origin/main` at 2d4eb4b8: `wall_edit.rs` (wall corner grips, door hinge and swing arrows), `slab_edit.rs` (slab corner grips), `dots.rs`, `grips.rs` (control points of curves), `panels/opo_properties.rs` (the Properties panel for OPO objects), and `wall.rs`, `door.rs`, `window.rs`, `slab.rs`, `levels.rs`, `member.rs` (the commands, which take typed values from the command line).
- **VisualARQ** is from its public help pages and Curva Lite's notes. **Nothing has been seen in the installed VisualARQ program yet.** Each row marked "to check" needs an observed run before it is built.
- **Caveat on section 2.** The grip, arrow and dimension details in section 2 were drafted from general knowledge of VisualARQ's interface and were not all confirmed against the help pages. Treat every VisualARQ-side detail in section 2 as unverified until it is checked against help.visualarq.com and the running program. The Curva-side column is from the code, as listed above.

**Marks:** *Has* means the interaction exists in Curva; *Partly* means the object has some of it; *Not* means no code found; *To check* means the VisualARQ behaviour is not yet confirmed.

## 1. Shared interactions (every object)

Worst gap first.

| # | Interaction | VisualARQ | Curva today | Mark |
|---|---|---|---|---|
| S1 | **Insert dialog** while placing: pick a style, set values, see a plan and 3D preview before the first click | Opens when the command starts; values stay for the next object | Commands read typed values from the command line only | Not |
| S2 | **Live preview while placing** (the object follows the cursor and changes as values change) | Yes, plan and 3D | Generic preview curves exist; no OPO object preview found | Partly |
| S3 | **Properties panel** with sections per object (general, dimensions, layers, materials, IFC/custom fields) | Edit the selection in a VisualARQ panel and in Rhino's Properties | A generic OPO Properties panel exists; object sections are not defined per kind | Partly |
| S4 | **Control points and grips** that stretch, raise or move an object, each with a defined effect | Every object has grips with a stated effect | Wall corners and slab corners only | Partly |
| S5 | **On-screen dimensions** that follow the grip being dragged (length, height, offset, angle) | Shown while dragging and placing | Not found for OPO objects | Not |
| S6 | **Direction and flip arrows** showing which side is the front, the hinge side or the start | Shown on the object when selected | Door hinge and swing arrows only | Partly |
| S7 | **Right-click and double-click actions** (double-click opens the object's properties or style; right-click lists the object's commands) | Yes, per object | Not found for OPO objects | To check |
| S8 | **Snapping while placing and dragging** (ends, midpoints, grid, the object's own grips and the other objects' lines) | Uses the Rhino snaps plus object snaps | Rhino-style snaps exist for curves; object snaps for OPO objects not found | Partly |
| S9 | **Multi-selection**: which properties are shared, and what a change does to all of them | Shared values show; differing values show as blank | Properties panel shows the selection; blank-for-differing not checked | To check |
| S10 | **Linked objects update**: a change to a style, a level or a host (wall under a door) updates the objects that use it | Yes, live | Style and host updates exist in the OPO builder; the UI feedback is not checked | Partly |
| S11 | **Style editing from the object** (edit the style this object uses, or make a new style from it) | Yes | Not found in the UI | Not |
| S12 | **Undo of each edit as one step**, with Esc to cancel a drag | Yes | Wall and door edits follow this (`wall_edit.rs`) | Has (walls, doors) |

## 2. Per object

Worst gap first within each group. "Grips" are the control points and arrows of the object.

### Walls, slabs and roofs

| Object | Grips and what they do | Arrows and dimensions | Insert dialog and preview | Curva gap |
|---|---|---|---|---|
| Wall | Corner grips move a corner; joined walls follow. VisualARQ also gives height and top grips (raise a wall's top, move its base), and grips at the path's middle to add a corner. | Plan dimensions per segment and height; direction arrow for the wall's front side. | Insert dialog with a plan and 3D preview; live preview while picking points. | No insert dialog. No height grip or middle-of-path grip found. No dimensions on screen. No direction arrow. Corners are partly done. |
| Slab | Corner grips for the outline and each hole. VisualARQ also grips the slab's top and bottom edge, and the sides of an added or cut area. | Dimensions on each edge; edge type shown (flat, plumb, square). | Insert dialog with plan and 3D preview. | No insert dialog. Edge type not shown. Add and cut area grips not found. |
| Roof | Grips at the ridge, eaves and each side slope; slope angle on each side. | Slope angle and direction arrow. | Insert dialog with plan and 3D preview. | Not built. Start with the slope-per-side grips. |

### Openings

| Object | Grips and what they do | Arrows and dimensions | Insert dialog and preview | Curva gap |
|---|---|---|---|---|
| Door | Moves along the host wall; snaps into the host. | Hinge and swing arrows (present, `wall_edit.rs`). Opening side and how far open shown. | Insert dialog with plan and 3D preview, with a size list. | No insert dialog. Position dimensions from the wall ends not shown. Open angle not shown. |
| Window | As door; sill height grip. | Opening side arrow; sill height dimension. | Insert dialog with a preview. | Not built. Depends on door grips. |
| Opening | Moves along the wall, and width and height grips. | Width and height dimensions. | Insert dialog. | Not built. |
| Opening array | Count and spacing grips along the wall. | Spacing dimension. | Dialog for count and spacing. | Not built. |

### Structure and vertical members

| Object | Grips and what they do | Arrows and dimensions | Insert dialog and preview | Curva gap |
|---|---|---|---|---|
| Column | Moves in plan; grip for the height. Insert marks show the column's centre. | Plan dimensions to the grid. | Insert dialog with profile preview. | No insert dialog. Profile preview not found. |
| Beam | Ends move along the path; end-cut grips. | Length and offset from the level. | Insert dialog with profile preview. | Not built. Start with the end grips. |
| Stair | Grips for the first and last tread; a grip for the run direction. | Arrow for the climb direction, number of risers, run and rise dimensions. | Insert dialog with plan and 3D preview. | Not built. The arrow and numbering are in plan. |
| Railing | Grips for each path point; a grip for the height. | Height dimension. | Insert dialog. | Not built. |
| Curtain wall | Grips for each point of the path, and for the grid divisions. | Division dimensions; panel arrows. | Insert dialog with plan and 3D preview. | Not built. |

### Furniture and documentation

| Object | Grips and what they do | Arrows and dimensions | Insert dialog and preview | Curva gap |
|---|---|---|---|---|
| Furniture and element | Move, rotate and scale grips on the block. | Rotation angle. | Insert dialog with block preview. | Not built. Gumball (`gumball.rs`) exists and may serve. To check. |
| Space | Grips at the room's corners (through its contour). | Area and perimeter shown in the label. | Insert dialog. | Not built. |
| Tag | Drag the label; leader grip to the object. | Label shows the field. | Dialog to pick the field. | Not built. |
| Table | Column widths; edit values in the panel. | Row and column totals. | Table dialog for the fields. | Not built. |
| Guide | Grip at each end; labels move with the line. | Distance to the next guide. | Insert dialog for the label. | Not built. |
| Section line | Grips at each jog point; a grip for the depth; a viewer arrow. | Depth dimension; viewer arrow shows the side. | Insert dialog for the reference. | Not built. |
| Plan view and section view | Frame grips on the sheet detail. | Scale and depth shown. | Insert dialog for the level. | Not built. |

## 3. Worst gaps, first

1. **Insert dialog and live preview (S1, S2).** Every object is placed with a dialog in VisualARQ. Curva has none for OPO objects, so nothing can be learned about a type before it is placed.
2. **On-screen dimensions and grips (S4, S5).** Walls and slabs have corner grips, but no dimensions and no height or direction grips. Without them the screen does not say what the object is.
3. **Object sections in the Properties panel (S3).** The generic panel exists. Each object kind needs its own sections with the VisualARQ names.
4. **Direction and flip arrows on every object (S6).** Only doors have them.
5. **Double-click and right-click (S7).** Not found for OPO objects.
6. **Style from the object (S11).** Without it a style change means going to a separate panel.
7. **Multi-selection rules (S9) and object snaps (S8)** need checking against VisualARQ before they are built.

## 4. What is not decided here

- Whether one shared interaction layer serves every object, or each object keeps its own grips. A spec for the shared layer (grips, on-screen handles, Properties panel, insert dialog) is the next step, to be posted for review before building.
- Whether a part of this commits Curva to a display architecture. The on-screen dimensions and handles draw in the viewport, so they wait on the display decision (memory `pause-display-dependent-work`). The insert dialog and the Properties sections do not draw in the viewport and can go first.
- Missing OPO geometry (a profile, a block or a join the OPO format does not describe) goes to issues on the opo-format GitHub, not into Curva's code.

## 5. Next

- Confirm each "To check" row in the installed VisualARQ 3.x, object by object, and record what was seen.
- Write the interaction-layer spec, starting with walls.
