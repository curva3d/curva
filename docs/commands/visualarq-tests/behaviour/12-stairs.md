# Stairs

Cleared to build after windows. From VisualARQ's public help, read on 14 December 2026. The hole in a slab, the starting values, the
number of steps, the comfort rule and cuts were tried in VisualARQ 3.2, on 15 December. Points marked **(to confirm)** are our reading.

A stair is one or more straight flights, joined by landings.

## Making one

Command `Stair`.

1. Click the start point, at the foot of the stair.
2. Move the cursor to turn the first flight. The whole stair shows as you go.
3. Click where the flight ends and the stair turns. A landing joins the two flights.
4. Enter finishes. The last flight takes the steps that are left.

The length is not free: it follows from the number of steps and the tread. A click only sets where a flight
stops, to a whole number of steps, and the direction of the next one.

## Settings

| Setting | Meaning |
|---|---|
| Name, description, tag, style | As for walls |
| Height | From the foot to the top. Starts at 3 m, as tried in VisualARQ 3.2. With a next level at another distance, it starts as that distance **(to confirm)**. |
| Width | The same for every flight. Starts at 1 m, as tried there. |
| Elevation, Link to level | As for walls, at the foot |
| Alignment | Left, centre or right: which side of the stair lies on the points. Starts at the centre, as tried there. |
| Number of steps | Starts at 15, whatever the height, as tried there at 800, 2000, 3000, 4000 and 6000 mm. Only the riser changes. |
| Tread | Depth of a step. Starts at 250 mm, as tried there. |
| Riser | Shown, not typed: the height divided by the number of steps |
| Volume | Shown, not typed |
| First step number | The number on the lowest step in plans. A whole number; starts at 1, as tried there. 0 and negative numbers are allowed, as tried there once. |
| Comfort rule | Not a setting of one stair. The switch is in the style only, as tried there. |

**First step number.** The others count on from it, through all flights. For a second stair that goes on from the first, type the
number after its last. It only shows when the style shows step numbers.

## Styles

Command `StairStyles` opens the same window as `WallStyles`.

- The slab below the steps, and its thickness, or no slab.
- Treads: thickness and nosing. Risers: thickness. For comparison, the first style of VisualARQ 3.2 has treads of 25 mm with a nosing of
  50 mm and risers of 25 mm, with arrow and step numbers on, and balanced steps off with a radius of 200 mm. Tried once.
- Whether a plan shows the arrow, and the step numbers.
- The comfort rule: two risers and one tread together are between 540 and 700 mm. It starts off, as tried in VisualARQ 3.2. When it is
  on and a new stair breaks it, a question says so and asks whether to go on, as tried there once. Yes makes the stair, No leaves it
  out. In a script there is no question: the stair is made, and the command line says that it breaks the rule, which is our choice.
  Our panel also keeps its note.
- The two limits can be typed in the style, below the switch, in the units of the file: `Lowest sum` and `Highest sum`. They start
  at 540 and 700 mm, our choice: the first style of VisualARQ 3.2 has 54 and 50, which no stair can meet. The lowest has to be smaller
  than the highest, else the old number comes back with a message.
- In VisualARQ 3.2 the same question comes when the properties of a stair that breaks the rule are opened. Ours shows its note instead.
- A change of the rule or its limits never changes a stair that is there, as tried in VisualARQ 3.2 once. Only the note in its panel
  comes or goes, which is ours. The limits do not change the number of steps of a new stair either.

## Editing

- A control point at the start, at each turn and at the end. Dragging one turns its flight. It never stretches
  the stair.
- Moving, rotating, copying, undo, saving and units work as for walls. Layer: Stairs.

## In plans, sections and drawings

- A plan cuts the stair at the cut height. The part below the cut shows its steps, a cut line and the arrow.
  The part above shows dashed, if OPO supplies it.
- Sections and section drawings show the steps and the slab, filled where they are cut.

## With slabs

Command `SlabSubtractStair` cuts the hole a stair needs in the slab above it. It asks for one slab, one stair and
the free height above the steps. As tried in VisualARQ 3.2, that height has no starting value: it has to be typed.
The hole does not follow the stair afterwards, as tried there.

## With walls and other objects

A stair cuts nothing and nothing cuts a stair, also when it has a slab, as tried in VisualARQ 3.2: once each with a normal wall,
a core wall, a normal slab and a core slab. Only `SlabSubtractStair` makes a hole. Ours does the same.

## Later

The thickness of the slab at the top and at the bottom, which start at 0 in VisualARQ 3.2, as tried. Spiral stairs,
stairs without landings at the turns, curved landings, and railings on stairs.
