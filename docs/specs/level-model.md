# Level model: objects, sub-levels, saved states, buildings

Status: draft, agreed with the coordinator on 23 December 2026. Builds on `levels.md` and
`plain-objects-on-levels.md`.

## Rules for every field

- Each new field is optional with a serde default. A file saved before the change (0.2.0) opens
  and saves again without loss, and a test checks it.
- Each field is kept in `.3dm` like the other level data.
- Absent means what it meant before: no level, no parent, no saved state, no building.

## 1. Objects on a level (done on `check/plain-objects-level-spec`)

- An object has an optional level id and an offset above the level's elevation (`ObjectLevel`).
- Raising or lowering a level moves its plain objects in the same undo step; the offset stays.
- OPO objects keep their present behaviour (their level is `OnLevel` on the OPO object).

## 2. Sub-levels

- A level has an optional `parent` (a level id) and an `offset` from the parent's elevation.
- A sub-level moves with its parent: the parent's elevation change moves it by the same amount.
- One step deep only: a sub-level cannot be a parent.
- The Levels panel lists a sub-level under its parent.

## 3. Saved level states

- A state is a name and, for each level, whether it is shown and whether it is locked.
- Restoring a state is one undo step.
- A level added after a state was saved keeps its present state when that state is restored.

## 4. Buildings

- A building has a name, a base height, and its own levels (a level's `building` id).
- A level without a building belongs to the model, as today.
- The boundary is an optional closed curve on the building. It is used only for drawing, and for
  picking which building a new object goes to.
- Changing a building's base height moves its levels, and the objects on them, by the same amount,
  in one undo step, as moving a level does. Level heights stay absolute in the file, so older
  versions read them correctly.
