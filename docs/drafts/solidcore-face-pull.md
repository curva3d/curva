# Draft for solidcore: pulling a face with its neighbours following

Status: draft, not filed. For the solidcore maintainers, from Curva's gumball work.

## What Curva does today

When a gumball drag moves picked faces of a solid, Curva moves only the corners of those faces:

- `Document::moving_points` (`crates/curva-document/src/part_moves.rs`) collects the corners of the picked faces through `Body::corners_of_faces`.
- `picked_parts_reshaped` then moves those corners and rebuilds the body with `grips_reshaped`.

Neighbouring faces follow only where they share one of the moved corners. Faces that touch the pulled face along an edge whose corners did not move keep their old planes. The result can leave skewed faces, or a body that no longer closes, when the pull is large.

## What is needed from the kernel

A face offset operation on a solid:

1. **Input:** a body, one or more face indices, and a distance `d` along the face normal (for one face, the normal at its centre, from `Body::face_normal_near`).
2. **The pulled face:** its surface moves by `d` along the normal. Its boundary edges move with it.
3. **Neighbouring faces:** each face that shares an edge with a pulled face is extended or trimmed so that it still meets the moved edge. Its own plane stays. A face parallel to the pulled one (a wall's other side) keeps its parallel plane, so thickness stays constant.
4. **Output:** a new body, or an error when the result is invalid: self-intersection, a face collapsing to zero area, or a face pulled through another.
5. **Validity:** `Body::check` must pass on the result.

## Tests to write for it

- A box's top face pulled up by 1: the box is 1 taller, and each side face is extended by 1.
- A box's top face pulled down through its base: an error, not a body.
- Two faces pulled together by the same distance: both move, and the edge between them stays shared.
- A face with curved neighbours: the neighbours trim to the moved edge; the result passes `check`.

## Questions for solidcore

- Does the kernel already extend a face to a moved edge, or only trim? If it can only trim, the first case needs an extend step.
- How are faces with non-planar surfaces offset along the normal at their centre?
- Should a multi-face pull be one operation, or one per face in a fixed order?

## How Curva will call it

Curva passes picks as `(object id, face index)` from `Document::face_selection`. It would call the new operation for the picked faces under Object alignment, with the distance from the gumball's Z handle, and keep the current corner move as the fallback when the operation returns an error.
