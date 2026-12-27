# Floor areas (draft)

**What it is for.** A gross floor area per level: the area inside the outer faces of the outer walls, less
shafts and voids, plus a net area as the sum of the rooms where a Space exists. The result is drawn as an
outline with a label (name, use, area) and summed in a table "Areas" by level and by use.

**What room finding already does.** `room_spaces.rs` closes a room from the walls around a point on a level
(`closed_room_outline`, through `room_at`). The outline it returns is the room's interior, bounded by the
walls' faces on the room side, and it follows the walls again when they change. The Space label (`spaces.rs`)
keeps its outline and words as user text and is refreshed in `refresh_history`. So a room's outline and label
already follow the walls. A gross outline does not exist yet: it needs the outer loop of all outer walls on
the level, not one room's interior.

**Plan of the build.**
1. Pure geometry (`floor_area.rs`): the outer, centre and inner outlines of a closed centre loop, offset by
   half the wall thickness, and the areas in square metres in either unit. Tested on 8000 by 6000 centre
   lines, 300 thick: outer 52.29 m², centre 48.00 m², inner 43.89 m².
2. The outer loop of a level's outer walls, traced from the wall centre lines, and the net area from the
   Space rooms on the level.
3. The FloorArea command: Level (Current or All), Measure to (Outer face, Centre line, Inner face), and a typed
   Use per area for areas drawn by hand from a closed curve. It draws the outline and its label.
4. The Areas table: sums by level and by use, with a grand total.

**Open choices.** Shafts and voids are not objects in the model yet, so gross less shafts and voids is the
gross area until they are. Where two outer walls do not meet, the loop closes with a straight line and is
marked open, as a room is.
