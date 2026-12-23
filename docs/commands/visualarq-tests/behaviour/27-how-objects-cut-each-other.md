# How objects cut each other

From VisualARQ's public help, read on 15 December 2026, and tried in VisualARQ 3.2 that day, in 3D. Where the two differ,
the page follows what was tried. Points marked **(to confirm)** are our reading.

Where two objects share space, one keeps it and the other loses it. This happens by itself, with no command. It replaces
"the first version leaves both whole" in description 09.

## Three rules

1. **Core goes before normal.** Layers of walls, slabs and roofs are core (what carries) or normal (our "finish"). A core
   layer keeps its space against a normal layer. Walls and roofs are the exception: they never cut each other.
2. **Between two layers of the same kind**, the table below decides. Sometimes nobody gives way, and both stay whole.
3. **The same look, no line.** Where two parts that touch look the same where they are cut, the line between them is left
   out, whatever kind they are.

## Who keeps the shared space

| First | Second | Who keeps it |
|---|---|---|
| Wall | Wall | The wall joints decide: descriptions 01, 03 and 26 |
| Slab | Slab | Core before normal, also when the core was made later. Same kind: the slab made first. Slabs made in one go from curves inside each other all stay whole. **Tried** |
| Wall | Slab | 1. Core against core: the wall. 2. The core of the slab, against normal layers of the wall. 3. The core of the wall, against normal layers of the slab. 4. Normal against normal: nobody, both stay whole. **Tried** |
| Wall | Roof | Nobody: both stay whole, with every mix of core and normal. **Tried** about six times |
| Slab | Roof | Normal against normal: the roof. **Tried.** Core before normal, and core against core: the roof **(to confirm)** |
| Roof | Roof | They are cut where they meet when close enough. As two slabs: the roof made first **(to confirm)** |
| Stair | Wall, slab | Nobody: both stay whole, also when the stair has a slab. **Tried** once each with a normal and a core layer of both |
| Stair | Roof | The same **(to confirm)** |
| Column | Wall | The column, against every layer, core too. **Tried** |
| Column | Slab, beam, stair, curtain wall | Nobody: both stay whole. **Tried** |
| Column | Roof | The same **(to confirm)** |
| Beam | Wall, slab | Nobody: both stay whole. **Tried.** Only the lines where they touch go |
| Beam | Roof | The same **(to confirm)** |
| Beam | Beam | Their own joints at the ends (description 10) |
| Curtain wall | Curtain wall | Their frames meet at the corner (description 15) |
| Curtain wall | Wall, slab, beam, column | Nobody: both stay whole. **Tried** |
| Curtain wall | Stair, roof | The same **(to confirm)** |

**Tried** means tried in VisualARQ 3.2.

An example: a wall with a brick core and plaster on both sides goes down through a slab with a concrete core and a screed.
The brick runs through concrete and screed. The concrete runs through the plaster and stops at the brick. Plaster and
screed both stay whole, so they share a little space.

More about single cases:

- The help says that stairs, and roofs against walls, do cut each other. VisualARQ 3.2 does not do it, so neither do we.
- `SlabSubtractStair` makes the hole for a stair (description 12).
- In VisualARQ 3.2 a style that changes between core and normal does not redo all cuts of objects that are there, as tried. Ours
  always does, which is our choice.
- The help says that "Load bearing" of a beam plays a part in how it meets other objects, without saying how
  **(to confirm)**.
- Openings, doors and windows cut their wall after all of this. A slab does not fill a door again.

## Lines that disappear

Two parts look the same when the hatch of their section styles is equal in pattern, scale and turn. Each was changed once in a
plan drawing of VisualARQ 3.2: with another scale or turn the line came back, with another colour it stayed away. Where the
hatch comes from does not matter: parts on different layers with the same hatch count as equal, and so do two parts without
any hatch. Until section styles exist, the same material counts as the same look.

| Between | Line left out when they look the same |
|---|---|
| Cores of two walls that meet | Yes. **Tried** at a corner and a T |
| A core of one wall and a finish layer of another | No, the line stays. **Tried** once at a corner |
| Two layers of the same wall | No, the line stays, also with the same hatch. **Tried** once |
| Wall layer and slab | Yes. **Tried** once in a section, with the core |
| Slab layer and stair slab | Yes, says the help. Both stay whole there, so whether the line goes too **(to confirm)** |
| Wall layer and stair slab | Not in the help **(to confirm)** |
| Beam and wall, slab or roof, touching each other | Yes, says the help |
| Column and wall | Yes, with the core and with the finish layers. **Tried** once in a plan |

- The line goes in plan and section drawings, and the fill runs on without a break. In a floor plan with its cut on, VisualARQ 3.2
  left it out in the display mode Technical, but not in Wireframe and Shaded, as tried. Ours leaves it out in all of them, which
  is our choice.
