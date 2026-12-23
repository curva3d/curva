# OPO request: a wall whose body is a given solid

Status: drafted, not filed. It waits for the owner's go-ahead before it goes to opo-format/library.

Curva needs a wall whose shape is a given solid, with the drawn base curve as its path. VisualARQ calls it "Wall from solid": the user picks a closed solid and an open base curve, and the solid becomes the wall, keeping its own shape.

**Ask.** An optional body input on `IfcWall` (or a literal-body input the template accepts). When present, the wall's body is the given solid, not one built from its layers and height, and `path` is the base curve. Doors and windows then sit along the path. Style and level apply as for any wall. The body stays as given; the thickness and height settings do not change it.

**Example.** A wall whose top is a curved surface drawn as a solid, from a base curve 6 m long: the top rises from 2.4 m at one end to 3.1 m at the other, along a curve in plan. Nothing in the template can make that shape from its settings.

**Why the present body kinds don't hold it.** Extrusion is one profile swept straight; revolution turns one profile about an axis; loft runs between sections; union and difference combine solids. A freeform top that is not a sweep, loft or cut of simple solids has no recipe that yields it, and an extrusion of an elevation profile (the open part of #152) gives a top that is constant along the wall. A difference with a rotated box can give one plane, but not a curved top, and it does not tie the wall to its base curve.

**Related.** #152 (sloped or stepped top: a top line and an elevation profile) is closed and asks for a parametric top; this asks for a given body, not a parametric one. #276 (added and subtracted solids after the recipe) does not replace the recipe, so it cannot give the solid as the wall's shape.

Drafted from Curva's wall-from-solid work. Curva could build the body case as a plain solid, but it would take no style or level, so the object needs to be a wall.
