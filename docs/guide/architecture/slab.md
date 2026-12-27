# Slab

A slab is a flat plate, such as a floor. You draw its outline by clicking its corners, or by picking closed polylines.

## Start

Press **Slab** on the **Architecture** tab, or type **Slab** at the command line.

## Prompts, in order, for corners

1. **First corner of the slab**: click the first corner.
2. **Next corner. Press Enter when done**: click each following corner. Press Enter to close the outline.

After one outline is closed, the command asks for the next one. Press Enter with no corners to end the command.

## Prompts, in order, for curves

Type **Curves**, then:

1. **Pick closed polylines; one inside another is a hole**: pick each closed polyline. A polyline inside another one is a hole in the slab.

The outline must be flat, and its sides straight.

Each slab is drawn on the current level, at that level's height. When it is made, the message is **Made a slab.**

## Options and defaults

- **Offset**: 0. Moves the slab up or down from the height it is drawn at.
- **Reference**: **Top**. The face that sits at that height. The other choices are **CoreTop** and **Bottom**.
- **Curves**: changes to picking closed polylines, as above.
- **Undo**: removes the last corner.

## Change it afterwards

- **Corners**: when a slab is selected, drag one of its corners. The walls under it stay where they are.
- **Properties**: the slab's settings.

## Not done yet

- Curved sides. The outline must be straight-sided. A polyline with a curve is refused with the message **Pick closed flat polylines: a slab's outline and holes are straight-sided.**
