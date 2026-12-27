# Ramps

A ramp is a building object of Curva's own, type `curva-ramp`: the OPO library has none yet, and an
OPO ramp can take its place by changing the type's name. An older Curva that does not know the type
still opens the file.

**Kept.** The path drawn in plan, on its level, and the sizes in metres: width (1.2), thickness
(0.15), rise (3), base offset (0), a rest landing after each `landing_every` of slope (0, none) and
the landing's length (1.5). The slope is never kept: it is the rise over the flights' length in plan.

**Shape** (`ramp_path.rs`). At a corner the flights stop where their inner edges meet and a level
landing fills the gap, so at a right angle it is a square as wide as the ramp. Two corners exactly a
width apart give a ramp that turns back beside itself. Rest landings start again after a corner; one
with no slope after it is left out. Corners and rest landings take none of the rise. The bodies, the
plan and the slope are all read from the same list of pieces.

**Limits.** At most 12 percent, for the command, the handles, the dimensions and Properties alike. A
change past it is refused with the reason and the ramp keeps its shape; dragging the rise stops there.
The limit is Curva's own, not taken from a building code.

**Command.** `Ramp`: click the start and each corner, then Enter. `SetBy` chooses `Slope` (6 percent
over the path drawn) or `Rise`; only the chosen one is offered. With a rise, Enter is offered once the
path is long enough for it.

**Plan.** The outline, a line across at each end of a landing, an arrow along the middle that points
up, and the slope in percent on every flight. A shorter flight leaves it out where the text, at the
plan's scale, is longer than the flight. The whole ramp shows, with no cut line yet.

**Editing.** With one ramp selected: a handle on each point, one on each flight that slides it
sideways, one on each edge for the width (the other edge stays), and one at the top for the rise.
Each flight's length, the width and the rise can be clicked and typed.

**Not yet.** Curved ramps, side walls and railings, the cut line at the level's cut height, levels as
the ramp's top, IFC export (`IfcRamp`).
