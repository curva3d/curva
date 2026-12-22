# Railings

Cleared to build after stairs. From VisualARQ's public help, read on 14 December 2026. The starting values and the spread of the
balusters were tried in VisualARQ 3.2 on 15 December. Points marked **(to confirm)** are our reading.

A railing is a guard along a path: posts, one or more rails, and balusters between the posts.

## Making one

Command `Railing`.

1. Click points along the path. The railing shows as you go.
2. Enter finishes.

`FromCurves` makes one railing for each curve you select. The curves must be open.

## Settings

| Setting | Meaning |
|---|---|
| Name, description, tag, style | As for walls |
| Load bearing | Yes or no. Information only. |
| Height | Starts as the style's height. A railing can have its own. |
| Alignment | Left, centre or right of the path, seen along its direction |
| Alignment offset | Moves the railing sideways from the path |
| Elevation, Link to level | As for walls. The elevation is that of the lowest point of the path. |
| Length and volume | Shown, not typed |

## Styles

Command `RailingStyles` opens the same window as `WallStyles`. A style has a height and three kinds of parts.
Each kind can be left out.

| Part | Where it goes | Its settings |
|---|---|---|
| Rail | Along the whole path, at the top, the middle or the bottom, with an offset up or down | Profile, size, turn, side of the path, offset, gap at the ends |
| Post | At both ends and at every corner | Profile, size, turn, side of the path, offset, distance from the ends |
| Baluster | Spread between the posts | Profile, size, turn, side of the path, offset, largest distance, gap to the posts, gap at the top and at the bottom |

- Profiles are those of columns and beams.
- Balusters start from the start, the middle or the end of each stretch, or spread evenly over it. Spread
  evenly, the distance between them is never more than the one set. Tried in VisualARQ 3.2 with a distance of 200 mm and three lengths:
  the balusters stood 193 to 199 mm apart.
- In the first style there, posts stand only at the ends. The gap next to a post is measured from the face of the post.
- For comparison, that style has posts of 50 x 50 mm and balusters of 20 x 20 mm, spread evenly at 200 mm at most, with a gap of 20 mm at
  the top and none at the bottom. Tried once.
- Rails meet in a mitre at corners.

OPO's railing also has panels of glass or mesh and horizontal bars as infill. We offer what OPO offers, and ask
OPO for the parts above that it lacks.

## Editing

- A control point at each point of the path. Dragging one can also raise or lower it, so a railing can slope.
- Moving, rotating, copying, undo, saving and units work as for walls. Layer: Railings.

## In plans, sections and drawings

- A plan shows the rails and posts. They are filled only where the cut height goes through them
  **(to confirm)**.
- Sections and section drawings show what is cut filled, and the rest as seen **(to confirm)**.

## Later

Curved paths, railings that follow a stair by themselves, and parts drawn by the user.
