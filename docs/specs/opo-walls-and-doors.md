# Spec: OPO walls and doors in Curva

**Status:** Approved (relayed by the orchestrator) · 6 December 2026 · architecture stream, issue #973.
**Covers:** the owner's request of 6 December 2026 (decision 0042): look at OPO, understand it, test
walls and doors with it, and suggest how OPO and Curva can improve. Follows OPO decisions 0021
(OPO is Curva's object format), 0025 (wall and door first), 0026 (joins), 0028 (a wall is one
solid) and 0029 (exact geometry only), and `docs/applications/creating-walls.md` in `opo`.
**Rules:** 100% pure Rust. No production code until this spec is approved.

## 0. In short

| Question | Answer from the test |
|---|---|
| Does OPO's wall and door work in Curva? | **Yes.** The library's wall and single swing door load, the door goes into the wall, the corner joins, the opening is cut, and Curva's kernel builds every solid exactly at all three levels of detail. No step failed. |
| Is it fast enough? | OPO itself is instant (under 1 ms for a corner, 9 ms for a house). **Curva's kernel is the slow part:** 0.1 s (low), 0.2 s (medium), 1 s (high) for a wall with a door; 1.8 s for a 9-wall, 8-door house. Live plans need one wall edit under 0.05 s, so Curva must build doors once per type and reuse them (§7). |
| Do the plans look right? | **Not yet.** Curva's plan cuts the door's closed leaf; OPO's plan draws it open with a swing. Curva's walls are solid black; OPO hatches each layer. Pictures in §1. |
| Pure Rust, licences? | **Yes.** All of OPO and what it brings in is MIT or Apache-2.0 and pure Rust; `cargo-deny` passes with Curva's rules. |
| Exact geometry? | **Yes**, NURBS curves, extrusions, unions and differences, one to one into Curva's kernel. Small blemish: wall outlines come back with rounding of about 0.00001 mm. |
| IFC? | **No one writes IFC files yet**, neither OPO nor Curva. |
| The 26 November checklist | **Not found** in any OPO or Curva repository or issue. Please paste it, or say where it is, and the test will be checked against it. |

**Recommendation:** approve building walls and doors in `crates/curva-architecture` as below, starting
with steps 1 to 3 of §8, while the OPO points in §6 go to the OPO repositories.

## 1. What was tested, with pictures

A throwaway program, `experiments/opo-wall-door` (not part of Curva's build), uses OPO's own crates
(`opo-engine` at `opo-rs` 8de6420) on the **library's** wall (the `IfcWall` class template, built
with `opo generate`) and **single swing door** (`door-single-swing`, built with `opo build`). It
places the door 2 m along a 5 m wall that meets a 4 m wall at a corner, asks OPO for the scene at
low, medium and high detail, turns every solid into a Curva solid through `curva-kernel`, the swing
into Curva curves and the wall layers into hatches, and saves `.curva` files. The pictures are
Curva's own picture mode (`curva --picture`) on those files, from today's `main`. Walls: 230 mm
(15 plaster, 200 block, 15 plaster), 2.7 m high.

**The corner in 3D and plan** (Curva):

![Wall corner with a door, Curva 3D](opo-walls-and-doors/corner-3d.png)
![Wall corner with a door, Curva plan](opo-walls-and-doors/corner-plan.png)

**The door at each level of detail, 3D** (Curva). Low: frame and leaf. Medium: adds casings, stop and
handles. High: adds hinges and the detailed handle.

![Door at low, medium and high detail](opo-walls-and-doors/door-3d-levels.png)

**Plans: OPO's own drawing against Curva's.** OPO shows the leaf open with its swing and hatches the
block and plaster layers. Curva cuts through the real 3D door, so it shows the leaf closed across
the opening, and at medium and high detail the open leaf is missing. The walls are solid black in
Curva's Architectural style; the layer hatches exist but the style does not show them.

![OPO's plan and Curva's plan at three levels](opo-walls-and-doors/plans-opo-vs-curva.png)

**A house-sized model:** 9 walls with T and L joins, 8 doors, medium detail.

![House, Curva 3D](opo-walls-and-doors/house-3d.png)
![House, Curva plan](opo-walls-and-doors/house-plan.png)

Every door hinges on the same side and opens the same way: OPO's door declares "hinge side" and
"swing side", but changing them does not change its geometry yet (§6, point 3).

**Times** (this machine, run twice, same within 3%):

