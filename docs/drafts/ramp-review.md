# Ramp review (check/ramp at 793ee860)

Reviewed by reading only. Nothing was compiled or run.

## Checked, no change

- **Metre models:** `make` takes the model's numbers for the bodies and stores width, thickness and rise in millimetres (the ramp's own contract: `ramp_object.rs` says lengths are in millimetres). The rebuild in `ramp_builder.rs` scales the stored values back by the unit before calling `bodies_of`, so the two agree in a metre model.
- **Slope check:** `check` compares the typed percentage with the 12% limit and reports the rise and the shortest run in millimetres, which is consistent.
- **Undo:** the ramp is one `Made` with one added object, so one undo removes it.
- **Refusals:** a path with fewer than two points returns `error.ramp.path` from `make`, which asks again.

## Doubts, not verified

- **Landings:** each corner is meant to be a level landing at the height the flights reach there. Not checked that the landings are the right number, or that they keep the total rise unchanged.
- **Corners of a bent path:** `legs_of` takes each straight piece; not traced through a corner where the path turns back on itself.
- **Plan arrow:** whether it points up the plan (towards the path's end) has not been read.
- **Prompts:** the prompts and the refusals that ask again were read only as far as the recipe steps; the wording and the singular and plural of messages are not checked.
- **Level:** `make` puts the path at the current level's elevation; not checked against a level that is changed later.
