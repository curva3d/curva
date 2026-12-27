# A small house

This builds a one-room house, about 6 m by 4 m, with a door, a window and a floor. It uses a millimeter model, so type lengths in millimeters. The numbers are the ones to type.

## 1. Make a new model

Type **New**. Choose **Architecture, millimeters** if the template list offers it, or start empty and set the unit to millimeters.

## 2. Draw the walls

Type **Wall**. The command asks for the start of the wall.

- Type `0,0`, then Return.
- Type `6000,0`, then Return. A wall runs to that corner.
- Type `6000,4000`, then Return.
- Type `0,4000`, then Return.
- Type `0,0`, then Return to close the walls.

Press Return on an empty line to finish. The four walls are joined at their corners.

> [Picture: a plan of the four walls, with the corners labelled in millimeters.]

## 3. Put in a door

Type **Door**. It asks for a point by a wall, or a distance from the nearer end. Click on the front wall, or type a distance such as `1500` to place the door 1500 mm from the nearer end. The door fits the wall it is in.

## 4. Put in a window

Type **Window** and place it the same way on the side wall, for example 1000 mm from the nearer end.

## 5. Add the floor

Type **Slab**. Click the four outside corners in turn, `0,0`, `6000,0`, `6000,4000`, `0,4000`, then press Return. A slab is a floor from its outline. Pick a closed outline inside another one to make a hole.

## 6. Check the numbers

Select a wall and open **Properties** to read its length and height. Use **Dim** to measure any two points. A dimension shows the length in the model's unit.

## What is not in this house yet

Stairs and a roof are not in this version. See the list at the end of the guide.
