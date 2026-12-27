# Wall

A wall is made along the points you click. Each straight piece becomes its own wall, and the walls join where they meet at a corner.

## Start

Press **Wall** on the **Architecture** tab, or type **Wall** at the command line.

## Prompts, in order

1. **Start of wall**: click the first point.
2. **Next corner of wall**: click each following corner. Press Enter to end.

The command ends at the second point if **Chain** is off. Each wall is drawn on the current level, at that level's height.

## Options and defaults

- **Height**: 3000 mm. How tall the wall is, measured up from its base. The base is the height of the current level, raised or lowered by **BaseOffset**.
- **Alignment**: **Centre**. Which line of the wall follows your clicks:
  - **Centre**: the middle of the whole wall.
  - **CoreCentre**: the middle of the core, the structural layer.
  - **LeftFace**: the finished face on the left of the direction you draw in.
  - **RightFace**: the finished face on the right of the direction you draw in.
  - **LeftCore**: the core's face on the left.
  - **RightCore**: the core's face on the right.
- **Flip**: off. Turns the wall's layers to the other side of the line you drew.
- **Offset**: 0. Moves the whole wall sideways from the line you drew. A positive number moves it to the left of the direction you draw in.
- **BaseOffset**: 0. Raises or lowers the bottom of the wall.
- **Type**: **Default**. The wall type, with its layers.
- **ToLevelAbove**: on. Shows only when there is a level above the current one. The wall then reaches up to that level.
- **Chain**: on. Keeps the command going, so each click after the first adds another corner.
- **Close**: shows after the third corner. Joins the last corner back to the first.
- **Undo**: removes the last corner.

A closed run of corners joins all round. If the last corner is on the first point, the walls close by themselves.

If the **Offset** is larger than the shortest side, no wall is made: the message says the offset is too large for the shortest side.

Sides shorter than one millimetre are not made.

## Change it afterwards

- **Corners**: when a wall is selected, drag one of its corners. The walls joined there follow it.
- **Length and height**: when a wall is selected, its length and its height show on the view. Click a number and type a new one.
- **Thickness**: not typed on the view. Click the thickness to open **Properties**, and choose the wall's style there.
- **Properties**: the wall's settings, grouped by what they affect.

## Not done yet

- Curved walls. A wall follows only straight pieces.
