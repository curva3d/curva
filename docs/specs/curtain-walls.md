# Curtain walls

Status: **approved by the coordinator as two steps, 22 December 2026**, with the answers below.
Source: VisualARQ test notes, `docs/commands/visualarq-tests/behaviour/15-curtain-walls.md` (PR #1381).
Objects: OPO's library, `curtain-wall-stick` and its members (`curtain-wall-mullion`,
`curtain-wall-panel`), with unitised, structural-glass and panel variants in the library.

## Where Curva is now

- No curtain wall command. The library's curtain wall objects are not bundled into Curva.

## Step 1: bundle the stick curtain wall (its own pull request)

- Build `curtain-wall-stick`, `curtain-wall-mullion` and `curtain-wall-panel` with `opo generate`, as
  the wall and slab objects are built, and bundle them under `crates/curva-architecture/assets/`
  with their build sources in the README. Curva does not change OPO.
- Tests: each object's check passes with the pinned engine; the default case gives the library's
  expected solids and volumes; nothing else changes.

## Step 2: the `CurtainWall` command, on a drawn line

- Click the start and the end, then Enter, as VisualARQ does. The command asks for the next start
  until Enter.
- Settings: height (from the style, 2700 mm, and can be its own), alignment (left, centre, right;
  starts at centre), alignment offset (starts at 0), elevation and link to level as for walls.
- In plan and section from this step: the cut mullions and the glass lines show, so the wall does not vanish from a plan. The full drawing set (frame, panels, hatches) is later.
- The curtain wall is a straight line in this step. Its length, area (length times height) and
  volume are shown, not typed.

### Styles: the curtain wall kind

- Curtain walls get their own kind in the shared styles (`Kind::CurtainWall`), which hold the
  divisions, member sizes and panel type. Glass and members are not layers, so they are not
  `StyleLayer`s.
- **Needs agreement with "Finish columns, beams and roofs"**: #1392 has a closed `Kind` enum, so
  adding a variant is a change to its storage. Until it is agreed, step 2 is not started.

### Divisions, in both directions

Each direction (along the line, and up the height) takes one of:

- **Fixed spacing**: a cell width (or height). What is left over at the end is a smaller cell, or is
  added to the last one. The grid starts from the start, the middle or the end. VisualARQ 3.2 starts
  with the smaller cell.
- **Fixed count**: a number of columns (or rows), equal.
- **Maximum spacing**: the fewest equal cells that keep each cell at or under the maximum.
- **One cell**: no division in that direction.

### Frame, mullions and panels (step 2 uses the library's defaults)

- Frame: one profile for the top and bottom, another for the sides; may be left out.
- Mullions: one profile for the horizontal ones, another for the vertical ones; may be left out.
- Panels: one material and thickness, or empty; a gap between panels; the panel sits on the inner
  face, the middle or the outer face of the frame.

### Where a curtain wall meets another wall

- A curtain wall meeting a layered wall stops at the wall's face and has an end post. It does not
  mitre into the layers, and the layer rule (`wall_corner.rs`) does not apply to it.
- Two curtain walls that end in one point: their horizontal frames meet in a mitre in VisualARQ.
  OPO has no mitre yet and makes a corner post, so Curva shows the corner post.
- A curtain wall and a wall, slab, beam or column that cross both stay whole.

## Not in steps 1 and 2

Compared with the VisualARQ 3.2 notes, these are left out:

- `FromCurves` (a curtain wall for each straight piece of a curve).
- Curved and leaning curtain walls, and curtain walls from surfaces.
- Another material for one cell, with the cell remembered by its column and row (VisualARQ has no
  such thing; it is our addition in Curva Lite).
- Cells divided again, a style inside a cell, and supports behind the panels.
- Doors placed in a panel: a later step.
- Extending a curtain wall to a slab or roof.
- Control points and arrows for stretching, and the bottom arrow that moves the whole wall.
- Plan and section drawings of the frame, mullions and panels.
- The style window (`CurtainWallStyles`): step 2 uses the library's defaults until it exists.

## Open

- Whether a wall-style cell material is needed at all, or stays a later step (VisualARQ itself does
  not have it).
- OPO's mitre: a request to OPO if it is wanted.
