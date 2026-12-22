# Spec: object memory (objects that remember how they were made)

**Status:** Draft for the owner's approval. Not approved yet. No code follows from this spec until it is approved.
**Covers:** the owner's question of 22 December 2026, after the interface review: how an object remembers how it was made, with parameters and relationships, for free modelling as well as for walls and doors.
**Builds on:** `m1-history.md` (approved 9 November 2026: Mirror and Offset remember their source), `docs/architecture.md` §4 (the dependency graph), audit findings F-02, F-03 and F-06 (`docs/audit/AUDIT-2026-12-04.md`), OPO decisions 0003, 0022 and 0029, and Curva decision 0043 (OPO is the object format).
**Rules:** 100% pure Rust. The record uses data only, never code or scripts.

## 0. In short

| What you will notice | How |
|---|---|
| Change a curve and what was made from it follows | Recorded inputs are remade in order, in one step, with one undo |
| Walls and doors keep their settings and follow their walls, as now | Nothing changes for them; their memory becomes part of the same graph |
| Edit a result by hand and it stops following, unless you choose otherwise | Direct edits break the link, as in Rhino |
| Memory is on by default for architecture, and for free modelling it follows the History switch | See §8 |
| Old files open unchanged, and old Curva versions still open new files | See §9 and §10 |
| Saved geometry never changes when a file opens | Opening only reads; nothing is remade until an input is edited (§9) |

## 1. What exists today

