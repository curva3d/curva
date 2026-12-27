# Door

A door is placed in a wall. Move over a wall and the door follows the pointer along it, already cut into the wall, with its swing showing. A click places it.

## Start

Press **Door** on the **Architecture** tab, or type **Door** at the command line.

## Prompts, in order

1. **Point by a wall, or a distance from its nearer end**: click a point near a wall, or type a distance.

A wall counts as near when the pointer is within one metre of its line. A typed distance is counted from the end of the wall nearer the pointer. A door keeps its whole width inside the wall, so it never sticks out past a wall's end.

If there is no wall near the point, the message is **Pick a wall: there is none near that point.**

When the door is placed, the message is **Placed a door.**

## Options and defaults

- **Width**: 900 mm.
- **Height**: 2100 mm.
- **Hinge**: **Left**. Which side the door hinges on: **Left** or **Right**.
- **Opens**: **In**. **In** opens towards the side of the wall the pointer is on. **Out** opens away from it.
- **Top**: **Flat**. The shape of the head of the opening. The choices come from the door's library.
- **Frame**: **Wrap around**. The door frame. The choices come from the library.
- **Glazing**: **None**. The glass in the leaf. The choices come from the library.

The door's own width and height are the defaults. A door keeps a value only when you set it differently.

## Change it afterwards

- **Flip arrows**: when a door is selected, two arrows show on the view. One flips the hinge side. The other flips the swing. Each click is one undo step.
- **Width**: when a door is selected, its width shows on the view. Click it and type a new width.
- **Distances**: the distance to the next opening, or to the wall's end, shows on each side. Click a distance and type a new one.
- **Properties**: the door's hinge and swing sides, and its other settings.
- **Moving**: move the wall and the door goes with it. Move the door and it slides along its wall.

## Not done yet

- Other door types. The code says they wait for a type library.
- **Top**, **Frame** and **Glazing**. A door whose library object does not offer these choices keeps no value for them.
