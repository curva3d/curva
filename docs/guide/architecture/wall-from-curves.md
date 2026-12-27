# Walls from curves

This makes a wall along each line or polyline you pick.

## Start

Press **WallFromCurves** on the **Architecture** tab, or type **WallFromCurves** at the command line.

## Prompts, in order

1. **Select lines and polylines for walls**: pick the lines and polylines, then press Enter.
2. **Change option or press Enter to accept**: change an option if you want, then press Enter to make the walls.

A closed polyline makes walls that join all the way round.

## Options and defaults

- **Height**: 3000 mm. How tall the wall is, measured up from its base, which is the current level's height raised or lowered by **BaseOffset**.
- **Alignment**: **Centre**. The same choices as **Wall**.
- **Flip**: off.
- **Type**: **Default**.
- **DeleteInput**: off. When on, the lines and polylines you picked are removed.
- **Offset**: 0.
- **BaseOffset**: 0.
- **ToLevelAbove**: on, when there is a level above.

## Change it afterwards

Change each wall the way you change a wall.

## Not done yet

- Curved lines and polylines. Only straight lines and polylines make walls. A curve that cannot be used is left out without a message. If none can be used, the message is **Curved lines can't be made into walls yet.**
