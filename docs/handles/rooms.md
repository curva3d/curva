# Rooms: what the branch already has

Checked on `check/spaces-main` at `6161b901`, before any new grip was written.

| Part | Already there | Where |
|---|---|---|
| Label grip | The label is a text object; its origin is a grip (`points_of`, text origin) | `curva-document/src/grips.rs`, `room_spaces::room_point_of` ("grip 1 of the label") |
| Label stays put on refresh | The offset from the outline's centre is stored and kept; a label moved by hand takes its new offset | `spaces.rs`: `LABEL_OFFSET_KEY`, `LABEL_AT_KEY`, `label_offset` |
| Outline | A room's outline is a separate curve, found by id (`OUTLINE_KEY`) | `spaces.rs`, `room_spaces.rs` |
| Corners | The outline curve's control points show as grips when it is picked with PointsOn | `grips.rs` (`points_of`, curves) |
| Hand edit flag | An outline edited by hand stops following the walls (`ROOM_MANUAL_KEY`) | `room_spaces.rs` |
| Area and name on the label | Written in the refresh of spaces | `spaces.rs` |

## Missing

1. **Label stays inside the outline.** Nothing clamps the label's origin to the room. Needs a
   point-in-outline check in the label's move, then the offset is stored from the clamped point.
2. **Edge-middle grips.** A room's edges have no handle; the outline curve shows control points
   only. The slab's corner logic (`slab_edit::move_corner`) works on a slab's own boundary input,
   not a curve, so it can't be reused as it stands.
3. **Corner grips shown from the room.** Corners appear only when the outline curve is picked with
   PointsOn; a room picked as a whole does not show them.

A room found from the walls keeps no corner grips, as asked: its outline is not manual, so its
corners are not offered until it is edited by hand.
