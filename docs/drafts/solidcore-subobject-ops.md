# Solidcore operations needed for sub-object editing

Written from check/subobject-daily-2. These are not built; the commands that need them refuse or are
not registered.

- **MoveEdge**: move a picked edge of a solid and let its two neighbouring faces follow. No existing
  function moves an edge without rebuilding those faces.
- **MoveHole**: move a hole's boundary in a flat face. The face has to be rebuilt with its inner loops
  moved, and no existing function rebuilds a face with moved loops. Needs an op that takes a face and
  replacement inner loops.
- **SelU and SelV** on surfaces: need the control-point grid with row and column indices. The kernel
  exposes control points only as a flat list; a grid accessor would do.
- **Delete of mesh and SubD faces**: not done. The mesh has `split_off`, but mesh face picks are a
  different selection, so it needs its own step.