- **Free modelling:** `Recipe` (`crates/curva-document/src/history.rs`) has three kinds: Mirror, Offset and MeshOf. Each holds one source id and fixed numbers. Only those three commands record one, and only while History is on, which starts off.
- **Architecture:** `OpoObject` (`crates/curva-document/src/opo.rs`) keeps its OPO type, its own values, its drawn inputs, its host (for doors and windows) and its level. The parameters are evaluated by OPO (formulas, decision 0003).
- **Live booleans** (`live.rs`) are a third mechanism with their own inputs.
- **Known faults:** every command remakes every recipe object (audit F-02, issue #912); finding objects walks the whole list (F-03, #913); the record is too small for several inputs (F-06, #916).

## 2. The one record

Every object may carry one optional **memory** record, stored with the object in the `.curva` file:

- **Kind version:** a number for the layout of the record. Starts at 1.
- **Maker:** the command's name (free modelling) or the OPO type key (architecture).
- **Options:** the command's own options, as data, or the OPO object's own values, as now.
- **Inputs:** an ordered list of references. Each reference is an object id and the part it uses (a whole curve, a surface, a path, a host wall). Several inputs are allowed.
- **Version:** a counter that goes up whenever the object or its inputs change.

There is one graph. Each object knows its inputs. Each object also keeps a list of the objects that use it, built when the file opens, so that an edit can find what to remake without searching the whole model.

Example: a curve `C1`, an offset `C2` of `C1` at 0.5 m, and a loft `L1` through `C2` and `C3`. `C2` records maker "Offset", options (distance 0.5, side left), input `C1`. `L1` records maker "Loft", inputs `C2` and `C3`.

## 3. Remaking: order, loops, and failures

- **Order:** objects are remade in dependency order, inputs before what uses them. A chain (curve, then loft, then boolean) is remade in one pass.
- **Loops:** a record cannot name an input that depends on it. If an edit would create a loop, the edit is refused with a message naming the two objects, and nothing changes.
- **One step fails:** if a maker cannot produce a result (for example an offset that falls apart), the object keeps its last good geometry, is marked "out of date", and the objects after it stay as they were, marked too. The Properties panel and the command line say which object failed and why. Nothing is deleted.
- **Dirty marks:** an edit marks the edited object's users dirty, and so on down the chain. Refresh remakes only dirty objects. An object whose inputs did not change is never remade. This is the fix for audit F-02 (issue #912), which is its own pull request before this spec is built on.

## 4. Editing a result by hand

Example: a loft `L1` through two curves. The user drags one of its control points.

- **Proposed behaviour (recommended): the edit is kept as a step, and the link is broken.** `L1` keeps the new shape, its record is removed, and it becomes a plain loft. This matches Rhino, where editing a point on a result that has history makes it stand alone. Undo restores the link.
- **Alternative: the edit is stored on top of the recipe** (kept as a "manual adjustment" that survives remakes). This is more powerful but makes the record harder to understand and must be checked against every maker. Not recommended for the first version.
- **Choice for the owner:** break the link (recommended), or keep edits as adjustments.

## 5. Inputs that are deleted, hidden, locked, copied or put in a block

- **Deleted input:** the child keeps its geometry and loses the link (as in `m1-history.md`). It is shown in the Properties panel as "input deleted". No remake happens.
- **Hidden input:** still an input. It is remade with its parent as usual.
- **Locked input:** still an input. Its parent follows it; the lock only stops direct edits to the input.
- **Copied input:** a copy has no memory of its own. A copy of a child keeps the child's record, pointing to the same inputs, so that it follows them. Copy of a source is a new object with no link to the children.
- **Object in a block:** a block definition holds its objects' records. An instance is remade only when the block's inputs change. Editing one block instance's inputs is refused, as a block is shared.

Example: a block containing an offset of a curve in the block. Editing the curve in the block definition updates the offset in the definition, and every instance follows.

## 6. Undo

Editing a source and everything that follows it is **one undo step**. The step holds the new geometry of every remade object, so undo restores all of them together, as `m1-history.md` already requires. The record is part of each object, so undo restores the link as well.

## 7. Free modelling and architecture

- Free modelling objects use the record for their maker and options. Walls and doors keep their OPO values and their host, now as one case of the same record.
- Walls and doors cannot be made into plain geometry except through Bake, which removes the record and keeps the shape (§11).
- Doors and windows depend on their wall through `host`, which is an input like any other.

## 8. Memory on by default: what a user notices

- **Architecture objects** always remember, as they do today. The user notices nothing new.
- **Free modelling:** the History switch stays, and it is **off by default** until the owner decides (see the choices). With it off, nothing is recorded, as now.
- **Turning memory off for one object:** the Bake command, which keeps the shape and removes the record. Bake works on one object or a selection.
- **File size:** a record is a maker name, a few numbers and a list of ids. It adds about 100 bytes per remembered object, so 10,000 remembered objects add about 1 MB. Geometry is much larger. Measure on a real file before the first pull request that turns recording on by default.

## 9. Versions: a newer Curva and a changed command

- **Each record names its maker and its kind version.** A newer Curva reads records of its own kind version and of older ones.
- **Command changed since the file was saved:** when a maker's rules change, the old record is read with its old options, and the saved geometry is kept as saved. Opening a file never remakes geometry. A remake happens only when the user edits an input.
- **Example:** a file saved with Offset in 0.1.9 has an offset of a curve. Curva 0.2.0 changes how offset corners are filled. Opening the file keeps the old corners. Moving the source curve remakes the offset with the new rules, and the change is shown in the Properties panel as "remade with the newer offset".
- **Unknown maker:** a record whose maker this Curva does not know keeps its geometry, shows "made by a newer Curva", and is never remade.

## 10. What an older Curva does with a file that holds these records

- The record is an optional field, so an older Curva reads the file, ignores the record it does not know, and shows the geometry as plain objects. Nothing is lost on save **only if** the older Curva keeps unknown fields. Until it does, the older Curva would drop them on save. This must be tested with the first pull request that writes records.
- The owner should be told, in the release notes, that a file saved with memory in this version opens as plain objects in an older Curva, and that an older Curva saving it removes the memory.

## 11. Bake

Bake removes the record and keeps the geometry, so the object is plain and free to edit. It is undoable. It is how a user turns memory off for one object, as the architecture document describes.

## 12. Speed on large models

- Dirty marks mean a single edit costs time in proportion to its dependants, not to the model (fix for #912).
- Finding an object by id uses an index, not a list walk (#913). This is needed before a model with many remembered objects is fast.
- Remaking runs on one core at first. Multicore remaking follows once the graph is in place, as `m1-history.md` says.

## 13. How it is checked

- Tests for each example above: a child follows its source; a chain of three remakes in one pass; a loop is refused; a failing step leaves the rest as they were; an edit by hand breaks the link and undo restores it; a deleted input keeps its geometry; undo of a chain is one step.
- A file-format test: a file written with records opens in the same Curva with the same geometry, and opening remakes nothing.
- An older-reader test once records are written (§10).
- No Rhino tests (decision 0011). The owner checks by hand that it behaves like Rhino.

## 14. Choices for the owner

1. **One record for every object (recommended), or keep curves and architecture as two systems linked together.**
2. **Free modelling memory on or off by default.** Recommended: off, as now, with architecture always on.
3. **Edits by hand break the link (recommended), or are kept as adjustments.**
4. **Which commands get memory after Mirror, Offset and Mesh.** Recommended: Extrude, Loft and Boolean, each only once its re-run rule is clear.

## 15. Not in this spec

- The interface for showing memory (the interface thread decides how it looks).
- Multicore remaking, and parameter editing for OPO objects beyond what OPO defines.
- New commands. Each command that gains memory gets its own short spec or issue.