| | OPO engine | Curva kernel | Solids made |
|---|---|---|---|
| Corner + door, low | 0.2 ms | 107 ms | 6 extrusions, 1 cut |
| Corner + door, medium | 0.2 ms | 229 ms | 11 extrusions, 1 cut |
| Corner + door, high | 0.3 ms | 1,006 ms | 19 extrusions, 1 cut |
| House, medium (9 walls, 8 doors) | 9 ms | 1,787 ms | 81 extrusions, 8 cuts |

At high detail the ten hardware parts (round handles and hinges) take 75 ms each.

## 2. How Curva holds walls and doors

- **One new crate, `crates/curva-architecture`,** owned by the architecture stream. It is the only
  place that calls the OPO crates. It turns OPO's exact geometry into Curva solids, curves and
  hatches with `curva-kernel`, as the test does.
- **A wall or a door is one object in the model,** of a new kind, "OPO object" (one line in the
  list of shape kinds in `curva-document`, through a features issue). It stores:
  - its OPO type (a wall type, a door type), kept once per file like a block definition, so a
    `.curva` opens with no library installed (architecture §10b);
  - its own values (layers, height, width…) and, for a wall, its path;
  - for a door, which wall it is in and how far along, its hinge side and swing side.
- **Each straight side is a wall of its own** (the owner, 13 December 2026), whether it was drawn
  as a run, a rectangle or from a polyline. The sides join at their corners and each keeps its
  own values. Walls saved by 0.1.8 with several sides stay as they are.
- **What you see is rebuilt, never stored as the truth.** Solids, plan symbols and hatches come
  from OPO whenever a value changes and are kept until the next change. Identical doors (same type
  and values) are built once and placed many times, as block instances are.