- In 3D the line also goes **(to confirm)**.
- Parts that look different always keep the line.

## Settings

- The kind of each layer, core or normal, is in the style of walls, slabs and roofs.
- Nothing else has to be switched on, and no object has a switch to leave it out **(to confirm)**. `AddInterferences`
  (description 22) lets one object cut another that these rules leave whole.

## Behaviour

- It works only where both objects really are, also in height.
- Moving, changing or deleting one object brings back what the other had lost. One undo takes back both.
- "Made first" stays as it was after saving, moving and editing. A copy counts as newer than its original
  **(to confirm)**.
- An object on a layer that is off still cuts, as walls and doors do.
- Both objects keep their own settings. Only the shape changes: thickness, height and boundary show what was typed.
- Volume and area show what is left after the cut **(to confirm)**.
- A layer can lose all of itself this way. An object that would lose everything stays in the model, shown by its outline
  **(to confirm)**.
- `Explode` gives the shapes as they are, cut.
- Changing one object in a model with 100 walls and 10 slabs stays under 0.05 seconds, as for walls.

OPO's decision 0028 makes one solid of a wall and draws its layers where it is cut. Cutting layer by layer fits that:
the one solid gets steps where its layers end at different places. Opo issue 68 asks
OPO to work this out, and Curva Lite waits for it. Stairs, and roofs against walls, need nothing from OPO, as they stay whole.
Where two normal layers both stay whole, the two solids overlap, as in VisualARQ. That is decided.

## Later

Columns and beams with core and normal parts.

## Covers

- `01-walls.md`: "Columns, beams, slabs, roofs, stairs"; "Each layer" (core or normal).
- `07-slabs.md`: "Other slabs"; "Walls"; "Roofs, stairs and beams"; "Each layer" (type).
- `09-columns.md`: "With other objects" (a column cuts a wall in 3D too).
- `10-beams.md`: "With other objects" (the line where a beam touches).
- `11-stairs.md`: "With other objects" (a stair leaves the others whole).
- `14-roofs.md`: "With other objects" (roofs that meet; roofs and slabs).

## Curva today

Status on 23 December 2026. Each row is one of: **same as Curva today** (Curva already does this, and the test named
holds it), **can be built now**, or **waits for the object library** (needs objects or layers Curva does not make yet).
Curva's walls have a reference line at their core, not core and normal layers, so every rule that depends on layers is
in the last group. Tests for the first group are written and not run.

### Same as Curva today

| Row | Curva today | Test |
|---|---|---|
| Wall and slab that share space, both normal | Neither is cut: both stay whole | `a_wall_and_a_slab_sharing_space_both_stay_whole` (builder_tests) |
| Slab only above the wall | Does not touch it: the wall keeps its height and volume | `a_slab_above_the_wall_leaves_it_whole` (builder_tests) |
| Door or window cuts its wall | The wall has its opening: volume less the door's | `a_wall_with_a_door_has_its_hand_computed_volume_at_5_m_and_50_m` (existing) |
| Wall and wall | Their joints decide (notes 01, 03, 26) | `walls_drawn_apart_join_at_their_corner_and_let_go_when_moved_away` (existing) |
| Deleting the slab brings nothing back to the wall | Nothing was cut, so nothing returns | covered by the first test above |

### Can be built now

| Row | Why it can be built now |
|---|---|
| Lines that disappear in plan and section, with the material counted as the look | Section styles do not exist, so the note's own rule (the same material is the same look) is the one to build |
| Changing one object in a 100-wall, 10-slab model under 0.05 s | A measurement, not a cut: run once the cut rules exist |

### Waits for the object library

| Row | Waits for |
|---|---|
| Core goes before normal, with core and normal layers for walls, slabs and roofs | Layers in walls and slabs; OPO decision 0028 and issue 68 for one wall solid with steps where its layers end |
| Slab against slab, and the core of a slab against the normal layers of a wall | Layers in slabs and walls |
| Roof rows (wall with roof, slab with roof, roof with roof) | Roof objects |
| Stair rows, and `SlabSubtractStair` | Stair objects |
| Column rows (with a wall, slab, beam, stair, curtain wall, roof) | Column objects |
| Beam rows, including "Load bearing" | Beam objects |
| Curtain wall rows | Curtain wall objects |
| Lines: a slab layer and a stair slab, a wall layer and a stair slab, a beam touching a wall, slab or roof, a column and a wall | The objects above, and section styles for the hatch |
| `AddInterferences` lets one object cut another | The cut itself, which waits for the layers |
| `Explode` gives the cut shapes; an object that would lose everything stays as an outline; made-first order after saving | The cut itself |
