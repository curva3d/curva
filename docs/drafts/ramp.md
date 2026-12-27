# Ramp: what is there, and the plan

**Library.** The OPO library has no ramp object. Neither the code nor its data files name one: a search for
`IfcRamp` and `ramp` in the crates and the JSON and Markdown docs finds only a list of building objects in the
VisualARQ notes. Nothing is filed. The request for a ramp type goes in the library's own list (to be drafted,
not filed) as a sloped slab or a flight with a landing, the way the stair flight is done.

**What to build from.** The slab code (`crates/curva-architecture/src/slabs.rs`) evaluates a flat slab from an
outline and a thickness; its `solids` returns the bodies, and it has no slope. The roof is not built yet. So a
ramp is built as a body from its own profile: the plan outline, extruded to the thickness and tilted by the
slope, with a level landing at each corner. The stair work (`docs/commands/visualarq-tests/behaviour/12-stairs.md`)
gives the pattern: a run of straight flights joined by landings, with the cut at the level's cut height.

**VisualARQ notes.** The stairs notes say a flight's length follows from its steps and tread, and a click only
sets where it stops. A ramp has no steps, so its length follows from the rise and the slope: rise over slope.
Curva Lite's VisualARQ notes have no ramp section; the only mention is the building list in `33-export.md`.

**Changes to the plan.** (1) The rise-to-length rule: 3000 mm at 6 percent is 50000 mm, as planned; a ramp longer
than the drawing can show is asked for in pieces, so the rule holds per flight, not per ramp. (2) The slope is
stored as a ratio, not a percentage, so 6 percent and 0.06 are the same value. (3) Thickness 150 is the slab
thickness's default, not a new setting.

## Storage: two ways, compared

- **Made-from record (`Recipe`, `history.rs`).** Makers are a fixed list (MIRROR, MESH_OF, LOFT). Inputs are curves only, and the record has no level, so a ramp would need a new maker and a new level field.
- **OPO-style object without a library type.** It carries its type name, values, a path input, a level and a built copy, and the builder already dispatches on type (`builder.rs`). Its Properties rows come from a parameter list defined in code, as `settings::parameters` does for the library types.
- **Choice: the OPO-style object.** It gives the level, the plan and the Properties rows with no change to the record format, and it moves to an OPO ramp later by changing only its type name.