- **Exports:** `.3dm`, DXF and DWG get the solids and curves (decision 0023: round trips both ways;
  a wall read back keeps its OPO data in Curva's own user data, as blocks do). `.opo` export writes
  the type with Curva's values.
- **Joins and openings come from OPO** (OPO 0026): Curva says which walls meet; OPO computes the
  corners and cuts the openings, so every OPO application draws the same corner.
- **Plans:** Curva's plan cuts the 3D model (live plans spec) **except** the parts OPO's level of
  detail table leaves out of plans (the door leaf), and adds OPO's plan symbols (open leaf, swing)
  and layer hatches. That makes Curva's plan match OPO's, on screen and in the PDF.

## 3. How you draw a wall and drop in a door

Like Rhino's polyline and VisualARQ's `vaWall`, so there is nothing new to learn.

**Wall** (a recipe command, `docs/specs/command-framework.md`):
1. Type `Wall` (or click the Wall tool in the Architecture tab).
2. Options, Rhino style: **Type** (the wall type), **Alignment** (Centre, Core centre, Left face,
   Right face, Left core, Right core: OPO's `location_line`), **Height** (a number, or To level),
   **Chain** (Yes: each click continues the wall; No: one wall per segment), **Flip** (which side the
   layers lie; also the Spacebar while drawing, as in Revit).
3. Click the start, then each corner. A typed length holds the next segment (AGENTS.md); ortho,
   snaps and the CPlane work as for a polyline. **The preview is the real wall,** joined to the walls
   it touches, drawn in the ghost style every command uses.
4. Enter or right-click ends; **Close** joins back to the start.

Also, as in `creating-walls.md`: **WallFromCurves** (each picked line or polyline becomes a wall) and
**WallRectangle** (four joined walls). Curved walls wait for OPO's curved walls.

**Door:**
1. Type `Door` (or click the Door tool). Options: **Type**, **Width**, **Height**, **Hinge** (Left,
   Right), **Opens** (In, Out).
2. Move over a wall, in plan or in 3D. The door follows the cursor along the wall, already cut in,
   swing showing. Away from walls the cursor tag says "Pick a wall".
3. A typed distance places it that far from the nearer end of the wall, as in Archicad and Revit;
   Tab measures from the other end.
4. Click places it. The door belongs to its wall: move the wall and the door moves with it; drag the
   door and it slides along its wall only.

**Offsets.** **Offset** is a signed length: positive moves the drawn line to its left, negative to its
right, zero leaves it. **BaseOffset** is a signed length stored as the wall's `base_offset` value in
metres (the library's range is -10 to 10 m): the wall stands that far above or below its path, and the
path does not move, so the wall keeps its Height. The builder lifts the wall by it; the plan is
unchanged, since its footprint does not depend on height. Not yet: doors do not follow the wall's
base (a door stays at the path's height), and the IFC export still takes each wall's base from its
path, so the IFC base ignores `base_offset`. **TopOffset** is left out: walls have a fixed height until
levels exist, and the library's `top_offset` then does nothing. Waiting for levels.

## 4. Double-click editing

| You double-click | What happens |
|---|---|
| A wall | The Properties panel shows its OPO settings, grouped as OPO groups them (Construction, Height, Data). Each change rebuilds the wall live; Esc undoes it. Its path points show as grips, like control points; dragging one moves the corner and the joined walls follow. |
| A door | Its settings: size, frame, leaf, hinge side, swing side. Two small arrows on screen flip hinge and swing with a click, as in Revit. |

One undo step per edit, as everywhere. `Explode` turns an OPO object into plain solids and curves.

## 5. Fit with Curva

| Check | Result |
|---|---|
| Pure Rust | Yes. OPO's crates and everything they use (geo, earcutr, serde, zip…) are Rust. |
| Licences (`cargo-deny` with Curva's `deny.toml`) | Passes: advisories, bans and licences all fine for OPO and its dependencies (the only refusal was the test program's own GPL licence, which Curva's crates have by name). |
| Exact geometry for solidcore | Yes: every OPO curve became a Curva NURBS curve with the same degree, knots and weights; every solid an exact extrusion; cuts are kernel booleans. 0 of 128 operations failed. |
| Plan lines that match the PDF | Possible, not yet: Curva's plan must leave out the parts OPO's plan leaves out and add OPO's symbols and hatches (§2, §7 issues 1 and 2). |
| IFC output | Missing on both sides. OPO's exact solids map one to one onto IFC 4.3 extrusions and booleans (OPO 0029), so writing them is direct, but no Rust writer exists in either project. |
| Speed, house-sized model | OPO: instant. Curva's kernel: 1.8 s for the house, about 0.2 s per wall with a door. Needs reuse of identical doors and building on all cores (§7 issue 3). |

## 6. How OPO could improve

*Filed in the OPO repositories by the orchestrator for the owner, 6 December 2026 (`AGENTS.md`: this stream never edits them). Each
point says what was tried and what happened.*

1. **(opo-format/opo#49) The wall-and-door checklist approved on 26 November is not written down.** *Tried:* searched
   `opo`, `opo-rs` and `library` (files, issues, pull requests; PR #36 mentions "the approved
   checklist") and Curva's repository. *Happened:* not found, so the test could not be checked
   against it. *Suggest:* commit it, e.g. `opo/docs/applications/wall-and-door-checklist.md`.
2. **(opo-format/opo-rs#65) Plan symbols from the engine are not the plan OPO draws.** *Tried:* `plan_symbols(lod)` for the
   door at each level, and `opo scene` for the same corner. *Happened:* the engine gives the swing
   arc (and at low detail the open leaf line), but at medium and high OPO's own drawing also shows
   the open leaf as a hatched band, which the engine does not hand over. *Suggest:* the engine
   returns everything OPO's drawing shows that is not cut from the 3D, and says which parts (by
   category, proposal 0005) the application must leave out of its cut at that level, e.g. a
   `plan_cut_parts(lod)`.
3. **(opo-format/opo#48) Hinge side and swing side change nothing in the geometry.** *Tried:* evaluating the door with
   `flip: {x: right, y: back}`. *Happened:* 3D and plan symbols identical; only the IFC
   OperationType changed (`SINGLE_SWING_RIGHT`). `build_scene`'s placement has no flip either. The
   spec (chapter 4) names flip axes but not who mirrors. *Suggest:* the spec says the engine mirrors
   on the flip axes, and `Placement` takes the flips.
4. **(opo-format/opo-rs#66) The application cannot give the engine the storey or the cut height.** *Tried:* a wall with
   `top_mode: storey`. *Happened:* always 3 m high: the engine fixes the level at 3 m and the plan cut
   at 1.2 m, and `evaluate` only takes the host. The test used "unconnected" walls instead.
   *Suggest:* `evaluate` takes a context (level elevation and height, cut height).
5. **(opo-format/opo-rs#67) The wall's 3D corner and its plan layers disagree.** *Tried:* an L corner of two default walls.
   *Happened:* the 3D solid is mitred (outer face to 5.115 m, inner to 4.885 m), while OPO's own plan
   runs the second wall's block core through the corner. *Suggest:* the solid's outline is the union
   of the joined layer outlines, so 3D and plan agree.
6. **(opo-format/opo-rs#68) Layer areas come back unfinished.** *Tried:* hatching `SceneWall.layers`. *Happened:* each is a
   tree "band minus opening footprint", so the application needs its own 2D booleans to get the
   area to hatch (the test used `geo`). *Suggest:* the engine returns finished areas (loops).
7. **(opo-format/opo-rs#69) Small rounding in wall outlines.** *Tried:* reading the corner's coordinates. *Happened:*
   0.11499999143 instead of 0.115, 1.2e-8 instead of 0 (single-precision rounding in the joins).
   Harmless on screen, but Curva's snaps, dimensions and IFC then show 114.99999 mm. *Suggest:* joins
   in double precision, or snap results to the input values.
8. **(opo-format/opo-rs#70) No IFC writer.** *Tried:* looking for IFC 4.3 (STEP) output in `opo-rs`. *Happened:* none; IFC is
   read (schemas) but never written. *Suggest:* an `opo-ifc` writer for scenes (walls, openings,
   doors as `IfcWall`, `IfcOpeningElement`, `IfcDoor` with extrusions and booleans), which Curva would
   use rather than write its own (Curva rule: look for existing before custom).
9. **(opo-format/library#124) Building the library on Windows needs workarounds.** *Tried:* the library's `justfile` steps to
   make the wall (`opo ifc`, `opo generate`). *Happened:* the IFC download uses
   `git fetch --filter=blob:none`, which failed on Windows Git ("unable to read sha1 file", every
   file); a plain shallow fetch worked (36 MB). The steps also need bash. *Suggest:* drop the filter,
   or publish the built library (`.opo` files) as a release so applications need not build it.
10. **(opo-format/library#125) The wall is a class template, not a wall type.** *Tried:* finding "the wall in library".
    *Happened:* there is no `objects/wall-*`; the wall is the generated `IfcWall` template with one
    default build-up (plaster, block, plaster) and four concrete and precast property sets that don't
    belong on a block wall. *Suggest:* a few wall types as objects (block, brick cavity, stud
    partition), each a set of values for the template.
11. **(opo-format/opo-rs#71) The engine pulls in more than an application needs.** `opo-engine` depends on `opo-check` (the
    validator) and the triangle mesher, and the crates are only on GitHub. *Suggest:* publish them
    on crates.io with versions, so Curva can pin a version instead of a commit.

*Found while building walls and doors into Curva (M4, #1006, #1021), 6 December 2026; filed by the
orchestrator the same day, each as "not a blocker; Curva works around it".*

12. **(opo-format/opo-rs#72) Objects load only from a folder.** *Tried:* loading the wall and door types a `.3dm`
    file carries (#1013 keeps each type's bytes in the document). *Happened:* `Library::load` reads
    a folder, so Curva writes each type to a temporary folder first (`walls::built_in`). *Suggest:*
    `Library::load_bytes(name, bytes)`, so an application can evaluate a type it holds in memory.
13. **(opo-format/opo-rs#73) Moving a solid moves its directions as points.** *Tried:* putting door solids into
    the door's own frame with `Body::mapped`, so doors alike in walls at any angle key the same.
    *Happened:* `mapped` maps an extrusion direction as `f(d) − f(0)`. That is right, but it brings
    rounding back, and the keys then differed by a few 1e-16 between angles. Curva maps directions
    itself (`doors::in_frame`). *Suggest:* `mapped` takes a point map and a vector map, or the
    engine offers `transformed(matrix)` for affine maps.
14. **(opo-format/opo#50) A hosted object has no frame of its own.** *Tried:* placing one built door many
    times, and mirroring it for hinge and swing (point 3). *Happened:* the evaluated door says
    nothing about where its middle is across the wall, or which line it turns about when it opens
    the other way. Curva now takes the frame from the wall instead: halfway between the wall's two
    faces, measured on the wall before its openings are cut. The door's casings and handles make its
    own middle uneven, and a flipped swing left the frame 3 mm off the wall. Curva still moves the
    copy across for walls not drawn on their centre line. *Suggest:* the evaluated object gives its
    insertion frame (origin, along, across) and its mirror lines. Point 3's flips would then use the
    same frame.
15. **(opo-format/library#126) The door stop reaches 1 mm below the floor.** *Tried:* building
    `door-single-swing` with its defaults (lining frame, 900 × 2100) in a 230 mm wall at every detail
    level, and comparing it with VisualARQ 3's Hinged door. *Happened:* the stop (part `stop`, the
    jambs and head the leaf closes against) runs from z = −1 mm to 2078 mm, so it stands 1 mm below
    finished floor level, which the type itself names as z = 0. The cause is `rebate_outline` and
    `clear_outline`: both start at `-mm(1)`, so that their difference leaves no sliver at the
    bottom, and `stop_profile` keeps the −1 mm. *Suggest:* start `rebate_outline` at 0 and keep
    only `clear_outline` at `-mm(1)`. The difference then still has no bottom edge, and the stop
    stops at the floor.

## 7. How Curva could improve

*Filed as issues for the owning streams: #987, #988, #989, #990, #991 (each describes a need, not
the code).*

1. **(#987) display: the plan shows object symbols and per-layer hatches.** The live plan's vector page
   needs, besides the cut, marks an object hands it (an open door leaf, a swing) and hatches per
   wall layer by material, and must be able to leave chosen parts out of the cut. Today the
   Architectural style draws every cut solid black and does not show the hatches (pictures in §1).
2. **(#988) features: a shape kind for OPO objects** in `curva-document`, saved in `.curva` and kept
   through `.3dm` round trips, and placements that follow a host (a door that moves with its wall).
3. **(#989) features (kernel): faster solids for repeated objects.** A wall with a door takes 0.1 to 1 s
   to build; a round 75 mm handle extrusion takes 75 ms, against 20 ms for a box. Look at why a circle
   made of four arcs is slow to extrude, and let the document place one built door many times.
4. **(#990) features: IFC 4.3 export** of walls, openings and doors, using OPO's writer if OPO adds one (§6
   point 8), otherwise one shared Rust writer. Architecture open decision 4 (which IFC library)
   needs an answer.
5. **(#991) display: `curva --picture` framing.** Pictures frame the whole model loosely (the corner fills
   a third of the picture). A `--zoom` or "frame selected" option would make agent pictures
   readable without cropping.

## 8. Steps after approval, each a small pull request

1. `crates/curva-architecture` with the conversion from the test (OPO exact geometry to Curva
   solids, curves and hatches), with tests against the OPO conformance fixtures.
2. The OPO object shape kind and placements (features issue 2), then the `Wall` command with its
   live preview.
3. The `Door` command, sliding along a wall, with hinge and swing (needs OPO point 3, or Curva
   mirrors meanwhile).
4. Double-click editing in Properties, wall grips.
5. Plans that match OPO's (display issue 1, OPO point 2).
6. Speed: identical doors built once, on all cores (features issue 3), measured against the live
   plans targets.
7. IFC export (features issue 4).

## 8b. Type and instance in CreaBIM and ConstructCraft (for decision 3)

Both are GPL-3.0 Rust BIM tools, so only their designs were read (6 December 2026), no code taken.

| | CreaBIM | ConstructCraft |
|---|---|---|
| A type | An element of its own, so it saves and undoes like anything else. A wall type holds its layers (through an assembly), thickness, material, location line and default height. | A separate list of types. A wall type holds its layers, function and curtain grid. |
| An instance | Holds every value itself: the type's values are written into it, so drawing and export read only the instance. | Holds its path, height, top, location line and a `type_id`; the layers are read from the type. Doors keep host, offset, hinge and swing flips on the instance. Placed components keep a map of the values that differ from their type. |
| Editing one wall | Changes that wall only. After each edit, every value that differs from the type is marked as an override, found rather than declared. | Thickness and layers can't change on one wall; you change its type ("Edit Type", Revit's way). Components can override their numeric and text values. |
| Changing the type | Rewrites every instance in one undo step, except its overrides. "Reset to type" clears them; "Duplicate type" makes a new one. | Changes every instance; `elements_set_type` swaps the type of many at once. |

**What this means for Curva:** CreaBIM is decision 3's option A. ConstructCraft is option B for
walls and A for placed objects. OPO fits A directly: an object is a type plus the values it's
evaluated with, so an instance stores only the values that differ, as ConstructCraft's components
do. From CreaBIM, A would take: overrides found by comparing with the type, so nobody has to mark
them; one undo step when a type change rewrites every instance; and "Reset to type" and "Duplicate
type" beside "Apply to type".

## 9. Decisions (6 December 2026)

The owner accepted the orchestrator's recommendations ("let's follow your recommendations"),
relayed by the orchestrator session (decision 0042):

1. **Spec approved.**
2. **The 26 November checklist** was not found. Work goes ahead without it; §10 lists what it most
   likely covers, so the owner can check it later.
3. **A double-click edits this wall or door only,** with "Apply to type" (also "Reset to type" and
   "Duplicate type", §8b). An instance stores only the values that differ from its type.
4. **Curva mirrors the door for hinge and swing** until OPO does it (OPO point 3); dropped then.
5. **The eleven OPO points go to the OPO repositories,** the three blockers first (points 2, 3 and
   4). Filed by the orchestrator (links in §6); this stream does not write to the OPO repositories
   (owner's rule in #973).

## 10. What the 26 November checklist probably covers

Read from OPO decision 0025 ("wall and door end to end", "drawing conventions become written
rules") and `creating-walls.md`. To check against the real list when it turns up:

- [ ] Draw a straight wall by its path, with a wall type (layers), alignment and height.
- [ ] Walls join at L, T and X corners the same way in 3D and in plan (OPO 0026).
- [ ] A door is placed in a wall, slides along it, and cuts its opening; the wall shows the cut.
- [ ] Hinge side and swing side flip the door, in 3D and in plan.
- [ ] Moving or stretching a wall keeps its doors in it.
- [ ] Each level of detail (low, medium, high) gives the right 3D and plan.
- [ ] The plan cuts the wall at the cut height, hatches each layer by material, and draws the door
      open with its swing; it matches the PDF.
- [ ] Editing values (size, layers, height) rebuilds live; one undo step per edit.
- [ ] Saves and reopens with no library installed; round trips through `.3dm`, DXF and DWG.
- [ ] Exports to IFC with the right classes, opening and door relations, and storey.
- [ ] Fast enough for a house (live plans: under 50 ms for one edited wall).

## 11. Acceptance plan as a test (six walls, four doors)

`acceptance_tests.rs` in `crates/curva-commands/src/commands/architecture/` draws the plan with the
commands and checks each volume against the table within 1e-6 m³, that every wall is a closed solid,
and that the same numbers come out after saving and reopening. A second test draws the same plan
with the internal walls cut short by hand and checks the same table.

The table is part of the approved plan: its top, left, bottom and one-door internal 1 rows, and its
total, come from the OPO engine's acceptance check. The rest is ours, worked out from that total:
the right wall (2.906625 m³) and internal 2 (0.811406 m³), the layer split, and the positions of the
right wall's door, of internal 2 and of its door.

| Wall | Drawn as | Layers (thickness) | Door | Volume (m³) |
|---|---|---|---|---|
| Top, external | (6000,4000) → (0,4000), Height 3000 | render 10, concrete block 200, insulation 65, plasterboard 12.5 mm | none | 5.175 |
| Left, external | (0,4000) → (0,0) | as above | none | 3.45 |
| Bottom, external | (0,0) → (6000,0) | as above | one, at x 1500 | 4.631625 |
| Right, external (ours) | (6000,0) → (6000,4000) | as above | one, at y 2000 | 2.906625 |
| Internal 1 | (3000,0) → (3000,4000), on the centre line | partition 125 mm | one, at y 2000 | 1.155937 |
| Internal 2 (ours) | (3000,1000) → (6000,1000), on the centre line | partition 125 mm | one, at x 4500, y 1000 | 0.811406 |
| **Total** | | | four doors 900 × 2100 | **18.130595** (printed; the six rows add to 18.13059375) |

Notes:
- The internal walls are drawn on their centre lines. Curva cuts them at the inside faces of the
  external walls and of each other: internal 1 stops 143.75 mm in from the top and bottom walls,
  internal 2 meets internal 1 at its face (62.5 mm off the centre line) and the right wall at 143.75 mm
  in. With that cut, all six volumes match the table within 1e-6 m³ (largest difference 4.3e-7 m³).
- The second test draws them already cut (internal 1 from y 143.75 to 3856.25; internal 2 from x 3062.5
  to 5856.25 at y 2000, where internal 1 has its door). Its volumes are 1.1559375 and 0.81140625 m³,
  also within tolerance.
- The external layers split 287.5 mm as above; only the total sets the volumes, so the split is ours.
- Heights are 3000 mm: fixed, no levels yet.
- The printed total is 18.130595. Its six rows add up to 18.13059375, so the printed total is
  1.25e-6 m³ (not µm) high. The test allows two tolerances (2e-6 m³) and does not adjust either figure.
- Joins: separate walls meeting at a corner measure within about 150 mm³ of a wall drawn alone (out of
  3.1e9 mm³). The volumes check the rebuild, not the mitre.
- TopOffset: left out. Walls have a fixed height until levels exist; library's `top_offset` then does
  nothing. Waiting for levels.
