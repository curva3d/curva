# VisualARQ parity, by what a person can do (28 December 2026)

Checked against origin/main and every remote check/* branch by reading code and docs only; nothing was built or run. For each VisualARQ command the options come from docs/commands/visualarq-tests and are looked up in Curva under any name. Statuses: DONE IN MAIN, ON BRANCH, PARTLY (what is missing is listed), MISSING, LEFT OUT. Parity notes that mark items "done" with test names that do not exist in this repo are treated as unverified.

# Chunk 00 result (read-only; no checkout, no build)

Command file: C:\Users\loure\AppData\Local\Temp\claude\s\657280162583\scratchpad\chunk_00 (10 commands).
Registry used: C:\Users\loure\AppData\Local\Temp\claude\s\657280162583\scratchpad\pairs.tsv (2 columns: ref TAB name).

## vaProperties (ObjectProperties)
Options from notes (behaviour/43-slabs-and-shared-settings.md:49-56): separate Object Properties window; list of selected objects; preview; tabs; asks for objects if none selected; edits any style.
- Properties panel exists on main: crates/curva-app/src/panels/opo_properties.rs, panels/frames.rs:667 (Piece::Properties). Edits selected objects' values.
- Separate dialog window, its list/preview/tabs, and a command named ObjectProperties: not registered on main or any branch found (no pickaxe hit for "ObjectProperties").
- Parity note (parity/19-not-started.md:253) says "differs": Rhino's Properties panel opens instead.
Status: PARTLY. Missing: the separate Object Properties window (list, preview, tabs) and the ObjectProperties command name.

## vaStyleProperties (StyleProperties)
- Parity note (parity/19-not-started.md:254; parity/00-toolbar-and-menu.md:172) says "done", test PropertiesTests.AScriptHearsWhatIsSelectedAndItsStyle.
- On main: no StyleProperties command registration (git grep for StyleProperties in crates: no hit). PropertiesTests does not exist on main (grep: no hit).
- No pickaxe hit for "StyleProperties" in any branch history.
Status: MISSING (on main and branches searched). Parity note claim is not supported by code I could find.

## vaUpdate (Update)
- Parity note (parity/19-not-started.md:252) says "done", test UpdateTests.UpdateIsOneUndoStep; ours has UpdateDrawings, UpdateSpaces, UpdateTables.
- On main: no Update / UpdateDrawings / UpdateSpaces / UpdateTables registration (git grep). Pickaxe over all refs for "recipe!(\"Update" and "UpdateDrawings": no hits.
Status: MISSING. Parity note claim not supported by code I could find.

## vaProfiles
- Notes (behaviour/24-small-tools.md:46-49): a list of profiles made by ProfileFromCurve; rename, give another curve, delete one that nothing uses.
- Main: no Profiles command, no profile list (grep). ProfileFromCurve is not on main.
- check/profiles-4: only ProfileFromCurve registered (crates/curva-commands/src/commands/architecture/mod.rs:39). No "Profiles" recipe found there. The member_profile.rs panel lists own profiles beside library ones (panels/member_profile.rs), but that is a Column/Beam Profile option list, not the Profiles window.
Status: MISSING (rename, re-curve and delete-unused list not found on main or profiles-4).

## vaProfileFromCurve
Options from notes (behaviour/24-small-tools.md:43-45): pick a flat closed curve; type a name; added to the end of the profile list for columns, beams, door/window frames and railing parts; keeps its drawn size; asks to replace a taken name.
- Registered on check/profiles, check/profiles-2, check/profiles-3, check/profiles-4 (pairs.tsv). Code: origin/check/profiles-4:crates/curva-commands/src/commands/architecture/profile_from_curve.rs (picks closed curves, makes a profile; commit 7a1c3b2f1 and later). Not in main (git merge-base: 2a9e2f182 is only on check/profiles-4).
- Not checked in depth: door/window frame and railing lists, replace-name prompt.
Status: ON BRANCH check/profiles-4 (registered and implemented there; not checked in depth).

## vaProfileFromCurves
- Only the alias name is in the reference (docs/commands/visualarq-reference.md:37, "also written vaProfileFromCurves"). No ProfileFromCurves registration on any branch found (pairs.tsv).
Status: MISSING as a name (it is an alias of vaProfileFromCurve; on branch check/profiles-4 only the singular name is registered).

## vaWall
Options from notes (behaviour/03-layered-walls.md, 01-first-wall-and-door.md, 26-curved-walls.md; rhino-reference.md:635-638):
- Height, Alignment (Centre, CoreCentre, LeftFace, RightFace, LeftCore, RightCore), Flip, Offset, BaseOffset, Type, ToLevelAbove, Chain, Close, Undo: ON MAIN. crates/curva-commands/src/commands/architecture/wall.rs:21-33 (constants), :126-157 (options per step); crates/curva-architecture/src/walls.rs:37-100 (Alignment enum, 6 values).
- Rectangle (WallRectangle), FromCurves (WallFromCurves), SetPath (WallSetPath): ON MAIN, registered (crates/curva-commands/src/commands/architecture/mod.rs:26-28). WallSetPath: curved walls wait for OPO (rhino-reference.md:638).
- Styles / layered build-up: main's Type option only picks OPO library wall types (crates/curva-architecture/src/wall_types.rs:1-60: "the five examples in OPO's library" plus default). No editable layer list in main.
- Corners: only mitre on main (wall.rs:98 "The two offset lines meet: the mitre"; corner_heights.rs:1-4 "OPO mitres walls in plan only"). No "butt" or "none" corner setting (grep for butt: no hit on main architecture code).
- Sort order of corners: no hit on main.
- Per-layer wrap at ends and openings: no hit on main (no wrap setting in walls.rs; only door "Wrap around" frame option in door.rs:51, which is not the wall option).
- Top and bottom offsets per layer: main has a single top_offset / base_offset per wall (levels.rs:29 uses top_offset); no per-layer offset found.
- Extend up or down: see vaWallExtend.
- Layers as separate solids: not checked (walls.rs:193-197 says one closed solid per wall, layers as hatches).
Status: PARTLY.
Missing options: editable layer build-up (core and normal layers, thickness, wrap at ends/openings, per-layer top/bottom offsets) beyond the OPO library types; corner options none, miter (only mitre on main), butt; corner sort order.

## vaWallStyles
- Registered on origin/ui-step7d-styles: crates/curva-commands/src/commands/architecture/mod.rs:36 `listed!("WallStyles", ...)`; crates/curva-commands/src/commands/architecture/kind_styles.rs:1-40 (WallStyles: Wall; "opens the Styles panel on their kind", commit 954fd2d46). Not in main (merge-base check: 954fd2d46 not an ancestor of origin/main). Only the branch ui-step7d-styles contains it among the first refs found (not check/styles-joined, which I did not find containing it).
- Not checked in depth: whether the Styles panel offers new, duplicate, rename and delete, and layers, and "cannot delete a used style".
Status: ON BRANCH origin/ui-step7d-styles (registered and wired; not checked in depth).

## vaWallExtend
Options from notes (behaviour/23-wall-tools.md:8-30; behaviour/38-rest-of-walls-openings-levels-drawings.md:37-70): Top or Bottom direction (Enter takes Top); pick covering objects (surfaces, solids, walls, stairs, slabs, roofs); follows the cover's shape; partial cover; several heights; re-extend adds; shorter when cut off; follows changes; deletion restores; Unextend option with All or picked; arrow to unextend.
- Branch check/wall-top and check/curtain-extend: WallExtend and WallUnextend registered (crates/curva-commands/src/commands/architecture/mod.rs:28-29 on check/wall-top); wall_top.rs:1-3 and follow.rs:1-10 (top line is the underside of the object, cut by the wall's path; keeps last top when object goes; "cannot follow" a loop).
- Top direction only: wall_top.rs OPTIONS is empty (`const OPTIONS: &'static [OptionDef] = &[];`, line 18); no "Bottom" in wall_top.rs or follow.rs.
- Unextend is a separate command WallUnextend, not an option of WallExtend; no "All" option (OPTIONS empty, line 57).
- Arrow to unextend: not searched.
- Not on main (no WallExtend registration on origin/main).
Status: PARTLY, ON BRANCH check/wall-top (also check/curtain-extend, same code).
Missing on branch: Bottom direction; Unextend as an option with All; the arrow (not checked); Top-level "Enter takes Top" behaviour not checked.

## vaWallFromSolid
- Notes (behaviour/23-wall-tools.md:43-45; 38-rest...:83): pick a closed solid, then a flat open curve drawn beforehand; doors and windows go along the curve and cut the solid.
- Branch check/slab-shape and check/slabs-polish: WallFromSolid registered (mod.rs:29); wall_from_solid.rs:1-7 "without a base curve": pick solids; each straight box becomes a wall; path runs along the longer side; stands on the bottom; a non-box solid is left and reported.
- Not on main.
Status: PARTLY, ON BRANCH check/slabs-polish (also check/slab-shape).
Missing: the flat-curve pick (path from a curve, not from the box); non-box solids are not made into walls; doors and windows along the curve not checked.

## vaWallSetCustomSolid
- Notes (behaviour/23-wall-tools.md:47-49; 38-rest...:97): select a wall, then a closed Rhino solid; the wall takes that shape and keeps its path for doors and windows.
- Not registered on main or any branch (pickaxe for "WallSetCustomSolid": no hits; git grep "custom solid" on main, check/slab-shape, check/wall-top: no hits).
Status: MISSING.

## Searches that did not hit
- "ObjectProperties", "StyleProperties", "UpdateDrawings", "WallSetCustomSolid", "Profiles" (command), "ProfileFromCurves": pickaxe over all refs (git log --all -S), no commit that adds these names.
- Pairs.tsv: no entries for ObjectProperties, StyleProperties, Update, ProfileFromCurves, WallStyles on any ref except as noted above (WallStyles was not in pairs.tsv; found by git log -S on ui-step7d-styles).


# chunk_01 result: VisualARQ command options vs Curva (origin/main and branches)
Checked: origin/main at 206a6ca0f. Read-only; no checkout, no build.
Method: test notes (behaviour/01,02,11,23,24,28,29,30,38; parity/01-04) for options; git grep on origin/main and branches; `git log --all -S` for names; registry pairs.tsv for registration.
Branch status is from grep and reading the named files. Not tested in the running app.

## vaWallSetCustomSolid -> MISSING
Options from notes (behaviour/38-rest...md:93-109; 23-wall-tools.md:47-49): select wall; select closed solid; wall takes solid shape, keeps base curve and openings on the same line; refusal for non-wall/no solid; one undo.
Search: no `WallSetCustomSolid` registration on main or any check/* branch (pairs.tsv). `git log --all -S SetCustomSolid -- crates` finds 0 commits. No "custom solid" code on main, check/wall-from-solid, check/wall-from-solid-box, check/slab-shape.
Note: docs claim it is done (docs/commands/visualarq-tests/parity/01-walls.md:23 "done"; parity/00-toolbar-and-menu.md:55). No code supports that claim. WallFromSolid exists only on branches (check/wall-from-solid, check/wall-from-solid-box); not checked here.

## vaWallSetPath -> PARTLY (main)
Main: WallSetPath registered (crates/curva-commands/src/commands/architecture/mod.rs:27); wall_path.rs:19-24 (wall then curve prompts), :37 error.wallsetpath.not_wall, :50 error.wallsetpath.straight (non-straight curve refused), :54 short path error, :56-66 doors removed when they no longer fit (done.wallsetpath.removed).
Have: a wall takes a picked straight line (test :97 a_wall_follows_the_picked_line); undo in one step (test :259); curve stays in model (not checked in code).
Missing / differs:
- Curved paths (arcs, free curves, circles) refused on main (wall_path.rs:50). VA accepts open and closed curves without a kink.
- Doors keep their distance from the start (wall_path.rs:56-58; test :384). VA moves them to the nearest point of the new path.
- Too-short path: main deletes doors that no longer fit (wall_path.rs:56-66). Notes say VA leaves them beside the wall and no longer cutting it.
- Polyline with a corner: not checked. Direction of curve (first layer on right): not checked.

## vaDoor -> PARTLY
Main (crates/curva-commands/src/commands/architecture/door.rs):
- Options :45-52: Width, Height, Hinge Left/Right (:57), Opens In/Out (:58), Top (library top_shape :59), Frame (library frame_type :60), Glazing (library leaf_glazing :61). Defaults 900 x 2100 (:34).
- Snap into wall within host(), :132-160; cut opening; test a_click_by_a_wall_puts_a_door_in_it (:242). Hinge/opens flip (:152-153; test :256).
- Frame, glazing, vision panel, muntins, sills, glazing bars, outline: library inputs listed in curva-architecture/src/library_inputs.rs:81-190 and shown in Properties (curva-app/src/panels/opo_properties.rs:254, :500).
- Away from walls: refused, `error.door.no_wall` (door.rs:71-80). The notes say VA stands a door free. Main does not.
Branch:
- Kind (Single/Double/Sliding/Folding/Pocket/Garage) on check/door-kind (door.rs:49, 61; opo_properties.rs:233-247). Kinds are defined on main (curva-architecture/src/kinds.rs:25-47, assets bundled) but no command or panel uses them on main (grep door_kinds: only kinds.rs).
- Named sizes / Other on check/named-sizes (crates/curva-document/src/named_sizes.rs; curva-app/src/panels/opening_sizes.rs; door.rs:134-160).
- FromCurves on check/doors-from-curves (door.rs:33, 55, 70-81).
- Horizontal (Left/Centre/Right) on 15 branches, e.g. check/opening-replace (commit 6394566c7 "Doors: a Horizontal option").
Missing on main and on branches:
- Aperture and maximum aperture: no code on any branch. `git log --all -S aperture -- crates` finds no commits.
- Shapes: round, circle, quarter arc, pointed, round arch. Main has top_shape only (flat/arch/pointed/slanted). No door shape option on main.
- Way of opening Sliding leaves option: not found.
- Leaves list (one or more; width automatic/percent/fixed; other opening side; fixed leaf): not found.
- Handles (type, plate, side, height, across): not found.
- Stop (width, depth): not found.
- Frame width and depth, depth follows wall: only library lining/casing kinds in Properties; no width/depth option found.
- Alignment in wall (Centre/Interior/Exterior), alignment offset, vertical alignment (Bottom/Top): not on the door command on main. Not found on branches either (opening.rs on openings-options-main has only Horizontal).
- Elevation (door): not found.
- Cut depth (None/Auto/number): main none. cut_depth exists only in the library asset files on branches (e.g. check/openings-options-main, crates/curva-architecture/assets/door-double-swing-0.5.1/object.ifcx:667). Not wired.
- Plan cut elevation, blocks (2D/3D): not found.
- Free-standing door (stands free and cuts nothing): refused on main (door.rs:71-80).

## vaDoorStyles -> PARTLY (check/styles-joined)
Branch check/styles-joined: crates/curva-architecture/src/style.rs:47-62 (Kind::Door, Kind::Window, Kind::Opening hold named sizes); :265 create, :289 duplicate, :307 rename, :321 delete (refused when in use). Door Style option: crates/curva-commands/src/commands/architecture/door.rs:54 on that branch.
Missing: no DoorStyles command registration on any branch (pairs.tsv; `git log --all -S DoorStyles` gives 1 commit, WallStyles-related, 954fd2d46). No Kind::Door in curva-app style panel. Parts (frame, stop, leaves, handles, glass, blocks, shape, way of opening, New in steps) not in the style model. Main has no door style concept.

## vaWindow -> PARTLY
Main (crates/curva-commands/src/commands/architecture/window.rs):
- Options :43-52: Width, Height, Sill (height above base; TYPE_SIZE :31 1200x1350x900), Panels 1-3 (:47), Opens Fixed/Side/TiltTurn (:56), Hinge, Flip (toggle :50), Shape Rectangle (:51) with library outline_mode choices round/arch/custom (:57-58; library_inputs.rs outline_mode).
- Sill board, sill projections, glazing bars, muntins, vision panel: library inputs in Properties (library_inputs.rs; opo_properties.rs:500).
Branch:
- Kind (Casement, Fixed, Sliding, Hung, Top and bottom hung) on check/window-kind (window.rs:53, :72; opo_properties.rs:236). Roof not offered (kinds.rs; window-roof not bundled).
- Awning and Hopper as opening types: va-openings and check/old-visualarq-openings (window.rs OPENS choices Fixed/Side/Sliding/Awning/Hopper; windows.rs Opens::Awning/Hopper). Not on main (grep finds none).
- FromCurves for windows: check/window-fromcurves (FromCurves path in its door.rs:68-100, which holds window code on that branch).
Missing / differs:
- Panels above 3: main caps at 3 (window.rs:47). Notes say as many as the user adds.
- Aperture and maximum aperture: none on any branch.
- Shapes quarter arc and pointed arch: not in library outline_mode choices.
- Sill extension inside/outside, and sill thickness: main has projections in library only; "extension" not found.
- Handles: not found.
- Cut depth: not found in code.
- Per-leaf width (automatic/percentage/fixed) and per-leaf other opening side: not found.
- Alignment (Centre/Interior/Exterior) and offset for windows: not found.
- Sliding leaves in one line: not found.
- Window can sit in curtain walls, slabs and roofs: not checked.

## vaWindowStyles -> PARTLY (check/styles-joined)
Style model: check/styles-joined crates/curva-architecture/src/style.rs:62 (Kind::Window holds sizes), create/duplicate/rename/delete :265-321.
Missing: no Style option on window.rs on that branch (grep: only door.rs:54, slab.rs:60, member.rs). No WindowStyles command registration anywhere (pairs.tsv). Sill, frame, leaves, glass, handles, blocks, way of opening: not in the style model.

## vaOpening -> PARTLY (check/openings-options-main)
Branch check/openings-options-main: crates/curva-commands/src/commands/architecture/opening.rs:26-62: Width (900), Height (1000), Sill, Horizontal Left/Centre/Right (:49-51), FromCurves (in slabs only; header :1-10 says "Only slabs host curve openings for now"). Registered there as "Opening" (crates/curva-commands/src/commands/architecture/mod.rs:32). Also in pairs for check/opening-command, check/opening-1-command, check/opening-replace.
Main: no Opening command (no recipe! registration in curva-commands/src/commands/architecture/mod.rs:25-33).
Missing: shape (rectangle only), cut depth, alignment in wall (Centre/Interior/Exterior) and offset, vertical alignment (Top/Bottom), FromCurves for walls and roofs (only slabs), layer "Openings" (not checked), opening style (see vaOpeningStyles).
Note: opening.rs TYPE_SIZE is 900 x 1000 (matches notes). Commit 712216654 on main says "Opening starts 900 x 2100" — refers to a different branch; not checked.

## vaOpeningStyles -> PARTLY (check/styles-joined)
Style model: check/styles-joined style.rs:58 (Kind::Opening holds named sizes), create/duplicate/rename/delete :265-321.
Missing: no OpeningStyles command (`git log --all -S OpeningStyles` gives 0 commits). No frame part, no shape/profile, no blocks, no attributes. Opening command does not link to a style on openings-options-main (opening.rs options list has no Style).

## vaOpeningArray -> PARTLY (check/openings-options-main; also registered on check/small-tools-main mod.rs:30)
Branch check/openings-options-main: crates/curva-commands/src/commands/architecture/opening_array.rs: options Count (default 3, :40), Spacing (default 1000, :41), Undo; steps: one opening (:45-49); copies only for plain openings of type OPENING_NICHE (make(): filter o.opo_type == OPENING_NICHE, :60-66); copies past the wall end left out and reported (header :1-3).
Missing vs notes (behaviour/24-small-tools.md:29-40; 38...md:501-520): doors and windows (only plain openings accepted); more than one selected opening (steps .one()); copies in elevation (rows above, count and distance); base points by click; refusal for openings in different walls (only not_opening error); "no starting value" (VA has none, ours defaults to 3 and 1000 mm).

## vaSlab -> PARTLY
Main (crates/curva-commands/src/commands/architecture/slab.rs):
- Options :41-45: Offset (signed distance), Reference Top/CoreTop/Bottom (:24-28, :43), Curves mode (:44), Undo.
- Corner clicks: prompts en.txt:33-34 (First corner / Next corner). Curves mode: en.txt:35 and error.slab.closed (en.txt:170): straight-sided closed polylines only; one inside another is a hole (en.txt:35).
Branch-only (name and option seen; not checked in depth):
- 3Point: check/slab-options-main (THREE mode), check/slabs-2-commands, check/slab-rectangle (THREE_POINT slab.rs:262-264).
- FromSurface: check/slab-options-main (slab.rs const SURFACE = "FromSurface"), check/slabs-2-commands, check/slab-rectangle.
- Sloped slabs: check/slab-options-main, check/slabs-2-commands ("sloped" word); check/arch-solids (sloped x6).
- Edge cut (plumb/square/flat): check/arch-solids (edge_cut x2, plumb x12); check/slab-edges (edge_cut).
- Style option and own thickness per layer: check/slab-overrides (slab.rs:57 STYLE, layer_thickness); feat/slab-styles; check/slab-notes.
- Alignment and Thickness options: slab-thickness-alignment (slab.rs ALIGNMENT, THICKNESS; that branch is origin/slab-thickness-alignment).
- Elevation option: check/slabs-2-commands, check/slab-edges (Elevation x2).
- Curved boundaries (arcs, free curves): check/slab-curved-boundary, check/slab-curves.
- SlabAdd and SlabSubtract (separate commands, not options of Slab): registered on check/slab-subtract-main, check/slab-options-main, check/slabs-2-commands and others (pairs.tsv).
Missing on main, and not found on any branch I checked as one set: 3Point, FromSurface, curved boundaries, sloped slabs, edge cut, own thickness per layer, Style, Elevation, Link to level. Which branch holds each is listed above; they are not merged into one command.


# Chunk 02 result: slab and roof commands (read-only; nothing built or edited)

Method: VisualARQ options from docs/commands/visualarq-tests/parity/07-slabs.md and 14-roofs.md and behaviour/09-slabs.md (origin/main);
reference rows in docs/commands/visualarq-reference.md:47-48. Code checked with git grep / git show on origin/main and branches.
pairs.tsv is incomplete: it lists roofs-3 roof names as Roof, RoofAdd, RoofChangeSlopeAngle, RoofExplode, RoofSubtract, but the code also
registers `roofedge` (roof_edge.rs:55) and `roofopening` (roof_opening.rs:76), which pairs.tsv does not list. Slab names `slabadd`,
`slabsubtract`, `slabsubtractstairclearance` are also not in pairs.tsv. So the registry under-counts; I checked code instead.

Note: the parity notes (07-slabs, 14-roofs) say "Curva Lite" and are partly written for another product. I checked main's code myself.

## Main facts (origin/main)
- crates/curva-commands/src/commands/architecture/slab.rs:40 NAME "slab"; options Offset (signed distance), Reference (Top/Centre/Bottom, FACES), Curves mode, Undo (slab.rs:41-46). No 3Point option on main (grep found no THREE const).
- No command named SlabAdd, SlabSubtract, SlabSubtractStairClearance, SlabStyles, Roof* on origin/main (git grep for NAME/quoted names: none).
- crates/curva-architecture/src/slabs.rs:31 and :258-293: the "newer" slab object carries an edge cut (plumb, square, level) and a test for sloped slabs. Not checked whether the `slab` command sets it.
- No roof command on main. Roof code exists only in assets and layer names (crates/curva-architecture/assets/roof-pitched-0.13.1/object.ifcx, crates/curva-app/src/panels/layers.rs:161).

## vaSlabStyles
Status: PARTLY
- Main: no SlabStyles command name and no slab-style window found. Slabs have layers (slabs.rs:234 test "a slab is its layers").
- feat/slab-styles: slabs.rs:71-88 has the style settings: style name, own layer thicknesses, load bearing (LOAD_BEARING_KEY, line 76). The style window command was NOT found under any name (checked NAME for slabstyle/slabstyles on feat/slab-styles, check/slab-edges, check/slab-newer-object, check/slab-sides-main, check/slab-walls-review, main).
- Missing (as far as found): a styles window with New/Duplicate/Rename/Delete for slab styles; a Slab style choice in the properties; attributes by style and layer (not checked on any branch; not in the behaviour note either, which lists them as missing).

## vaSlabAdd
Status: ON BRANCH check/slab-subtract-main
- check/slab-subtract-main:crates/curva-commands/src/commands/architecture/slab_subtract.rs:35 NAME "slabadd". Also on check/slab-options-main, check/slab-notes, check/slabs-2-commands, and check/slab-shape:slab_shape.rs:125 ("SlabAdd").
- Not checked in depth: several slabs with several curves, loose curve changes nothing, curves selected beforehand. Registered only; behaviour not run.
- Main: nothing.

## vaSlabSubtract
Status: ON BRANCH check/slab-subtract-main
- check/slab-subtract-main:crates/curva-commands/src/commands/architecture/slab_subtract.rs:15 NAME "slabsubtract". Also check/slab-options-main, check/slab-notes, check/slabs-2-commands, check/slab-shape:slab_shape.rs:223 ("SlabSubtract").
- Not checked in depth: slab cut in two stays one object; a slab with nothing left is removed.

## vaSlabSubtractStairClearance
Status: ON BRANCH check/slab-follows-stair
- check/slab-follows-stair:crates/curva-commands/src/commands/architecture/slab_subtract_stair_clearance.rs:20 NAME "slabsubtractstairclearance", using stair_clearance / stair_clearance_contour (line 5, 10). Also check/stair-slab-ends.
- Parity note (07-slabs.md) says: free height is typed, no starting value, no preview. Not verified on the branch.
- Main: nothing.

## vaRoof
Status: PARTLY
- Main: nothing (no command, no roof NAME).
- Best branch: check/roofs-3 (roof.rs NAME "roof", line 85; options at 86-98). Same roof code also on check/roofs-features, check/roof-openings, check/roofs-parity, check/roof-flat, check/roofs-3-fixes, check/roof-slope-per-side (names match).
- Done on check/roofs-3 (roof.rs:19-29, 86-98): Type Shed/Gable/Hip (FORMS line 43); Slope (SLOPE, DEFAULT_SLOPE); Height (HEIGHT); Overhang (OVERHANG); Alignment Top/Core top/Centre/Bottom (ALIGNMENTS line 35); Elevation (ELEVATION); Load bearing (LOAD_BEARING); Ridge Auto/Along/Across (RIDGES line 32); modes Curves, 3Point, Corners (two corners).
- Missing (not found on check/roofs-3 roof.rs or roofs.rs):
  - Edge cut: plumb, square, flat (grep for plumb/edge cut on roofs-3 roofs.rs and roof*.rs: none).
  - From Surface mode (only Curves, 3Point, Corners modes in roof.rs).
  - Roof style choice / Style option (no style in roof.rs options; see vaRoofStyles).
  - Several roofs in one command: not checked.
  - Slope for each side is not in roof.rs but in roof_edge.rs (roofedge) on the same branch; it is a separate command.
  - Name, description, tag, plan visibility, link to level: not checked.
- Not checked in depth: that 3Point and Corners produce the shapes VisualARQ gives. Registered and coded, not run.

## vaRoofStyles
Status: MISSING
- No NAME "roofstyle(s)" in pairs.tsv on any branch. Checked roofs-3 and roof-openings for RoofStyle / style in roof code: no roof style window.
- Roof code on roofs-3 says "style" in comments only (roof_slope.rs:2 "style, level" kept as an attribute of each roof).
- Missing: new/duplicate/rename/delete of roof styles; slab style for layers; attributes by style.

## vaRoofAdd
Status: ON BRANCH check/roofs-3
- check/roofs-3:crates/curva-commands/src/commands/architecture/roof_boolean.rs:144 NAME "roofadd". Also on roofs-features, roof-openings, roofs-parity (same family).
- Not checked in depth: add a closed flat curve, curve need not lie at roof height, outline grows.

## vaRoofSubtract
Status: ON BRANCH check/roofs-3
- check/roofs-3:crates/curva-commands/src/commands/architecture/roof_boolean.rs:75 NAME "roofsubtract". Holes for chimneys and skylights also use roof_opening.rs:76 "roofopening" (Curves / Remove modes, roof_opening.rs:16-17; fits() check at line 63 keeps holes inside the outline).
- Not checked in depth: that a subtract boundary that touches the edge cuts the edge (VisualARQ says it can).

## vaRoofChangeSlopeAngle
Status: ON BRANCH check/roofs-3
- check/roofs-3:crates/curva-commands/src/commands/architecture/roof_slope.rs:25 NAME "roofchangeslopeangle"; test a_picked_roof_takes_the_slope_typed_and_keeps_its_outline (roof_slope.rs:110). Per-side slope: roof_edge.rs:55 "roofedge" (separate).
- Not checked in depth: one angle for all slopes; slope limits (test at roof_slope.rs:174).

## vaRoofExplode
Status: PARTLY
- check/roofs-3:crates/curva-commands/src/commands/architecture/roof_explode.rs:17 NAME "roofexplode". Test at roof_explode.rs:111 "a roof becomes plain solids and is no longer a roof".
- Missing: VisualARQ gives one slab per slope, each with its own settings (14-roofs.md "A slab for each slope"). Curva's version gives plain solids, not slabs (its note also says a single sloping slab needs library issue 145, which is not in main).
- Button and menu: missing (per 14-roofs.md; not checked on branch).


# Result: chunk_03 (VisualARQ stair, railing, column, beam commands)

Read-only research. Nothing edited, built or checked out.

## Main (origin/main) baseline
- Architecture commands registered on main (crates/curva-commands/src/commands/architecture/mod.rs:25-49 and COMMANDS list): Wall, WallRectangle, WallSetPath, WallFromCurves, Door, Slab, CurtainWall, Window, Levels. No Stair, Railing, Column, Beam, ColumnExtend or any *Styles command.
- Main has the library assets IfcBeam, IfcColumn and railing-guard (crates/curva-architecture/assets/, added by PR #1551, commit 93d46d283), and the kinds module (crates/curva-architecture/src/kinds.rs, doors and windows only). No command places them.
- Main selection kinds: SelBeam and SelColumn (crates/curva-commands/src/commands/select/mod.rs:123-124, sel_kinds.rs:76-77). No SelStair or SelRailing.
- wall_edit.rs:722 has is_railing() (opo_type starts with "railing"), used for point drags only.

## Where the objects live (branches; none is an ancestor of another, so pieces are spread out)
- Stair + StairClearanceContour: check/railing-day-2 (most complete; also has Railing, RailingGap, SlabSubtractStairClearance). Also check/library-built-stairs (Stair, StairClearanceContour, no railing).
- Railing: check/railing-day-2 (railing.rs, railing_gap.rs, railings.rs). Also check/controls-railing (Railing recipe only).
- Column, ColumnExtend, ColumnUnextend, Beam, BeamSetPath, BeamSplit, BeamSetPoint, BeamFromCurves: check/columns-parity (architecture/mod.rs:42-49; member.rs, column_extend.rs, beam_path.rs, beam_point.rs, beam_split.rs, beam_curves.rs). check/columns-part-5 has the same set.
- Insert marks: check/column-mark (crates/curva-architecture/src/members.rs tests at 589-595: axes and cross/circle marks).
- Profile from curve: check/profiles-4 (architecture/profile_from_curve.rs, profile_curve.rs in document).
- Sizes per kind (Column, Beam, Door...): check/styles-joined (crates/curva-architecture/src/style.rs:40-70, enum Kind = Wall, Slab, Roof, Column, Beam, Opening, Door, Window). No Stair or Railing kind.
- Pairs registry: "StairStyles", "RailingStyles", "ColumnStyles", "BeamStyles", "SlabSubtractStair" are registered on 0 branches. "Stair", "Railing", "Column", "Beam", "ColumnExtend" are registered on 63, 25, 175, 175 and 26 branches respectively (names only). "StairClearanceContour" is on 63 branches.

## Per command

### vaStair -> Stair  [PARTLY]
Evidence: check/railing-day-2:crates/curva-commands/src/commands/architecture/stair.rs:21-86 (options: Height, Tread, Width, BaseOffset, Alignment (Center/Right/Left), Style (Default/Balanced), Steps, Numbers, FirstNumber, Spiral mode with Outer/Turn Left/Right, LandingAfter, TopSlab, BottomSlab, Link). Core: check/railing-day-2:crates/curva-architecture/src/stairs.rs:29-63 (straight, L-shaped, walkline and SPIRAL types from library 0.4.0). Comfort rule: stair.rs and stair_tests.rs (grep "comfort", "540"). Also on check/library-built-stairs:crates/curva-commands/src/commands/architecture/stair.rs.
Options found on branch: height, tread, width, base offset/elevation, alignment, style Default/Balanced, steps, numbers, first step number, spiral option (present as option), landing after, top and bottom slab thickness, link, comfort rule.
Missing or waits on OPO (per parity/11-stairs.md, lines 24, 49-50, 66-70, 79, 136, 154-156, 179-183, 188-189, 199):
- Tread board, nosing, riser board (on/off, thickness): waits on OPO (library issue 138). Not on the branch.
- Slab left out or added again: waits on OPO (issue 138).
- Two flights in one line with a landing; landing flat or steps; straight or curved landing edges: waits on OPO (issues 138, 150).
- Spiral turning angle, radius, clockwise; spiral points: waits on OPO (issue 146). Spiral option is present in the branch command, parity says it is not usable yet.
- Balanced (winders): branch maps the option to corner=winders (stairs.rs:187-189), but parity says the pinned OPO fails on winders.
- Spiral button and right-click Properties/Style Properties/More...: missing.
- The stair style window (StairStyles): missing (see vaStairStyles).

### vaStairStyles -> StairStyles  [MISSING]
Searched: no StairStyles registration (pairs.tsv, 0 branches); no recipe or string in code on origin/main or on railing-day-2, library-built-stairs, styles-joined, columns-parity, controls-railing. Only docs (origin/main:docs/commands/visualarq-reference.md:49; behaviour/12-stairs.md:41).
Stair kind is absent from check/styles-joined style.rs Kind enum. Parity 11 marks "Command for stair styles: done ... EveryValueOfAStyleCanBeChangedInItsWindow" with C# test names (StairStyleTests.cs); I could not find that in the Rust code, so the claim is unverified.

### vaStairClearanceContour -> StairClearanceContour  [ON BRANCH check/railing-day-2]
Evidence: check/railing-day-2:crates/curva-commands/src/commands/architecture/stair_clearance_contour.rs:15-16 (CLEARANCE = "ClearanceHeight", THICKNESS = "SlabThickness"); stair_clearance_contour_tests.rs; core stair_clearance.rs. Also on check/library-built-stairs (command file present).
Registered on 63 branches. Not checked in depth: closed curve at stair top, pick of the stair step.
Note for the coordinator: the slab hole command is named SlabSubtractStairClearance on railing-day-2 (slab_subtract_stair_clearance.rs), not SlabSubtractStair as the notes say.

### vaRailing -> Railing  [PARTLY]
Evidence: check/railing-day-2:crates/curva-commands/src/commands/architecture/railing.rs:24-47 (FromCurves, OnObject, ReSide, Inset, Height, BaseOffset, Infill, PostSize, PostSpacing, RailDiameter, BalusterDiameter, BalusterSpacing, RailLift, RailStopStart, RailStopEnd, DeleteInput, LoadBearing, Posts, MiddleRail, TopRail; default Alignment Centre at line 102; Infill default Balusters at 104). Core: check/railing-day-2:crates/curva-architecture/src/railings.rs (railing-guard object). Gaps: railing_gap.rs (RailingGap command, gates).
Missing or waits on OPO (per parity/12-railings.md lines 157-205, 212-213, 221-237):
- Add and delete rails, posts, balusters freely: missing (parts are fixed).
- Placement across the path (exterior, centre, interior) and sideways distance: waits on OPO (issue 156).
- Rail placement in height (top, centre, bottom) beyond TopRail/MiddleRail: waits on OPO (issue 139); distance up or down: waits (156).
- Orientation on a slope (Aligned or Vertical), end cut (Square or Plumb), margin where the rail stops: waits on OPO.
- Corner: branch has a square end with a notch; no none/break/mitre/flat choice: waits on OPO (issue 139 point 5, and the corner parameter).
- Profile choice (round only), own profile, turn of the profile: waits on OPO (issues 139, 157).
- Posts: leave out (only for bar infill); post distance from ends; post profile choice; posts square to their stretch: waits on OPO (156, 139).
- Balusters: spread from start/middle/end (always even on branch); margin to posts; gap at top: waits on OPO (156, 139). Largest distance is a clear gap on branch (differs).
- Opening under the top rail; glass or mesh infill: missing per parity (the infill list on the branch was not checked).
- Load bearing: present (LoadBearing).
- Curves: arcs and free curves waits on OPO (issue 65).
- Right-click Properties / Style Properties / More...: missing.

### vaRailingStyles -> RailingStyles  [MISSING]
Searched: no registration (pairs.tsv, 0 branches); no code on main or railing-day-2 (no style module in railing-day-2 crates/curva-architecture/src); not a Kind in styles-joined. Docs only: origin/main:docs/commands/visualarq-tests/behaviour/13-railings.md:31.

### vaColumn -> Column  [PARTLY]
Evidence: check/columns-parity:crates/curva-commands/src/commands/architecture/member.rs:17-29 (Profile, Width, Depth, Height, Justification, Rotation, Elevation, Load bearing, Mirror, OffsetX, OffsetY, Section, ToLevelAbove; Justification default Centre at 74 and 89). Core: check/columns-parity:crates/curva-architecture/src/members.rs:50-82 (justification_h/v, rotation, mirror).
Found elsewhere:
- Insert mark (triangle, axes, cross/circle): check/column-mark:crates/curva-architecture/src/members.rs:589-595 (tests). Not in columns-parity.
- Sizes per style (named sizes, Other): check/styles-joined:crates/curva-architecture/src/style.rs:55-57 and the doc header at lines 1-20.
- Profile from curve (Profile Manager pick): check/profiles-4:crates/curva-commands/src/commands/architecture/profile_from_curve.rs (Name option at line 17; default names Profile, Profile 2...).
- Steel I sections by name (IPE, HEA, HEB, HEM): check/columns-parity:crates/curva-architecture/src/steel_sections.rs (IPE at line 19-20; also steel_sections_he.rs).
Missing options (no hits on any branch checked; keyword searches for coating, isocurve, plan visibility, extract, duplicate in the architecture and panel dirs):
- Coating (one component, thickness, 20 mm default): MISSING everywhere checked.
- Isocurves (switch and density): MISSING.
- Plan visibility (hidden, projection, projection with overhead): MISSING (parity 09 line 136 also says so).
- Column blocks, 3D block and 2D block (Blocks tab): MISSING for columns (only generic blocks panel found).
- Profile Manager window: New, Duplicate, Rename, Change geometry, Extract curve, Types, Delete: MISSING (profiles-4 has only the single-profile command; Duplicate and Extract not found).
- Insert mark: on check/column-mark only, not in columns-parity or main.
- Insertion point picked and typed X, Y, Z: not checked.
- Column with an own profile, and extend link to slab or roof: waits on OPO (per parity 09).

### vaColumnStyles -> ColumnStyles  [PARTLY]
- Style window command: MISSING (no ColumnStyles registration or recipe anywhere checked; docs only: origin/main:docs/commands/visualarq-tests/behaviour/10-columns-and-beams.md:48).
- Style data (named sizes, rename, duplicate, delete, Other when a size goes): ON BRANCH check/styles-joined:crates/curva-architecture/src/style.rs (doc header lines 1-20; Kind::Column at 55).
Missing options: the window itself; coating tab; blocks tab (2D and 3D); parts tree with add and delete parts; attributes (layer, section style, render material); each attribute from object, style, layer or projection; picture of the style. (Parity 09 lines 148-168.)
The coordinator's "one Styles panel for every kind" pointer: styles-joined covers Column, Beam, Door, Window, Opening, Wall, Slab, Roof, but not Stair or Railing.

### vaColumnExtend -> ColumnExtend  [PARTLY]
Evidence: check/columns-parity:crates/curva-commands/src/commands/architecture/column_extend.rs:18-19 (extend_to, own_height), 83-86 (ColumnExtend steps, prompt.column.extend.columns), 128-131 (ColumnUnextend). Recipes at architecture/mod.rs:43-44. Also on check/columns-part-5 and check/beam-cuts-fixes.
Found: extend to chosen boundary objects; Unextend command (ColumnUnextend).
Missing (parity 09 lines 97-99, 197-202):
- Direction option Top or Bottom: not found by name in column_extend.rs (only the boundary step and Undo).
- Unextend option All (all boundary objects): MISSING.
- Only the covered part extends (rest keeps its height): parity says needs an OPO step (not checked).
- Link: end follows the boundary and ends when it is deleted: MISSING per parity (behaviour/23).
- Sloped top of the covering object: waits on OPO (09 line 197).

### vaBeam -> Beam  [PARTLY]
Evidence: check/columns-parity:crates/curva-commands/src/commands/architecture/mod.rs:45-49 (Beam, BeamSetPath, BeamSplit, BeamSetPoint, BeamFromCurves); beam_path.rs (path from a straight line or polyline); beam_point.rs; beam_split.rs (split at a point, same settings on both); beam_curves.rs; member.rs (Beam options as for Column, no height); member_cuts.rs (corner cuts and end cut values, set_cut at line 9-10).
Found on branch: path curve, start and end point picking, split, from curves, justification, roll (Rotation), mirror, elevation, load bearing, sizes by style (styles-joined).
Missing or waits on OPO (parity 10-beams.md lines 46, 62, 73, 90-91, 117-122, 129, 133, 151-159, 163, 164, 183-202, 211):
- Cut ends: start and end cut plane (vertical, horizontal, perpendicular, Auto) and maximum extension: parity says waits on OPO (issue 55). Note: member_cuts.rs on columns-parity has end-cut values and corner cuts, which contradicts the parity line. Not verified in depth.
- Joints where beams meet (mitre or cut to each other): waits on OPO (issue 55).
- Cut length shown: waits on OPO.
- Curved beam from an arc or free curve: waits on OPO (issue 65); a beam from a curve keeping control points: waits.
- Line hidden where it touches a wall, slab or roof (same section style): MISSING (parity 10 line 202).
- Plan visibility (hidden, projection, projection with overhead): MISSING.
- Line type of the beam line in plan: fixed dash-dot on branch (differs).
- Add, subtract and extract solids; add and remove interferences: MISSING (behaviour/22).
- Right-click Properties, Style Properties, More...: MISSING.
- Profile sizes list in the style: on styles-joined (present); own profile: waits on OPO (issue 149).
- Steel sections by name: present on columns-parity (steel_sections.rs).

### vaBeamStyles -> BeamStyles  [PARTLY]
- Style window command: MISSING (no BeamStyles registration or code; docs only: behaviour/10-columns-and-beams.md:48).
- Style data (named sizes): ON BRANCH check/styles-joined:crates/curva-architecture/src/style.rs:57 (Kind::Beam holds sizes).
Missing options: as for ColumnStyles (window, parts tree, attributes, picture of the style, layer and visibility, render material as data only, section style); also "channel and angle" beam profiles and the style Grasshopper wizard (not checked in depth).

## Notes on evidence quality
- "Registered" in pairs.tsv only shows the name exists on a branch, not that it works.
- Parity notes (docs/commands/visualarq-tests/parity/09-12) claim several "done" items with C# test names (StairStyleTests.cs, StairTests.cs). Those are not Rust files in these branches; I did not verify them.
- Branches are behind main by 60 to 180 commits; none of the chunk's branches is merged into main.
- Not checked in depth: exact behaviour of each option (only presence of names or code); the Grasshopper style wizards; IFC export for these objects (parity says it waits on opo-rs issue 118).


# Chunk 04 result: vaCurtainWall, vaCurtainWallStyles, vaCurtainWallExtend, vaFurniture, vaFurnitureStyles, vaElement, vaElementStyles, vaAddSolids, vaSubtractSolids, vaExtractSolids

Method: read the notes in docs/commands/visualarq-tests (behaviour 15, 21, 08-common solids; parity 13) and the reference row (visualarq-reference.md: step 4 curtain/solids, step 5 furniture/element, no LEFT OUT). Searched origin/main code, then the branches listed by pairs.tsv (registrations) and by name (curtain, furniture, element, arch-solids, styles-joined). Commands are registered by name only in the recipe lists; the names here are the Curva names (no va prefix).

Main-only facts:
- origin/main registers only CurtainWall (crates/curva-commands/src/commands/architecture/mod.rs:31). Main has no WallExtend, CurtainWallExtend, CurtainWallStyles, Furniture, Element, AddSolids, SubtractSolids or ExtractSolids registration (checked with git grep on origin/main crates).
- Coordinator pointers checked: #1693 (curtain step 1) is in main (log). #1695, #1617, #1712 not in main. styles-joined, arch-solids*, furniture*, curtain-* are unmerged branches (git log origin/main..BRANCH).

## vaCurtainWall: PARTLY
In main (origin/main:crates/curva-commands/src/commands/architecture/curtain_wall.rs:36-52): one straight run from points, options Height, Alignment (Left/Centre/Right), Offset, Across, Up, Columns, Rows, Anchor (Start/Centre/End), Panel (Front/Inside/Centre/Outside), Lean, ToLevelAbove, Undo. Architecture core origin/main:crates/curva-architecture/src/curtain_walls.rs.
- FromCurves: branch check/curtain-styles (CurtainWallFromCurves, crates/curva-commands/src/commands/architecture/curtain_wall.rs:198-204; also registered on check/curtain-panels and check/curtain-section). Flat straight pieces per the branch header; arcs/free curves not checked (the notes say they wait on OPO).
- FromSurfaces: branch check/curtain-surfaces-2 (curtain_from_surface.rs header) and origin/curtain-walls-2. Upright rectangles only; leaning or non-rectangular surfaces refused (header says so).
- Missing (options not found in main OptionDef list or any branch searched): frame and mullion own profiles and leaving them out; panel gap; empty infill; cell types 3 and 4 (parts one above another or side by side, each with its own division); supports behind panels; panel material per cell (CurtainWallCellMaterial: not on any branch, grep for CellMaterial/cell_material in crates found nothing); lean from the top point (only the Lean number option on main); curved paths and leaning surfaces (per notes, wait on OPO).
- Note: check/curtain-styles and check/curtain-panels have CurtainPanel (Glass/Solid/Nothing per bay, curtain_panel.rs header). That is a per-bay choice, not VisualARQ's cell material.

## vaCurtainWallStyles: PARTLY
- On branch feat/curtain-style-kind: Kind::CurtainWall holds sizes (crates/curva-architecture/src/style.rs:59-60, mullion and transom profiles). Commit "Styles: a curtain wall style kind, holding sizes".
- Missing: no CurtainWallStyles command or style window registered on any branch (pairs.tsv has no such name). No style parts (grid, panels, frame, mullions, supports), no New/Duplicate/Rename/Delete for curtain styles. On check/styles-joined the object-style store (crates/curva-document/src/object_styles.rs header) lists sizes for columns, beams, openings, doors, windows and layers for walls, slabs, roofs; curtain wall is not one of them, and there is no object-style panel on that branch.

## vaCurtainWallExtend: PARTLY
- On branch check/curtain-extend: WallExtend and WallUnextend (crates/curva-commands/src/commands/architecture/wall_top.rs:15-19, 64-68; is_curtain at line 109). A curtain wall is taken up to the object above it and follows it; unextend takes it back (tests extend_makes_the_wall_follow..., unextend_takes_the_top_line_away). Command name is WallExtend, not CurtainWallExtend.
- Main has only the stored height HEIGHT_BEFORE in origin/main:crates/curva-architecture/src/curtain_walls.rs:31, not the command.
- Missing: extend down (VisualARQ Direction Top/Bottom: wall_top.rs has no options, OPTIONS empty at line 19); Unextend option All (WallUnextend OPTIONS empty, line 68); choosing the target kinds as VisualARQ lists them (surface, polysurface, wall, stair, slab, roof) was not checked beyond the object-above rule.

## vaFurniture: PARTLY
- On branch check/furniture-on-main (also check/furniture-main, check/furniture-library, check/furniture-grips, check/furniture-flips; furniture-1 has 2 commits only): crates/curva-commands/src/commands/architecture/furniture.rs header and options: block from picked objects, base click then turn click, layer Furniture, option Library (bed, chair, desk, shelving, sofa, storage, table; seven bundled objects), option FromObjects. Flip: check/furniture-flips ("a flip that mirrors the piece about its middle"). Rotate grip with 15-degree steps and wall-distance grip: check/furniture-grips crates/curva-app/src/furniture_grips.rs.
- Missing: Scale X, Y, Z (furniture.rs header on the branch: "styles, the settings panel and the plan drawings come later"; element.rs: "Sizes (Scale) ... come later"); Vertical alignment (not found); Model and Plan blocks and plan drawing (header: plan drawings later); Import of a Rhino file into a block (not found); Styles (see FurnitureStyles); Elevation and Link to level (not found); typed position and rotation were not checked.

## vaFurnitureStyles: MISSING
- Not registered on any branch (pairs.tsv and git grep for FurnitureStyles on origin/main and branches). No furniture kind in the object-style store (styles-joined object_styles.rs header) nor in feat/curtain-style-kind style.rs. Nothing else found.

## vaElement: PARTLY
- On branch check/furniture-on-main: crates/curva-commands/src/commands/architecture/element.rs (header lines 1-8): block from picked objects, turn, layer Elements, option Alignment with nine points plus base (ALIGNMENTS table line 24, ALIGNMENT line 20). Also on check/furniture-main, check/furniture-flips, check/furniture-grips, check/furniture-library, check/element (the last only the Add Element commit).
- Missing: Scale; styles (ElementStyles); two blocks (model and plan) and plan drawing; Import of a Rhino file; vertical alignment; elevation and link to level (not found); the tree and person elements from OPO (no library for elements on these branches; the library is furniture only).

## vaElementStyles: MISSING
- Not registered on any branch (pairs.tsv and git grep for ElementStyles). No element kind in the object-style store or in the curtain style kind branch.

## vaAddSolids: PARTLY
- On branch check/arch-solids-review (also check/arch-solids, check/arch-solids-2): crates/curva-commands/src/commands/architecture/add_solids.rs. Registered at mod.rs:30 (recipe!("AddSolids")) and order.rs:429. Picks walls, then solids; each solid joins the walls it touches; a solid that touches none is refused. Spec: docs/specs/architecture-solids.md on that branch (its draft text says "not built", but later commits implement it).
- Missing: slabs only on check/arch-solids-2 (slabs keep solids, commit message; not run per its own test note); roofs and columns not found on any branch searched; interferences (Add and Remove interferences, the other half of VisualARQ's solid tools) not found on any branch searched (grep "interferen" in the solid command files only).

## vaSubtractSolids: PARTLY
- On branch check/arch-solids-review: crates/curva-commands/src/commands/architecture/subtract_solids.rs:14-16, registered mod.rs:31. Walls only. Same missing list as AddSolids (slabs only on arch-solids-2; roofs, columns and interferences not found).

## vaExtractSolids: PARTLY
- On branch check/arch-solids-review: crates/curva-commands/src/commands/architecture/extract_solids.rs:12-19, registered mod.rs:32. Picks walls and returns the solids they keep (added or cut) as objects where they are. No OPTIONS (line 16). 
- Missing: choosing single solids by click (VisualARQ: select the solids in it, or All); the All choice is implicit (all kept solids of the picked walls), not an option; roofs and columns not found; control point to move a solid was not checked on the branch.

## Honesty notes
- "Registered" in pairs.tsv is a name only. Behaviour on branches was read from file headers, option tables and commit messages, not from running or building (no cargo).
- The parity notes in docs/commands/visualarq-tests are Curva Lite's own claims ("done") and are not evidence about this repo; I used them only for the option lists.


# Chunk 05 notes (read-only; origin/main and remote refs; nothing built)

Method: option lists from docs/commands/visualarq-tests/behaviour (22-edit-tools, 27, 05, 06, 07, 08, 36, 37, 41) and parity notes. Code searched with git grep on origin/main and on selected remote branches (per-ref scans). pairs.tsv column 2 holds Curva registered names only; VisualARQ names (va*) are not registered anywhere, so the mapping is by meaning.

Caveat on the docs: parity notes mark several items "done" citing tests (SolidsTests, LevelTests, SeveralLevelsTests, SetLevelViewTests). None of these test names exist in origin/main or in the branches I checked (grep on main, check/levels-polish, check/levels-floor-plan, check/arch-solids, check/arch-solids-2 returned 0 files). Treat those "done" marks as unverified.

## vaAddInterferences — MISSING
Options (22-edit-tools.md "Interferences"): select Curva objects, then closed solids or other Curva objects that cross them; the first objects lose the shared volume; the second objects stay separate (do not move with, hole stays on delete).
- Search: `interferen` (case-insensitive) in crates/ across all 1174 remote refs: zero hits. Docs only (docs/commands/visualarq-reference.md:65; parity/00-toolbar-and-menu.md:125).
- AddSolids / SubtractSolids are a different feature (volume added to or taken from one object). Registered on check/arch-solids, check/arch-solids-2, check/arch-solids-review (SubtractSolids: crates/curva-commands/src/commands/architecture/subtract_solids.rs). Not interference.

## vaRemoveInterferences — MISSING
Options: select object, then the objects that cut it; remove the cut. Same search result as above: nothing in any remote ref's crates.

## vaSplit — PARTLY
Options (22-edit-tools.md "Splitting"): Point mode (clicks along wall/curtain/beam/railing paths); or cutting curves (each part keeps settings; cut square to path; door/window goes with part holding its middle; command line count); several curves give several parts.
- Main: crates/curva-commands/src/commands/edit/split.rs:1-5 (Split = Rhino curves, Point mode for curves), support.rs:344-352 (curves_of: curves only; walls are OPO objects, not curves). So no wall/beam split on main.
- Branch check/wall-trim-split-review: WallSplit, crates/curva-commands/src/commands/architecture/wall_split.rs:20-28 (one wall, one point; a door/window stays with the half it stands in; ends and openings refused).
- Branch check/beam-cuts (also check/beam-cuts-fixes, check/member-styles): BeamSplit, architecture/beam_split.rs (straight beam, one point).
- Missing: cutting walls/beams/railings/curtain walls/slabs by curves (no branch found); several points in one run and several curves at once (WallSplit takes one point, no curve step; not checked whether it repeats); railing, slab and curtain-wall point split (not found); split parts keeping the wall's settings and the square cut (wall_split.rs keeps settings per its doc comment, not verified against curves).

## vaFillet — PARTLY
Options (22-edit-tools.md "Fillet"): pick two walls/curtain walls/beams/railings near ends; arc of Radius (0 = sharp); Join (yes/no); Trim; ExtendArcsBy (arc or straight).
- Main: no wall fillet. Main Fillet is for curves (command_bar.rs:78) and FilletEdge for solid edges (solids checks). Not walls.
- Branch check/wall-fillet (only branch found): crates/curva-commands/src/commands/architecture/wall_fillet.rs:1-5 and :18-20 (`join_walls`): two straight walls, radius 0, each trimmed or extended to where the lines cross; parallel walls refused; one undo step. Called by curve Fillet (crates/curva-commands/src/commands/nurbs/curves/fillet.rs on that branch).
- Missing: Radius above 0 (arc); Join option (merge the three into one object); ExtendArcsBy; Trim as a choice (always trims here); curved walls; beams, curtain walls, railings (not found).

## vaFlip — PARTLY
Options (22-edit-tools.md "Flip"): walls (layers swap, alignment left/right, offset sign flips, centre stays; doors/windows unchanged; flip twice = same); curtain walls; beams; railings; doors and windows (a door flipped by itself turns half round).
- Main: crates/curva-commands/src/commands/edit/flip.rs:1-2, 13-25: reverses curves and turns surfaces/solids. Walls not handled (bodies_of/curves_of, support.rs:331-352).
- Branch check/wall-flip-main (also feat/wall-flip-layers): crates/curva-commands/src/commands/architecture/wall_flip.rs:1-5, 28 (Flip swaps the wall's layers; doors and windows keep their places — matches VisualARQ). Alignment and offset sign: not checked.
- Branch check/object-flips: edit/flip.rs:5, 30-32 (beams: reverse the path; beams are covered here).
- Branch check/curtain-flips: commit message "Curtain walls: flip reverses the baseline and swaps Left and Right" (not checked in code depth).
- Missing: railings (not found on any branch I checked); doors and windows flipped by themselves (leaf to other side, hinges to other end) — door.rs in main only has placement flags (`hinge_flipped`, `swing_flipped`, door.rs:152-160), no flip of an existing door; alignment/offset sign for walls not verified.

## vaLevels — PARTLY
Options (05-levels.md, 06, 36): buildings (add, rename, elevation, boundary, duplicate); levels with height, elevation, cut plane height, top/bottom offsets; several levels at once (Add levels window); sub-levels; duplicate; Levels panel with Visible switch, Linked switch, Isolate, Show all, level states (save/load/delete), boundary, floor plan, ceiling plan, level marks, right-click menu.
- Main: crates/curva-document/src/levels.rs:54 (add), :131 add_level (3 m above highest, STOREY_MM 3000 at :9), :136 rename, :163 set elevation, :179 remove, :197 set current, :151 walls_on_level, :209 put_on_level. Panel: crates/curva-app/src/panels/levels.rs:29 (`levels_panel`), command crates/curva-commands/src/commands/architecture/levels.rs:12. One list of levels, one elevation each, no building, no height/cut/offset columns.
- Branch check/levels-polish (most complete on data model): sub-levels add_sub_level levels.rs:391; buildings add_building :412; hidden flag :88; cut_height per level :94-95 (CUT_HEIGHT_MM 1400 :106); building boundary field :212; isolate_level :765, show_all_levels :770, isolate :273, show_all :295; level states levels/states.rs (level_state_names :55); duplicate levels/duplicate.rs:10 (level), :30 (building); offsets (top/bottom, grep count 27); Linked/Isolate/Sub-level/Set boundary/Level states/Show all levels strings. Not in main.
- Branch check/levels-floor-plan: "Floor plan" button crates/curva-app/src/panels/levels.rs:110 and level_floor_plan :200; crates/curva-app/src/named_views.rs:59 set_view_to_floor_plan; also an Isolate button (panel). No sub-levels or states there.
- Branch check/ceiling-plan: crates/curva-document/src/plan/ceiling.rs:22 ceiling_selection, :45 ceiling_limit (ceiling plan logic). Not on main.
- Branch check/level-marks: level-mark code (16 hits on "level.?mark"); not checked in depth.
- Branch check/level-cut, check/level-cut-height: cut plane code (1-2 hits; not checked in depth).
- Missing on main: buildings; sub-levels; per-level cut plane height; top and bottom offsets; Visible switch; Isolate / Show all; Linked switch per level; building boundary; level states; duplicate; several levels at once; floor plan button; ceiling plan; level marks in elevations; right-click menu. Also the per-object Link to level switch: only roof.rs on branches (LinkToLevel, 14 branches). Walls do go on levels on main (OnLevel, levels.rs:25).
- Note: no single branch has all of these: levels-polish has the data model, levels-floor-plan has the floor plan button.

## vaSetView — PARTLY
Options (38 help; 41-small-commands.md): Level (set view to a level: top view, cut on, zoom) and Model (back to the model view).
- Main: no SetLevelView / vaSetView command. flat_space.rs:81 mentions Rhino's SetView only.
- Branch check/levels-floor-plan: "Floor plan" button (panels/levels.rs:110, :200) and named_views.rs:59 `set_view_to_floor_plan` = the Level option, as a panel button, not a command. Name SetLevelView is registered on no branch (only in docs).
- Missing: a typed command with Level/Model options; the Model option (none found); the level's own "Set" button per level (levels-floor-plan has the button; the parity note says the display mode is not changed).

## vaPlanView — PARTLY
Options (08-plan-and-section-drawings.md): a drawing placed in the model (PlanDrawing): level choice (or floor/ceiling plan type), boundary (two corners or a curve), cut plane height (follows level or own), view depth (Level, Level below, Unlimited, No projection), show boundary, title, name, description; automatic update (UpdateDrawings); ceiling plan (reflected).
- Main: live plan per viewport, cut from the level (crates/curva-viewport/src/plan_screen.rs:187 level_plan_cut, :211 pane_plan_cut). Detail on a sheet = live view with Projection Top/Front/Right/Perspective, Scale, Lock (crates/curva-commands/src/commands/layouts/detail.rs:1-2, :13 PROJECTIONS). That is the nearest thing to a placed plan, and it updates live.
- Branch check/ceiling-plan and check/reflected-ceiling-view: ceiling plan spans (plan/ceiling.rs). Not checked in depth.
- Missing: PlanDrawing command (not on any branch; grep for "PlanDrawing" hits only ui_checks printing names); plan type choice (floor or ceiling) for a placed plan; boundary by rectangle or curve; view depth options (grep for "unlimited" / "no projection" / "level below" in branches: none); cut plane per drawing; show boundary; title; UpdateDrawings command (not found; the Detail is live, so no update needed).

## vaPlanViewStyles — PARTLY
Options: the style of a plan view (cut fill, beyond, above and below the cut; the 08 note lists "styles for drawings" under Later).
- Main: style panel "Plans and sections" tab: crates/curva-app/src/style_panel/drawings.rs:1-25 (cut, beyond, above/below); crates/curva-document/src/style/mod.rs:314-333 (cut, plan_height, beyond).
- Missing: a style chosen per placed plan drawing (no placed plan drawing exists on any branch); styles for drawings listed as Later in 08; fills by material (Later).

## vaSection — PARTLY
Options (07-sections.md, 37-section-line-styles.md): SectionLine (points, side, depth, reference, Flip = reverse); arrows and reference text at both ends; jogs (SectionAddJog / SectionRemoveJog); section styles (arrows, text, line); Sections panel (new, delete, live section, align, set); SectionDraw (section view drawing); ReverseSection.
- Main: crates/curva-commands/src/commands/annotate/section_line.rs:1-12 (Depth, Reference, Flip = viewing direction, side from click); registered annotate/mod.rs:57 (`SectionLine`); document crates/curva-document/src/section_line.rs:18-49 (DEFAULT_DEPTH_MM, reference, ARROW_MM :33 arrows as curves). Reverse = Flip option (not a separate command). SectionDraw: crates/curva-commands/src/commands/documentation/mod.rs:11 (cut outlines and visible edges; rhino-reference.md:303 says partly: materials per layer and redraw not done).
- Branch check/section-lines-main (also check/section-lines, check/section-lines-2, check/section-line-grips): SectionAddJog / SectionRemoveJog: crates/curva-commands/src/commands/annotate/section_jog.rs:45, :77; document section_line/jog.rs; arrow shapes crates/curva-document/src/section_line/arrow.rs:9-37 (ArrowShape, ArrowMark) on check/section-lines-main.
- Missing: Sections panel (vaSections: new, delete, live section, align, set) — no panel code on any branch (the word "Sections" only appears as a layout name); live section (no code; only doc strings on check/live-sections-view, check/section-view-app, check/section-draw); align view and set view to a section (not found); right-click menu entries (differs by design); section styles list as a separate style object (only arrow shapes found; not verified); start and end text A / A' (main shows a reference circle; not verified); jogs are not on main (branch only).


# chunk_06 result (read-only; origin/main and branches via git grep / git show)

Notes-level evidence. Branch "registered" = seen in a recipe!/name registration only.

## vaSection -> PARTLY
- main: crates/curva-commands/src/commands/annotate/section_line.rs (SectionLine: path of 2+ points, Enter ends; options Depth, Reference, Flip, Undo; side click). Doc-comment lines 1-9.
- main: crates/curva-document/src/section_line.rs:41-57 (SectionLine record: flip, depth, reference, arrows_stored). Marks at both ends via PR #1682 (commit 211871676 on main).
- main: properties panel crates/curva-app/src/panels/properties/annotations.rs:85-95 (flip, depth, reference).
- MISSING: Style (no per-line style record on main; no SectionStyles command); Name, Description, Elevation (not in the record on main; not searched on branches); jog add/remove (see below).

## vaSections (Sections panel) -> PARTLY
- main: no Sections panel found (no "Sections" panel or list code in crates/curva-app/src on main).
- branch check/section-view-app: crates/curva-app/src/panels/views.rs:56-61 (a "new section" button that submits SectionLine). Not merged to main.
- Live section per view: branch check/section-view-app: crates/curva-app/src/clipping.rs:43-60 (sections cut per view). Main has only ClippingPlane (rhino-reference.md:388-391) as the manual route.
- MISSING: the panel itself (list, Delete, Live toggle, Align, Set) and per-line live section toggle; not found on main. Align/Set not verified on branch.

## vaSectionStyles -> MISSING
- main: no section-line style. crates/curva-commands/src/commands/layouts/section_style.rs is Rhino-style solid-cut hatch (SectionStyle), not a line style with arrows/text.
- Searched section branches (49 refs matching section/live/views-panel names) for SectionStyles, arrow kinds (Triangle, Ribbon, Circle, Block) in section-line code: nothing found. Hits for Ribbon/Triangle elsewhere were not checked.

## vaSectionAddJog -> ON BRANCH check/section-line-grips
- branch check/section-line-grips: crates/curva-commands/src/commands/annotate/section_jog.rs:1-8 (SectionAddJog; Offset option), registered at annotate/mod.rs:37.
- Also registered on check/section-lines, check/section-lines-2, check/section-lines-main (pairs.tsv). Not merged to main. Only the header was read.

## vaSectionRemoveJog -> ON BRANCH check/section-line-grips
- same file section_jog.rs (SectionRemoveJog), registered at annotate/mod.rs:38. Not merged to main. Header only.

## vaSectionReverse -> DONE IN MAIN (as the Flip option, not a command name)
- main: annotate/section_line.rs FLIP option (const at top of file), flip applied in finish(); document section_line.rs:41-46 (flip field); properties annotations.rs:85 (flip_section_line).
- No ReverseSection command on main or the section branches. A control arrow for flip is on check/section-line-grips (commit 924437ac2, "a flip arrow on the selected line").

## vaSectionView -> PARTLY
- main: crates/curva-commands/src/commands/documentation/section_draw.rs:1-12 (SectionDraw: cut outlines and visible edges beyond to depth, layer Sections::Drawing); registered documentation/mod.rs:14. Step list at line 34 asks only for the section line; no placement step found on main.
- branch check/section-view-app: crates/curva-document/src/section_view.rs:1-10 (section view = saved view of kind Section whose viewpoint is its section line, updates with the line). No command registration for it found.
- MISSING on main: Style; placing the drawing at a sheet point (not seen on main); a live section view that follows its line (branch only).

## vaSectionViewStyles -> MISSING
- main: docs/commands/visualarq-tests/behaviour/08-plan-and-section-drawings.md "Later": "styles for drawings". No registration found on main or the section branches checked.

## vaSpace -> PARTLY (on branch check/space-edit-review; not in main)
- main: no Space command (no recipe!("Space") on main). Spec only: docs/specs/visualarq-documentation.md:29.
- branch check/space-edit-review: crates/curva-commands/src/commands/annotate/space.rs:1-12 (doc), options 24-41: Name, Pattern (hatch), Height, Way (Point, All, Outline), Area (Usable, Built), Template. Registered annotate/mod.rs:32. Also registered on 107 other space branches (pairs.tsv). Not merged.
- Label fields: crates/curva-document/src/spaces.rs:22-61 (name, area, perimeter, height, level, volume).
- MISSING (searched all 108 Space/SpaceSetContour branches): FromSurfaces (no hits); SpatialElementSet/SpatialElementUnset (no hits); UpdateSpaces (no hits); SpaceSetOutline by that name (no hit; the outline change is SpaceSetContour); Style option and SpaceStyles window (no hits; space.rs:254 uses current_annotation_style, not an option). Elevation / Link to level: not checked.
- check/styles-joined: no Space kind found in its panels (grep for space/Space in panels and document style: only ui add_space hits).

## vaSpaceStyles -> MISSING
- No SpaceStyles registration in any of the 108 Space branches; no Space kind in check/styles-joined (not merged to main).

## vaSpaceSetContour -> ON BRANCH check/space-edit-review (also check/space-edit)
- branch: crates/curva-commands/src/commands/annotate/space_contour.rs:1-6 (closed curve picked becomes the outline of a room; holes kept; refusal if crossing), registered annotate/mod.rs:33. Not merged to main.

## Coordinator pointers verified
- PR #1682 (section line marks, one command) IS on main (211871676).
- PR #1538 (live plans) on main (261384673); not part of this chunk.
- check/section-line-grips, check/section-view-app, check/live-sections-main, check/space-edit-review, check/section-looks, check/group-3-section-lines: none merged into main (merge-base checked).
- check/styles-joined: not merged into main.


# chunk_07 result (read-only; no checkout, no build)

Main head checked: origin/main 206a6ca0f. Working tree is check/parity-redo; all evidence below is from git show/git grep on origin/* refs.
Note: docs/commands/visualarq-tests/parity/*.md (on main) mark many of these "done" and cite C#-style test names (TableTests.cs, TagStyleTests.cs, FurnitureTests.cs, TablesPanel.cs). Those names do not exist in this Rust repo; the parity docs are not evidence of code. Treated as claims only.

Registry (pairs.tsv): SpatialElementSet 0 refs, SpatialElementUnset 0, TagStyles 0, Tables 0, TableStyles 0, UpdateTables 0, UpdateSpaces 0, SpaceStyles 0, SpaceSetOutline 0, Annotation 0, AnnotationStyles 0 (as a registered command). origin/main registers none of: Tag, Space, Table, TableExport.

## vaSpatialElementSet -> SpatialElementSet : MISSING
- Options: any object (line, surface, mesh, block, solid) set to close rooms.
- Searched: pairs.tsv (0 refs); git grep 'SpatialElement|spatial_element|closes? off' on origin/main and ~20 space/table/tag/schedule branches: only IFC (curva-ifc) hits.
- Room finding takes walls and columns only: check/space-edit:crates/curva-document/src/rooms.rs:216 `room_at(walls, columns, point)`; walls via level_walls (rooms.rs:55). No flag for other objects.
- check/element "Element" command (e81ac7bd1, architecture/element.rs) is a block placer, not a room boundary.

## vaSpatialElementUnset -> SpatialElementUnset : MISSING
- Same evidence as above (no registration, no flag).

## vaTag -> Tag : PARTLY
- In main: no (no Tag command; order.rs has only "Tag" name at branch level).
- On check/tags-polish (also tag-main, tags-main-2 same shape): annotate/tag.rs:14-26 Tag recipe, option Field (Type or an object value); objects step (select objects, each gets a tag). document: crates/curva-document/src/tags.rs: TagField, tag_text (:184), tag_origin (:176), line_origin (:168) for several lines, "No object" (:31), refresh on change (:216), room name/area words (:125-151).
- Present: select objects; Field=Type or own value / parameter; follows its object; No object text; multi-line; room name and area.
- Missing options: "Point" (pick the object, then click the tag place) (only objects step, tag.rs:26); Style (tag-main, space-on-tag only have a STYLE constant, unused; no tag style type on any branch); Fixed position; Orientation (horizontal/vertical/along path); frame (rounded, rectangle, hexagon, block); own text per tag separate from style text; Position X/Y/Z typed; Name/description; Grasshopper parameters (parity doc lists as missing too).

## vaTagStyles -> TagStyles : MISSING
- No tag style kind: check/styles-joined crates/curva-architecture/src/style/members.rs:20-27 KINDS = column, beam, wall, slab, door, window only. docs/drafts/styles-review.md (styles-joined) says spaces/stairs/etc. have no style code.
- git grep 'TagStyle|tag_style' on tag and styles branches: no hits. Registry 0 refs.

## vaTable -> Table : PARTLY (best on check/schedules-joined; not in main)
- Main: no table/schedule code (git grep 'schedule' in curva-document/src on origin/main: none).
- check/schedules-joined: annotate/table.rs:166-181 Table recipe options: Totals, Heading, Group, Level, Sort, Order, ThenBy, Filter, ContinueFrom (TableContinue, :476), Number (quantity column), Kind (Doors, Windows, Walls, Slabs, Rooms, Roofs, Materials). Placement: "Table" with corner point (table-main table.rs:120-121 shows "Table 20000,0").
- crates/curva-document/src/schedule.rs (+ schedule/edit.rs, layout.rs, settings.rs): columns shown/hidden (edit.rs:19), widths and alignments by hand (edit.rs:177, layout.rs:70), headings (schedule.rs:59), sort key (:45,:55), totals key (:81), typed cells set_table_cell (edit.rs:79).
- crates/curva-app/src/panels/table_rows.rs:19-133: Properties page of a placed table (cells, kind, heading, totals, group, level). Edit values in the panel: yes (table_rows.rs:48-83).
- Missing options: Style (no table style choice; Table recipe has no Style option); Objects = Dynamic / Picked (grep 'dynamic' in schedule and table files on all table branches: 0); Dynamic on/off on the page; "Only the types of the style can be selected" (n/a if no style). Column list is fixed per Kind (annotate/table.rs:43-52), not chosen per style.

## vaTables -> Tables (the panel) : MISSING
- Registry 0 refs; no panel of all tables on any table branch (panels/: only table_rows.rs and layer_table.rs on schedules-joined; 'Tables' command name absent). Checked branches: schedules-joined, table-daily-review-2, table-grips, schedules-polish, parity-table-daily, tables-main, flat-schedule, legend-on-tables, roof-schedule, schedules-openings, schedules-walls.
- Missing: list of tables (name, style, dynamic), New, Remove, Put in model, Export, Styles buttons; filters by level/style/layer; click row to highlight; double-click zoom; sort by clicking headers in the panel (the Table option Sort exists, not the panel).
- The placed-table Properties page is the nearest thing (see vaTable).

## vaTableStyles -> TableStyles : MISSING
- No table style type or command on any branch (git grep 'TableStyle' hits only DXF test files). Table recipe has no Style option. Registry 0 refs.

## vaTableExport -> TableExport : PARTLY (check/schedules-joined; not in main)
- crates/curva-commands/src/commands/files/table_export.rs:1-27 (also files/mod.rs:20 listed "TableExport"): CSV file; choices Separator (Comma, Semicolon, Tab), Decimal (Point, Comma), Units (WithUnits, NumbersOnly), each remembered for the session.
- Present: CSV, decimal point or comma, units shown or not.
- Missing: XML (reference row says "CSV or XML"); Excel file (behaviour/18-tables.md says "an Excel file or a CSV file"); export from the panel (depends on Tables panel, missing).
- Not in main: main has no table export code.

## vaAnnotation -> Annotation : MISSING
- No annotation object type or command. Registry: "Annotation" 0 refs. Annotation branches (check/annotation-daily, -grips, -in-views, plan-pane-annotations, views-annotation) are about Rhino dimension/text annotation, not 2D symbols. Furniture is registered on 21 branches; I did not check it in depth, and it is not the same object.
- parity/19-not-started.md:148 on main marks "Command vaAnnotation: done" with a Curva Lite test name (FurnitureTests) that does not exist here. Treated as a claim only.

## vaAnnotationStyles -> AnnotationStyles : MISSING
- Main has AnnotationStyle, SetCurrentAnnotationStyle, DupAnnotationStyle (crates/curva-commands/src/commands/annotate/mod.rs:81-95) but these are Rhino dimension/text styles (dimstyle alias), not VisualARQ 2D-symbol styles.
- Only other hit: organise/purge.rs:7 constant "AnnotationStyles" (main), a name for purge, not a command.
- Missing: a style for symbols (block or Grasshopper), new/duplicate/delete when unused.

## Cross-checks on the coordinator's pointers (for these commands)
- check/schedules-joined: NOT in origin/main (git merge-base --is-ancestor false). Tables/Table/TableExport live there only.
- check/styles-joined: NOT in main. Its style KINDS have no tag, table, space or annotation kinds.
- check/space-edit (and space-edit-review, space-holes): Space, Table registration; SpaceSetContour (room outline change) exists there. Space holes present; Space "Way" options are Outline, Point, All only (no Surface), so From surface is not there.


# Chunk 08 result (read-only; no edits, builds or checkouts)

Repo: C:\curva-wt\section-line-view. Refs: origin/main and origin/check/* only.

## vaGuide  →  PARTLY

Reference row: origin/main:docs/commands/visualarq-reference.md:87. Options from origin/main:docs/commands/visualarq-tests/behaviour/19-guides.md and 34-more-ways-of-making.md (lines 63-80).

| Option (VisualARQ) | Where | Evidence |
|---|---|---|
| Click start and end, Label | MAIN | crates/curva-commands/src/commands/annotate/guide.rs:16,33-41 (OPTIONS), labels count on :42-56 |
| FromCurves (flat curves, keeps shape, skips non-flat) | MAIN | guide.rs:18,280-292 |
| Grid with rows/columns, LabelU/LabelV, SkipIO | MAIN | guide.rs:17,19-23,176-201 |
| Guides on layer Guides | MAIN | guide.rs:24,109-115 |
| Enabled (objects on it move with it) | BRANCH check/guide-ties-slabs | crates/curva-commands/src/commands/annotate/guide.rs (OptionDef::toggle "Enabled"); crates/curva-document/src/guide_ties.rs; crates/curva-app/src/panels/properties.rs (guide_enabled_property). Not on main. |
| Walls and slabs follow the guide (corners only) | BRANCH check/guide-ties-slabs | guide_ties.rs header (corner_input: wall path, slab boundary). Also check/guide-ties. |
| Columns, beams, stairs, railings, plain Rhino objects follow the guide | BRANCH check/columns-on-guides (columns only, member_guides.rs); beams: check/columns-on-grid (Grid for Beam, 18624cb5c). Stairs, railings, plain Rhino: no evidence found. | |
| Ends are grips; dragging one moves that end | BRANCH check/guide-ties-slabs (crates/curva-app/src/guide_edit.rs), also check/guide-grips (9a8ebe993) | Not on main (no guide_edit.rs on main). |
| Let go from guides (own page in properties) | NOT FOUND anywhere checked. Parity note on guide-ties-slabs (docs/.../parity/01-walls.md:159) says "Let go from guides" is a page of its own, citing GuideTests.WhatWasLetGoStays, but that test file is not on the branch. Main hand test 14.8 (docs/commands/visualarq-tests/hand-tests/2026-12-15-toolbar.md:333) says "broken: 2". Only a Rust-side "delete a guide clears its ties / a manual corner move lets go" exists on guide-ties-slabs (guide_ties.rs header). | |
| Top and bottom elevation (arrows, defaults 4 m above / 1 m below) | NOT FOUND in main or any branch checked. The parity note on guide-ties-slabs claims done, but the code it cites (guide_view.rs, guide_follow.rs) is not on that branch. | |
| Text direction, text place | NOT FOUND (same caveat) | |
| Label shape (none, rounded, rectangle, hexagon) | NOT FOUND (grep "hexagon" on guide code: nothing) | |
| Guide style (GuideStyles) | MISSING, see vaGuideStyles | |
| Show in elevation/section (only guides running straight at viewer) | NOT FOUND in main or branches checked | |
| Snap radius | NOT FOUND | |

Missing (main + branches checked): Let go from guides; top/bottom elevation; text direction; text place; label shape; guide style; show-in-elevation; snap radius. Enabled, wall/slab ties and end grips are on check/guide-ties-slabs (not main).

## vaGuideGrid  →  PARTLY

Main: crates/curva-commands/src/commands/annotate/grid_command.rs (GuideGrid command, registered annotate/mod.rs:48-54), guide_grid.rs (spacing/gaps/letters, SkipIO default on, :11 LETTERS skip I and O), one undo: grid_command.rs:175-179. Angle and base point: grid_command.rs:36 and guide_grid.rs.

| Option | Where |
|---|---|
| Rows and columns as count + spacing, or gaps list | MAIN (grid_command.rs prompts; guide_grid.rs) |
| Labels count on, letters skip I and O | MAIN (guide_grid.rs:11, 81) |
| One undo step | MAIN (grid_command.rs:175-179) |
| Corner-to-corner drawing with a live preview between corners | Differs on main: GuideGrid uses base point + angle, not two corners (by design, the reference row says so). Preview of the corner version is on the Guide command's Grid option (guide.rs:309-313 region), not GuideGrid. |
| FirstColumn/LabelU and FirstRow/LabelV on the grid command | MAIN, but only on the Guide command's Grid option (guide.rs:19-20, 368-378). GuideGrid itself has options: &[] (annotate/mod.rs:48-54). |
| Options available at both corners | Not on main (VA note 34 says ours has them at the first corner only) |
| Guides run 1 m past the grid at both ends | NOT FOUND on main (guide_grid.rs spans exactly rows/columns) |
| Grid style (Style option at corners) | Claimed by parity note on guide-ties-slabs; not verified (no code found for it) |

Missing: corner-based placement with options at both corners; first-label options on GuideGrid itself (they exist on Guide > Grid); 1 m overrun past the grid; per-grid style.

## vaGuideStyles  →  MISSING

Searched: `git log --all -S'GuideStyles' -- crates` (no hits); `git grep GuideStyles origin/main -- crates` (none; only the reference row origin/main:docs/commands/visualarq-reference.md:87 names it). styles-joined (origin/check/styles-joined) has no guide kind in crates/curva-app/src/style_panel or annotate/styles.rs. The parity note on check/guide-ties-slabs (docs/commands/visualarq-tests/parity/18-guides.md, "Command for guide styles: done") cites a test `ThePanelTheWindowOfStylesAndThePreviewLookRight` that is not in the branch's code; treat as unverified.

## vaOpeningElevation  →  PARTLY (all but the missing options are on check/elevation-fixes)

Not on main: no OpeningElevation in crates on origin/main (git grep). Registered on check/elevation-fixes (crates/curva-commands/src/commands/mod.rs:601, annotate/mod.rs:57, order.rs:422) and same on check/elevation-review, check/elevation-prompts, check/opening-elevation-2. Main code: crates/curva-commands/src/commands/annotate/opening_elevation.rs (on check/elevation-fixes).

| Option (behaviour/20-opening-elevations.md) | Where |
|---|---|
| Select doors and windows, others left out | check/elevation-fixes: opening_elevation.rs header (lines 1-3) |
| Start point and end point, row of drawings | check/elevation-fixes: opening_elevation.rs:107-166 |
| Identical openings share one drawing with count | check/elevation-fixes: opening_elevation.rs:469 test identical_openings_share_one_drawing_that_says_how_many |
| Tag under each drawing; tag written in plan | check/elevation-fixes: opening_elevation.rs:186-206 (TAG_KEY, plan text) |
| Width and height dimensioned | check/elevation-fixes: opening_elevation.rs header line 9-10 |
| Drawings follow their openings | check/elevation-fixes: curva-document/src/lib.rs (refresh_opening_drawings) and opening_drawing.rs (on the same branch family) |
| Layer Documentation | NOT FOUND on main or the branch (grep '"Documentation"' empty) |
| Control point at bottom middle of each drawing | NOT FOUND (no grips in opening_drawing.rs / opening_elevation.rs) |
| OpeningElevationStyles (style window: line colours, widths, text height) | MISSING, see below |
| UpdateDrawings command | Not registered; drawings refresh automatically on the branch (behaviour note says "(to confirm)") |

Missing: OpeningElevationStyles; control point at bottom middle; Documentation layer for the drawings and tags. Note: origin/main:docs/commands/visualarq-tests/parity/19-not-started.md says these are "done", but main has no code for them.

## vaOpeningElevationStyles  →  MISSING

`git log --all -S'OpeningElevationStyles' -- crates`: no hits. Not registered on any branch checked (elevation-fixes uses the document's current annotation style, opening_elevation.rs:170). The main parity note says "done" (docs/.../parity/19-not-started.md:33, toolbar.json), but no code found.

## vaSelAll  →  ON BRANCH check/small-tools-main

Main's SelAll (crates/curva-commands/src/commands/select/sel_all.rs) is Rhino's select-all of everything selectable, not architecture-only. On check/small-tools-main: crates/curva-commands/src/commands/select/sel_objects.rs, table at the foot of the file: `SelArchitecture: EVERY` ("selects every object of Curva's own kinds, which is every OPO object; plain geometry is left out. It was SelCurvaLite"). Commit 75ad09ccb. Also check/small-tools (commit 3a2a4385c, SelCurvaLite) has an older form.
Caveat: whether tags, tables, guides and section lines are included is "to confirm" in origin/main:docs/commands/visualarq-tests/behaviour/41-small-commands.md:82; not checked in code. The name is SelArchitecture on the branch.

## vaSelAnnotation  →  MISSING

No select-annotations command on main or any branch (pickaxe `SelAnnotation` only hits docs and log messages). Main has Rhino-style kinds SelText, SelDim, SelLeader, SelHatch, SelDot (select/sel_kinds.rs:~100-130, Shape::Annotation variants), which are not the VisualARQ 2D annotation symbols. VisualARQ annotation (2D blocks/Grasshopper symbols) has no object on main; grep for annotation block/symbol in curva-document and annotate found nothing; check/annotation-daily, check/annotation-grips, check/annotation-in-views had no hit.

## vaSelBeam  →  DONE IN MAIN (the selection; beams are not on main)

Main: crates/curva-commands/src/commands/select/mod.rs:123 (recipe SelBeam), sel_kinds.rs:76 ("SelBeam", Kind::Class("IfcBeam")), sel_kinds.rs:187-190. Caveat: origin/main has no Beam command (only the IfcBeam asset template under crates/curva-architecture/assets/IfcBeam). Beam commands are on branches, e.g. check/columns-on-grid (crates/curva-commands/src/commands/mod.rs:358 "Beam"), check/beams-* branches. So the selection works on main only once a beam object exists.

## vaSelColumn  →  DONE IN MAIN (the selection; columns are not on main)

Same as SelBeam: select/mod.rs:124, sel_kinds.rs:77 (IfcColumn), 189-190. No Column command on main; Column is on branches (check/columns-on-grid mod.rs:357; check/columns-2, check/column-* etc.).

## vaSelCurtainWall  →  ON BRANCH check/curtain-tools

Registered as `SelCurtainWalls` (plural; VisualARQ name vaSelCurtainWall): check/curtain-tools crates/curva-commands/src/commands/select/mod.rs:137-141, sel_curtain_walls.rs (69 lines; "adds every curtain wall to the selection, as SelRailings does"), order.rs:191, about lines 6ac390c2f. Commit f0da28581 (2026-12-23). Not on main (no SelCurtain* on main). Registered and file present; not checked in depth (no test run, no build).


# chunk_09: select-by-kind commands (read-only research)

Registry used: scratchpad/pairs.tsv and allpairs.tsv (note: the registry does NOT catch names built by the
kind_selections! macro, so git history searches were used too: `git log --all -G'Name' -- crates`).
Option list source: docs/commands/visualarq-tests/behaviour/41-small-commands.md:14-105 and 24-small-tools.md:10.
Rules common to all select-by-kind commands (41-small-commands.md:30-40): adds to current selection; hidden,
locked and in-block objects not selected; nothing-of-kind message; button on Select toolbar; menu line; typed.

Options per command: (a) select every object of that kind, (b) skip hidden/locked/in-block, (c) add to existing
selection, (d) message when none, (e) toolbar button + menu line.

## vaSelDoor -> SelDoors
- (a) all doors: branch check/small-tools, crates/curva-commands/src/commands/select/sel_objects.rs (DOORS table, `SelDoors: DOORS`), commit e97789fb8. Written, not run (commit msg).
- (b) skip hidden/locked/blocks: selectable_where, check/small-tools select/support.rs:57-67 (uses doc.selectable()). Block exclusion not separately checked.
- (c) add to selection: adding() in sel_objects.rs make().
- (d) message: not checked.
- (e) button/menu: not on main (select/mod.rs TAB list lacks it); not checked on the branch.
- Also SelDoor (singular, architecture doors) registered on check/select-by-type (a45f8a041); separate name.
- STATUS: ON BRANCH check/small-tools

## vaSelElement -> SelElements
- No SelElements in main or any history (git log --all -G: none).
- Element command exists only on origin/furniture-1 (crates/curva-commands/src/commands/architecture/mod.rs:34).
- Parity claim origin/main docs/commands/visualarq-tests/parity/19-not-started.md:132 ("done", test FurnitureTests...) is NOT backed by code: no such test name in any history.
- STATUS: MISSING (selection). Element object/command only on origin/furniture-1.

## vaSelFurniture -> SelFurniture
- No SelFurniture anywhere in history. Furniture command only on origin/furniture-1 (architecture/mod.rs:35, furniture.rs:23). Commit 02668f7d3 ("Furniture and Element: the commands on main") is NOT an ancestor of origin/main.
- Parity claim 19-not-started.md:118 "done" unsupported by code.
- STATUS: MISSING.

## vaSelGuide -> SelGuides
- Guide itself is on main (crates/curva-commands/src/commands/annotate/guide.rs; GuideGrid grid_command.rs; PR #1478, #1555 in log).
- No SelGuides / guide-select in main or history. Parity claim 18-guides.md:166 ("done", SelectionTests.SelGuidesSelectsOnlyGuides) unsupported: no such test in history.
- STATUS: MISSING (guides exist on main, selection by kind does not).

## vaSelOpeningElevation -> SelOpeningElevations
- OpeningElevation command is NOT on main (git grep: no hits). Commands exist on branches (e.g. origin/check/elevation-review, elevation-prompts, elevation-fixes; commit 2b0019a6e "Add OpeningElevation").
- No SelOpeningElevations in any history. Parity claim 19-not-started.md:64 and 19-not-started.md:... unsupported.
- STATUS: MISSING for the selection (the drawing command is on branches only).

## vaSelPlanView -> SelPlanViews
- Plan views on main are "Live plans behind a setting" (commit 261384673, PR #1538): a setting, not a selectable object kind. No plan-view object or select in history.
- Parity claim 19-not-started.md:244 ("SelPlanDrawingsSelectsOnlyPlanDrawings") unsupported: no such test in any history.
- STATUS: MISSING.

## vaSelRailing -> SelRailings
- SelRailings on branch check/railings-main: crates/curva-commands/src/commands/select/mod.rs:138, sel_railings.rs; railing object at crates/curva-architecture/src/railings.rs (lib.rs:23). Commit f42206568 (also on check/controls-railing). Commit msg says "Tested with a wall and a railing" (not run by me).
- Railing module not on main.
- Button/menu not checked on the branch.
- STATUS: ON BRANCH check/railings-main (also check/controls-railing)

## vaSelRoof -> SelRoofs
- SelRoofs on branch check/roofs-parity: crates/curva-commands/src/commands/mod.rs:558 and order.rs:165; commit bf4944b85 "Select roofs ... (written, not run)". Roof object ROOF_TYPE is on that branch (crates/curva-app/src/panels/opo_properties.rs:165).
- No roof object or SelRoofs on main (main registry has no Roof command; parity 14-roofs.md:201 says "missing"; 19-not-started.md:242 "waits on OPO").
- STATUS: ON BRANCH check/roofs-parity (not on main; written, not run)

## vaSelSection -> SelSectionLines
- Section line on main: SectionLine command (crates/curva-commands/src/commands/mod.rs:378), PR #1682 (commit 211871676), and section-line properties panel (crates/curva-app/src/panels/properties/annotations.rs:61).
- No SelSectionLines in main or any history. Parity claim 06-sections-and-drawings.md:102 ("done", SectionJogTests.SameStyleSelectsTheSectionLinesOfThatStyleOnly) unsupported: no such test name in history.
- STATUS: MISSING (selection of section lines by kind).

## vaSelSectionView -> SelSectionViews
- No section-view object kind or select anywhere in history. Commit 78a3bf8cf (on a non-main branch) says "section views stay open until confirmed on main".
- Parity claim 19-not-started.md:244 ("SelSectionDrawingsSelectsOnlySectionDrawings") unsupported.
- STATUS: MISSING.

## Discrepancy to flag
origin/main docs claim "done" with test names that exist in no commit in history:
SelectionTests.*, FurnitureTests.TheSelectCommandsOfFurnitureElementsAndAnnotationsTakeOnlyTheirOwnKind,
SelDoorsSelectsOnlyDoors (02-doors.md:196), SelGuidesSelectsOnlyGuides (18-guides.md:166),
SelPlanDrawingsSelectsOnlyPlanDrawings, SelSectionDrawingsSelectsOnlySectionDrawings, SelOpeningElevationsSelects... .
Treat those parity "done" rows as unverified.


# Chunk 10 result (read-only; origin/main = 206a6ca0f)

vaSelSlab | DONE IN MAIN | crates/curva-commands/src/commands/select/sel_kinds.rs:77 (`("SelSlab", Kind::Class("IfcSlab"))`), registered select/mod.rs:122. Notes (behaviour/41-small-commands.md:52): no options. Takes only non-hidden/locked objects (support.rs selectable_where). Not run.

vaSelSpace | MISSING | Searched: no SelSpace/SelectSpace name on main or any branch (pairs.tsv); no space object type in main (curva-architecture type constants are only IfcWall, IfcSlab, door-single-swing, window-casement, IfcCurtainWall). "Space" occurs in 108 branch names (e.g. check/area-plan) but no space type or selection command found there. Missing: select all spaces.

vaSelStair | ON BRANCH check/select-by-type | crates/curva-commands/src/commands/select/sel_kinds.rs:79 (`("SelStair", Kind::Class("stair-flight"))`), select/mod.rs:126. Stair objects: check/ifc-stairs crates/curva-architecture/src/ifc.rs:805 (`stair-flight`). Neither on main. Registered and by class only; not checked in depth.

vaSelTable | MISSING | No SelTable/SelectTable on main or branches. Tables exist only on check/schedules-joined (not in main; the main "schedule" hit is a doc comment in commands/documentation/mod.rs:1). No select-by-kind found there.

vaSelTag | MISSING | No SelTag/SelectTag on main or branches (pairs.tsv has "Tag" on 61 branches, no selection command). Main's documentation/mod.rs lists only SectionDraw.

vaSelWall | PARTLY | main: crates/curva-commands/src/commands/select/sel_kinds.rs:74 (`("SelWall", Kind::Class("IfcWall"))`) = all walls. Also plural SelWalls on check/small-tools:crates/curva-commands/src/commands/select/sel_objects.rs:73-74.
  Missing options (notes behaviour/41-small-commands.md:82-93): ConnectedWalls (walls that join the picked walls), ContainedDoors, ContainedWindows; the no-pick prompt path. Searched main and ~360 select/opening/wall/curtain-related branches for ConnectedWalls|ContainedDoors|ContainedWindows: nothing. check/small-tools commit e97789fb8 says these are "not in this change".

vaSelWindow | ON BRANCH check/small-tools | crates/curva-commands/src/commands/select/sel_objects.rs:77-78 (`SelWindows: WINDOWS`, selects every window). No options in notes. Caution: main's SelWindow (commands/select/sel_window.rs:27) is Rhino's box selection, not VisualARQ's kind selection. Also check/select-by-type sel_kinds.rs:80 has SelWindowObject (window-casement); not checked in depth.

vaSelSameStyle | PARTLY | check/styles-daily:crates/curva-commands/src/commands/select/sel_same_walls.rs:40-45 (`SelectSameWalls`: walls with the same layers by material, thickness and order, which the code says stands in until walls have styles). Not on main. Missing: the command name SelSameStyle; same-style selection for any kind other than walls (slabs, beams, columns, doors, windows, etc.); a real style match (code compares layers, not a style object). Also the picked object stays selected (not verified).

vaSelSameType | ON BRANCH check/small-tools | crates/curva-commands/src/commands/select/sel_objects.rs:88-125 (`kind_of`, `SelSameKind`: asks for one object, adds every other selectable object of its kind; OPO type, or shape kind for plain geometry). Registered select/mod.rs:47, order.rs:164. Not on main (main has no same-kind command). Notes say "one object, then more until Enter" for the picking loop; the recipe uses one pick only (StepDef.one()), so the repeat-until-Enter behaviour is not seen in the code. Not run.

vaExportToDWG | PARTLY | main: crates/curva-app/src/panels/print.rs:250-265 (ticked layouts to PrintTo::Sheets, save dialog filter dxf/dwg, print.rs:279-282); crates/curva-app/src/printing.rs:115-133 (write_sheets_file: one DXF/DWG file holding all ticked sheets, with the remembered DWG version); crates/curva-commands/src/commands/files/import_export.rs:188 (DWG year question), :230-238 (every layout when no layout is open; error.export_svg_no_layouts when none). Commit 0ac7b5995 (#1603) is on main.
  Missing options: (1) one file per layout written into a chosen folder, named by the layout (main writes one file for all ticked layouts, printing.rs:122-133); (2) one question for all files that already exist (no code found in crates/curva-app/src/sheet_export.rs or crates/curva-formats/src/lib.rs); (3) the command name ExportToDWG and its Tools-tab button and menu line: not registered anywhere (pairs.tsv, main, branches), and no toolbar.json on main. docs/commands/visualarq-tests/parity/19-not-started.md:222 marks it "done", but no code for it was found, so that row is not supported by the code I read. (4) Esc stops a long export keeping finished files: not checked.


# chunk_11 result: vaClashes, vaClashTests, vaHelp, vaAbout, vaLicense

## vaClashes / vaClashTests — PARTLY (on branch check/clash, not main)
VisualARQ options (docs/commands/visualarq-tests/behaviour/40-clashes.md):
- Hard clash (overlap volume): ON check/clash. Evidence: check/clash:crates/curva-commands/src/commands/select/clash.rs:242 `clashes()` (shared volume, biggest first), :124 `MIN_VOLUME_MM3 = 1000` (fixed, not a user setting). Command name registered `Clash` at check/clash:crates/curva-commands/src/commands/order.rs:53 (plus ClashNext/ClashPrevious :54-55). Not in origin/main (no Clash in pairs.tsv for main).
- Two sets, set A / set B (pick, Enter = all / rest of model): ON check/clash. clash.rs:265 `clashes_between`; steps at clash.rs ~line 365-372 (`prompt.clash.first`, `prompt.clash.second`). Commit d7ec79b61.
- Each pair once, biggest overlap first; message lists pairs; first pair selected: ON check/clash (commits 76b7fcbe2, d7ec79b61).
- Step through pairs, select + zoom to each, wrap: ON check/clash (ClashNext/ClashPrevious, clash.rs:91-115; commit a6297fc7d). Partly stands in for a clicking row.
- Soft clash / clearance (distance threshold): MISSING. Only a fixed 1 mm box tolerance (clash.rs:243 `1.0 / unit_mm`) and wall-joint rule; no clearance setting found on check/clash or check/clash-tests.
- Hard/soft switches, tolerance and clearance values per test: MISSING (tolerance is fixed, not per test).
- Multiple named clash tests, New / Delete / Rename, description: MISSING.
- ClashTests dialog (General, Selection A, Selection B tabs): MISSING.
- Selection by All objects / Manual selection with Clear selection per set: PARTLY — Enter = all for set A and rest-of-model for set B exists; no clear-selection step or per-set picking UI beyond the prompt. (Not checked in depth.)
- Filters by type / layer / level per set (Add/Edit Filters): MISSING (grep for layer/level filtering in clash.rs found only wall layer thickness, clash.rs ~line 303-311).
- Clashes panel: tests list with Play/Pause, live re-check as model changes, Remove, Edit, Export test: MISSING (no panel found; grep for panel/play/pause in clash code returned nothing).
- Incident list with Type / Volume-distance / Set A / Set B columns, column sort: MISSING as a list (result is a text message, clash.rs ~ line 76 `done.clash`).
- Click row / double-click zoom / Esc clears colours / right-click menu (Select, Zoom, Show issue, Zoom to A/B): MISSING.
- Red overlap display in view: MISSING (not checked).
- Export CSV / XML: MISSING (no csv/xml in clash code on check/clash or check/clash-tests).
- Save of tests with the file: MISSING (no tests stored).
- Branch check/clash-tests: same command set (`Clash`, ClashNext, ClashPrevious) with clash.rs differing by 47+/18- lines from check/clash; the extra lines were not checked in depth; no clearance, panel, filter or export found there either.
- PR #1712 (coordinator pointer): not found in origin/main log nor `git log --all` (grep '1712' empty). Clash work is on check/clash and check/clash-tests branches.

## vaHelp — DONE IN MAIN (as a menu item, not a typed command)
- Help > Curva Documentation opens https://curva3d.com/docs/: origin/main:crates/curva-app/src/menus.rs:151-160 (`help_menu`); string origin/main:crates/curva-commands/locales/en.txt:823.
- No command named Help in main (grep found none).

## vaAbout — DONE IN MAIN (as Help > About Curva opening Settings > About)
- origin/main:crates/curva-app/src/menus.rs:157-159 (opens SettingsTab::About).
- Settings > About shows the version (`Curva {CARGO_PKG_VERSION}`), licence text, credits: origin/main:crates/curva-app/src/settings.rs:368-374; licence string origin/main:crates/curva-commands/locales/en.txt:869.
- No command named About in main; the separate window is not the VisualARQ dialog. Parity note says the window itself is "not tested" (docs/commands/visualarq-tests/parity/19-not-started.md:259).

## vaLicense — LEFT OUT
- origin/main docs/commands/visualarq-reference.md:110: "vaLicense does not [have an equivalent]: Curva Lite is free." Curva's licence text is in About (see vaAbout) but no licence command was planned.


