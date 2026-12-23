# How VisualARQ objects are used on screen, and what Curva has

The interaction gaps behind the architecture commands: for each VisualARQ object, how a person places, edits and reads it on screen, and whether Curva has the same. It is the companion to `visualarq-reference.md` (PR #1379) and builds on the tested parity notes in `docs/commands/visualarq-tests/` (PR #1381), which were checked in VisualARQ 3.2.

**Sources, and what each one is**

- **VisualARQ behaviour** is from the tested parity notes in PR #1381 (`parity/00-toolbar-and-menu.md`, `01-walls.md`, `08-common.md` and the others), checked on 15 December 2026 in VisualARQ 3.2 by script, and against its public help. Where a note says "not tried" or "needs the mouse", this file says so too.
- **Curva Lite's status** is the status in those notes. It is not Curva's status.
- **Curva today** is read from the code on `origin/main`: `crates/curva-app/src/wall_edit.rs` (wall corner grips, door hinge and swing arrows), `slab_edit.rs` (slab corner grips), `panels/opo_properties.rs` (the Properties panel for OPO objects), `grips.rs` (control points of curves), and the architecture commands in `crates/curva-commands/src/commands/architecture`, which take typed values. **Curva has not been run for this file.** Each Curva mark comes from reading code, not from using the program.

**Marks.** *Has* means the interaction exists in Curva, as far as the code shows. *Partly* means some of it. *Not found* means no code was found. *Not tested* means the notes do not cover it.

As far as the code shows, Curva has no insert dialog, no live dimension and no on-screen dimension for OPO objects. Those are the first gaps to close.

## 1. Shared by every object

Source: `parity/08-common.md` unless marked otherwise.

| # | Interaction | VisualARQ (tested) | Curva Lite | Curva (code) |
|---|---|---|---|---|
| S1 | **Insert dialog** while a command runs: General, Display, Geometry and Location groups, folding, dockable, a plan and 3D preview, values remembered for the next object of the kind | Yes, all tested | Done, same groups and preview; the preview is not worked out while folded | **Not found**: the architecture commands take typed values only |
| S2 | **Live preview while placing** (the object follows the cursor, with a length beside it) | Yes | Done for walls (`PreviewConduit`). The dimension itself is not tested | Partly: generic preview curves exist; no OPO object preview found |
| S3 | **Properties panel** with one page per kind, groups as in the insert dialog, Name, Description, Style, Tag, Location, Fields, Constraints | Yes | Done, using Rhino's Properties panel for the window | Partly: generic OPO Properties panel exists; per-kind pages not found |
| S4 | **Object properties dialog**: a window of its own with a list of objects, tabs by kind, and a preview that turns | Yes | **Differs**: Rhino's Properties panel is used, with no window of its own. The list, the preview and the tabs are not built | Not checked |
| S5 | **Several objects change in one step**; a field with different values says "Varies" | Yes (tested) | Done (`SeveralWallsChangeTogetherInOneStep`, "Varies") | Not checked |
| S6 | **Wrong values change nothing and say why** | Yes | Done (`AValueThatCannotBeUsedChangesNothing`) | Not checked |
| S7 | **Control points** shown when one object is selected; drag to stretch, turn or move | Yes | Done for walls and doors. Rhino's PointsOn works for several walls (`ReachTests`); the common note says it is not built for other objects | Partly: wall and slab corners only (`wall_edit.rs`, `slab_edit.rs`) |
| S8 | **Double-click** opens the object's properties | Yes | Done (`ADoubleClickShowsTheProperties`) | Not found for OPO objects |
| S9 | **Style window** with a list, New, Duplicate, Rename, Delete (refused when in use), a preview, and OK or Cancel | Yes | Done, with differences: New copies the first style, and the preview shows on the objects in the model | Not found in the UI |
| S10 | **Attributes** of a style and of each part: layer, visibility, material, colour, linetype, print width, section style; each set by object, parent, layer or a value | Yes | Done (`AttributeTests`) | Not checked |
| S11 | **Plan visibility**: hidden, projection, or also shown above the cut within its level | Yes | Done (`PlanVisibilityTests`) | Not found for OPO objects |
| S12 | **Snapping while placing and dragging** | Object snaps and Rhino snaps | Typed points work; object snaps **not tested** | Partly: Rhino-style snaps for curves |
| S13 | **Linked objects update**, for example a style change or a moved host | Yes | Done for walls and doors in one step (`ChangingTests`) | Partly: the OPO builder updates; UI feedback not checked |
| S14 | **Undo of each edit as one step**; Esc cancels | Yes | Done for walls (`GoingOnTests`, `DrawingTests.EscKeepsTheWalls`) | Has, for wall and door edits (`wall_edit.rs`) |
| S15 | **Right-click menus** on objects and lists | Yes | **Differs**: the style list has a menu, the parts have none. Not built for most objects | Not found |

## 2. Walls (the first object to build)

Source: `parity/01-walls.md`.

**Placing**

| Interaction | VisualARQ (tested) | Curva Lite | Curva (code) |
|---|---|---|---|
| Point to point, a run of walls, Enter starts a new run | Yes | Done | Not checked: the `wall` command takes typed points |
| Typed coordinates, lengths and angles | Yes | Done | Typed only |
| Undo while drawing; Close to the start from the third point | Yes | Done | Not found |
| Live dimension beside the wall while drawing | Yes | The preview is done; the dimension is not tested | Not found |
| From curves: pick flat curves, then Enter | Yes (lines, polylines, closed polylines) | Done; arcs and circles **wait on OPO** (opo 70) | Not found |
| From a solid, and a custom solid for a wall | Yes | Done for a straight base curve | Not found |
| Insert dialog | Yes | Done | **Not found** |

**Editing with grips and arrows**

| Interaction | VisualARQ (tested) | Curva Lite | Curva (code) |
|---|---|---|---|
| Start and end point: drag to stretch and turn; joined walls and doors follow | Yes | Done | Partly: corners move (`wall_edit.rs`); joined walls follow (`move_corner`) |
| Side arrows: longer or shorter without turning | Yes | Done | **Not found** |
| Top arrow: changes the height | Yes | Done | **Not found** |
| Bottom arrow: moves the wall up | Yes | Done | **Not found** |
| Extend arrow: unextend at the top of an extended wall | Yes | Done (only with Lite's slabs; "differs") | **Not found** |
| Door arrows: flip hinge, flip swing | Yes | Done | Done (`wall_edit.rs`, `DoorSide`) |
| Flip direction | Yes | Done | Not checked |
| Split at a point, or by curves | Yes | Done | Not checked |
| Fillet with radius 0 at a corner | Yes | Done; with a radius **waits on OPO** | Not found |

**Dimensions**

| Interaction | VisualARQ (tested) | Curva Lite | Curva (code) |
|---|---|---|---|
| On-screen dimensions: length and height while placing and dragging | Yes | Live length in the preview only | **Not found** |

**Settings in the Properties panel**

| Interaction | VisualARQ (tested) | Curva Lite | Curva (code) |
|---|---|---|---|
| Height, elevation, alignment, alignment offset, cleanup radius, maximum extension | Yes | Done | Not checked |
| Thickness of each layer of one wall | Yes | Done | Not checked |
| Top and bottom offset of each layer | Yes | **Waits on OPO** (library 154) | Not checked |
| Length, area, volume and thickness shown | Yes | **Missing** | Not found |
| Plan visibility | Yes | Done | Not found |
| Path curve with a button to pick another | Yes | **Missing** | Partly: the path can be dragged, not replaced |
| Wall joint: none, miter, butt, automatic, sort order | Yes | **Differs**: set by the `WallJoint` command, with no page in the panel | Partly: joints in the OPO builder (`joins.rs`) |

**Gaps, in the order the notes give them**

1. Curved walls from arcs and free curves (**waits on OPO**, opo 70).
2. Core and normal layers joining and cutting slabs, roofs and columns (**waits on OPO**, opo 68).
3. The wall joint in the panel, and the sort order.
4. A hatch, material and line for each layer.
5. Extend and unextend to other objects (**missing** in Lite; sloping and stepped faces **wait on OPO**, library 152).
6. The height in the style window; length, area, volume and thickness in the panel.
7. Set path (**missing** in Lite).

## 3. Other objects

The tested notes for these objects are in `docs/commands/visualarq-tests/parity/` in PR #1381, one file for each kind. `on-screen-interaction.md` in that folder indexes each section with its counts of done, differs, missing and waits-on-OPO. Those counts are Curva Lite's, so this file does not restate them row by row. It points to the section to read.

| Object | Tested notes (in #1381) | Lite's summary, from the index |
|---|---|---|
| Doors | `02-doors.md` | Insert dialog: 1 missing. Handle: 3 missing. Controls and arrows: done |
| Windows | `03-windows.md` | Insert dialog: 1 missing. Handle: 1 missing |
| Openings | `04-openings.md` | Insert dialog: 1 missing. Panel settings: 5 missing |
| Levels | `05-levels.md` | Right-click menu of the list: 4 missing, 2 differ |
| Sections and drawings | `06-sections-and-drawings.md` | Control points: 2 missing |
| Slabs | `07-slabs.md` | Controls and arrows: done for most; 1 waits on OPO |
| Columns | `09-columns.md` | Panel settings: 3 missing, 2 differ; 1 waits on OPO |
| Beams | `10-beams.md` | Panel settings: 2 missing, 3 differ; 6 wait on OPO |
| Stairs | `11-stairs.md` | Commands: 1 missing; insert dialog: 1 missing |
| Railings | `12-railings.md` | Mostly done |
| Curtain walls | `13-curtain-walls.md` | Controls and arrows: 1 missing, 1 differs |
| Roofs | `14-roofs.md` | **Nothing built yet** in Lite: commands 6 missing, insert dialog 4 missing, controls 1 missing |
| Spaces | `15-spaces.md` | Mostly done; 2 differ in controls |
| Tags | `16-tags.md` | Done |
| Tables | `17-tables.md` | Mostly done |
| Guides | `18-guides.md` | Controls: 1 missing, 1 differs |

Roofs are the largest gap in Lite too. Spaces, tags and tables are the furthest along.

## 4. What this file does not cover yet

- **Curva's own state for each row.** Section 2 has the Curva column from code. Sections 1 and 3 do not, except where marked. Each row marked "Not checked" needs a run in Curva before it is built.
- **Object snaps while dragging** (S12) are untested in VisualARQ.
- **Multi-selection of different kinds** is not covered by the notes.
- **Mouse-only behaviour** (the drag feel, the cursor, the position of on-screen dimensions) was marked "needs the mouse" in some notes and is untested.

## 5. Decisions that follow from this

- Build the insert dialog and the live preview first, for walls. They draw in the model and the preview that already exists.
- The Properties panel pages for walls come next, using the groups in the notes.
- Grips and arrows for walls are built on the existing overlay in `wall_edit.rs`, as plain data (position, shape, what a drag does).
- On-screen dimensions follow the grips and draw through the same overlay.
- Missing OPO geometry (arcs, curved paths, the core and normal joins with slabs and columns, the top and bottom offsets of layers) goes to the opo-format issues, not into Curva's code.
