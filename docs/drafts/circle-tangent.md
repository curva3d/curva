# Circle Tangent: working notes (draft, not for merge)

- Kernel solver: crates/curva-kernel/src/tangent_circle.rs. Centre in the construction plane (origin, x, y); each curve at the radius from the centre. Newton with numerical Jacobian, least squares, checked against TOLERANCE.
- Tests: two axes with radius 1 (centre (1,1)); every result at the radius from every curve; three lines give the incircle with the radius found (2 for the 6/8/10 triangle); parallel lines 10 apart with radius 1 give nothing.
- Next: the command. circle.rs has modes (2Point, 3Point, ...); add a Tangent mode that asks for curves (2 or 3) and a radius (two curves), picks the solution nearest the click, reports "no circle fits" when empty. Reuse Fillet's offset idea only as a start guess if needed.
- Open: Rhino's Tangent option for two curves without a radius, and the rule for free curves (solver uses closest_point; slow on big curves, to time).
