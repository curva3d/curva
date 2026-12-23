# Dimensions that follow what they measure

Status: design for the owner's decision. Nothing here is built yet.

## What is there now

- A linear dimension (`crates/curva-document/src/annotation/linear.rs`, `Dimension`) stores its two
  measured points, its line point and its plane as fixed numbers. Nothing ties it to an object.
- `docs/specs/annotation.md` already asks for it: "a dimension that snapped to an object's points
  follows the object when it moves or changes, as in Rhino". The code does not do that yet.
- Objects already point at each other by id, and this design uses the same way:
  - A door or window keeps its wall as `Host.wall` (`crates/curva-document/src/opo.rs`).
  - A loft keeps its curves as `LoftInput::Linked(id)` (`crates/curva-document/src/history.rs`).
  - The `.3dm` export turns an id into a Rhino object id through a table (`export/objects.rs`,
    `object_uuids`), so a host survives a save.
- Copies remap those ids: `copy_memory` (`history.rs`) points a linked input at its copy when the
  copy is made together with the object. A linked curve that was not copied becomes a snapshot of
  its shape, which is right for a loft and wrong for a dimension, which must stay live.
- Finding, not yet checked in the app: `copy_with` (`lib.rs`) does not remap `Host.wall`, so a
  copied door may still be hosted by the original wall. This needs its own fix, not this design.

## The design

**The link.** Each end of a `Dimension` may carry an optional link: the object's id and the part of
it the end sits on. Both ends are `Option`, and a missing link means the end is a fixed point, as now.

```
Link { object: u64, part: Part }
Part:
  WallFace { side: Left | Right | Centre, end: Start | End }   // a wall's face or centre line at an end
  OpeningSide { side: Left | Right }                          // a door's or window's edge
  SlabEdge { index: usize }                                    // an edge of the slab's boundary
  LevelHeight                                                  // a level's elevation
  CurveEnd { end: Start | End }                                // an open curve's end
```

Old files have no links, so they load and draw exactly as now. The field is `#[serde(default,
skip_serializing_if)]`, as `text` already is.

**The points are the fallback and the cache.** Every time the document is refreshed, each linked end
is resolved from its object's current geometry, and the stored point is replaced by the result. So
the stored points are always the last place the dimension was, and every export or old reader sees
the right numbers without knowing about links.

**Updating in the same undo step.** Resolution runs inside `refresh_history`, which the commands that change objects
already call. An undo restores the whole previous state, dimensions
included. So a move, a reshape or a delete is one undo step, and no command has to know about
dimensions.

**Deleting the object.** The next refresh finds no object for the link, drops the link, and keeps
the last stored points. The dimension stays where it was, as a plain dimension.

**A part that cannot be found.** If the object is still there but the part is gone (a wall shorter
than the opening it held, a slab with fewer edges), the link stays and the points stay. It resumes if
the part comes back. Only a deleted object drops the link.

**Copies.** When objects are copied together with their dimension, a link to a copied object points
at its copy, as `copy_memory` does for lofts. A dimension copied without the object it measures
keeps its points and drops the link (recommended; see the choices).

**Blocks.** A dimension inside a block definition may link only to objects in that same definition.
An instance draws the definition's dimension at the instance's place, as it draws everything else
there, and does not follow its own geometry separately. A link to an object outside the definition is
dropped when the dimension goes into the definition, and the user is told that it was dropped.

**Saving and opening.**
- `.curva`: the links are saved by id, as `Host.wall` is.
- `.3dm`: Rhino's linear dimensions do not keep object links, so the export writes a plain
  `LinearDimension` at the resolved points. The link is written as Curva's own user data, with the
  target's Rhino object id from the `object_uuids` table. Main already writes user data
  (`crates/curva-3dm/src/write/mod.rs`). On import the id is mapped back, and a link whose target is
  not in the file is dropped with its points kept. Rhino users see a plain dimension, with no loss.
- `.dxf`: no links; a plain dimension, as now.

**Tests.** A wall moved, reshaped and deleted, each with its dimension and one undo step. A copy with
and without its object. A block definition with an outside link. A `.3dm` round trip that keeps the
link and a `.3dm` where the target is missing. An old file with no links loads unchanged.

## Choices for the owner

1. **A copy made without its object.** Recommended: drop the link, keep the points. The alternative,
   keeping the link to the original, makes the copy move with a wall it was not copied with.
2. **A block with an outside link.** Recommended: drop the link and say so. The alternative is to
   refuse the block edit until the link is removed.
3. **Curva's link in `.3dm`.** Recommended: write it as user data, so Curva reopens its own links.
   The alternative is plain dimensions only, which loses the links on a save.

Recommendation: build the link and the resolution first, for walls and openings, with their tests.
Then copies, blocks and `.3dm`, one push each. Slabs, levels and curve ends come after the first
three parts are in use.
