# Spec: object memory (objects that remember how they were made)

**Status:** Draft for the owner's approval, revised 22 December 2026 after his reading (memory on by default for free modelling; loft inputs editable from the result). Not approved yet. No code follows from this spec until it is approved.
**Covers:** the owner's question of 22 December 2026, after the interface review: how an object remembers how it was made, with parameters and relationships, for free modelling as well as for walls and doors.
**Builds on:** `m1-history.md` (approved 9 November 2026: Mirror and Offset remember their source), `docs/architecture.md` §4 (the dependency graph), audit findings F-02, F-03 and F-06 (`docs/audit/AUDIT-2026-12-04.md`), OPO decisions 0003, 0022 and 0029, and Curva decision 0043 (OPO is the object format).
**Rules:** 100% pure Rust. The record uses data only, never code or scripts.

## 0. In short

| What you will notice | How |
|---|---|
| Change a curve and what was made from it follows | Recorded inputs are remade in order, in one step, with one undo |
| Click a lofted surface and its input curves show; edit one and the surface follows | §4: editing inputs from the result |
| Walls and doors keep their settings and follow their walls, as now | Nothing changes for them; their memory becomes part of the same graph |
| Dragging a control point of the result itself breaks the link, as in Rhino | §5: the two edits look different before you make them |
| Memory is on by default, for free modelling as well as architecture | §8; Bake and a setting turn it off |
| Old files open unchanged, and old Curva versions still open new files | §10 and §11 |
| Opening a file never remakes geometry | §10 |

## 1. What exists today

- **Free modelling:** `Recipe` (`crates/curva-document/src/history.rs`) has three kinds: Mirror, Offset and MeshOf. Each holds one source id and fixed numbers. Only those three commands record one, and only while History is on, which starts off.
- **Architecture:** `OpoObject` (`crates/curva-document/src/opo.rs`) keeps its OPO type, its own values, its drawn inputs, its host (for doors and windows) and its level. The parameters are evaluated by OPO (formulas, decision 0003).
- **Live booleans** (`live.rs`) are a third mechanism with their own inputs.
- **Known faults:** every command remakes every recipe object (audit F-02, issue #912); finding objects walks the whole list (F-03, #913); the record is too small for several inputs (F-06, #916).

## 2. The one record

Every object may carry one optional **memory** record, stored with the object in the `.curva` file. Freeform objects and architecture objects use the same record.

- **Kind version:** a number for the layout of the record. Starts at 1.
- **Maker:** the command's name (free modelling) or the OPO type key (architecture).
- **Options:** the command's own options, as data, or the OPO object's own values, as now.
- **Inputs:** an ordered list of references. Each reference is an object id and the part it uses (a whole curve, a surface, a path, a host wall). Several inputs are allowed.
- **Placement:** the move, rotation or scale applied to the result after it was made, if any (§7).
- **Version:** a counter that goes up whenever the object or its inputs change.

There is one graph. Each object knows its inputs. Each object also keeps a list of the objects that use it, built when the file opens, so that an edit can find what to remake without searching the whole model.

Example: a curve `C1`, an offset `C2` of `C1` at 0.5 m, and a loft `L1` through `C2` and `C3`. `C2` records maker "Offset", options (distance 0.5, side left), input `C1`. `L1` records maker "Loft", inputs `C2` and `C3`.

## 3. Remaking: order, loops, and failures

- **Order:** objects are remade in dependency order, inputs before what uses them. A chain (curve, then loft, then boolean) is remade in one pass.
- **Loops:** a record cannot name an input that depends on it. If an edit would create a loop, the edit is refused with a message naming the two objects, and nothing changes.
- **One step fails:** if a maker cannot produce a result (for example an offset that falls apart), the object keeps its last good geometry, is marked "out of date", and the objects after it stay as they were, marked too. The Properties panel and the command line say which object failed and why. Nothing is deleted.
- **Dirty marks:** an edit marks the edited object's users dirty, and so on down the chain. Refresh remakes only dirty objects. An object whose inputs did not change is never remade. This is the fix for audit F-02 (issue #912), which is its own pull request before this spec is built on.

## 4. Editing the inputs from the result

This is the case the owner asked about: a loft `L1` through two curves `C2` and `C3`.

- **Selecting the result shows its inputs.** Select the lofted surface and its input curves are drawn in the view, in a distinct colour, with their control points visible. The Properties panel lists them under "Made from", as in the object memory drawings.
- **Clicking an input edits it.** Click `C2`, move its points or use the gumball, and `L1` follows. The edit is one undo step, covering the curve and every object remade from it.
- **Hidden inputs.** An input that is hidden still shows when its result is selected, so it can be edited. It stays hidden afterwards.
- **Inputs on a hidden or locked layer.** A locked input is shown but cannot be edited, and the Properties panel says why. A hidden layer is treated as hidden: the input shows only while the result is selected.
- **Deleted inputs.** The record keeps a copy of the deleted curve (recommended, see §14), so the loft can still be edited from its result. The copy is not shown in the drawing until the user asks for it. Without the copy, the result would lose its memory silently when a user tidies up curves, which is what the owner is trying to avoid. Deleting the copy requires the user to Bake the result.
- **Remade with the new input.** The remake follows §3; if the edit fails, the result keeps its last good geometry.

## 5. Two kinds of edit on a result, and how the user tells them apart

A loft has two different things a user can move:

- **Its inputs** (the curves it was made through). Editing them keeps the link (§4).
- **The result itself** (a control point or edge of the lofted surface). Editing this breaks the link, as in Rhino: the result keeps the new shape, its record is removed, and it becomes a plain loft. Undo restores the link.

How the user sees the difference before making the edit:
- Hovering an input curve shows its name and the note "edit input, the result follows".
- Hovering a control point of the result shows "edit result, breaks the link to its inputs".
- The gumball and the command line use the same words before the edit is started.

Alternative (not recommended for the first version): keep edits to the result as adjustments that survive remakes. This makes the record harder to understand and must be checked against every maker.

## 6. Copies and blocks

- **A copy is a normal object.** Copying an object copies it together with its memory. The copy is independent: editing one never changes the other.
- **Copying a result alone** gives the copy its own copies of its input curves, kept in its record (as with a kept deleted input, §4). The input curves in the drawing stay with the original. Moving the original input curve moves only the original result.
- **Copying a result together with its inputs** links the copied result to the copied curves, not to the originals.
- **The same rule applies** to paste, Array, Mirror with copy, and dragging with Alt, unless a command already remembers its source.
- **Blocks are the only linked copies.** A block definition holds its objects' records, and an instance follows the block definition. Editing one block instance's inputs is refused, as a block is shared.

Example: a block containing an offset of a curve in the block. Editing the curve in the block definition updates the offset in the definition, and every instance follows.

## 7. Moving a result on its own

Memory is on by default, so a result that is moved on its own must not be pulled back by its remake.

- **Moving a result records a placement.** The move, rotation or scale is stored in the record as the placement (§2). The result stays moved after its inputs are edited, and it is remade in its moved place.
- **Moving an input** moves nothing else; its result follows it as before.
- **Bake** (§11) removes the placement along with the record, leaving the object where it is.

## 8. Memory on by default: what a user notices

- **Free modelling:** memory is **on by default**. Commands that have memory record it without the user doing anything, and the History switch of `m1-history.md` becomes a setting: "Remember how objects were made" (on by default, per file and as the default for new files).
- **Architecture objects** always remember, as they do today.
- **For people used to Rhino, where History is off:** memory is on, so a loft or offset behaves differently from Rhino until the user turns it off. Two ways to turn it off, both documented in the first release notes: the setting (no new objects get memory) and Bake on one object or a selection (keeps the shape, removes the memory).
- **Performance with many linked objects:** an edit costs time in proportion to the objects that depend on it, not to the model (§12). A large file with many remembered objects needs the §12 work before memory is on by default in a release. The owner should expect a measured file size and edit time in the first pull request that turns memory on.
- **File size:** a record is a maker name, a few numbers and a list of ids, about 100 bytes per remembered object, so 10,000 remembered objects add about 1 MB. A kept copy of a deleted input (§4) is the geometry of that curve and is larger; the first pull request measures it on a real file.

## 9. Versions: a newer Curva and a changed command

- **Each record names its maker and its kind version.** A newer Curva reads records of its own kind version and of older ones.
- **Command changed since the file was saved:** when a maker's rules change, the old record is read with its old options, and the saved geometry is kept as saved. Opening a file never remakes geometry. A remake happens only when the user edits an input.
- **Example:** a file saved with Offset in 0.2.0 has an offset of a curve. A later Curva changes how offset corners are filled. Opening the file keeps the old corners. Moving the source curve remakes the offset with the new rules, and the change is shown in the Properties panel as "remade with the newer offset".
- **Unknown maker:** a record whose maker this Curva does not know keeps its geometry, shows "made by a newer Curva", and is never remade.

## 10. Opening files

- Opening a file reads the records and does not remake anything. A remake happens only when an input is edited.
- A file written with records opens in the same Curva with the same geometry. This is tested (§13).

## 11. What an older Curva does with a file that holds these records

- The record is an optional field, so an older Curva reads the file, ignores the record it does not know, and shows the geometry as plain objects. Nothing is lost on save **only if** the older Curva keeps unknown fields. Until it does, the older Curva would drop them on save. This must be tested with the first pull request that writes records.
- The owner should be told, in the release notes, that a file saved with memory in this version opens as plain objects in an older Curva, and that an older Curva saving it removes the memory.

## 12. Bake, and speed on large models

- **Bake** removes the record, including any placement and any kept copies, and keeps the geometry, so the object is plain and free to edit. It is undoable. It works on one object or a selection.
- **Dirty marks** mean a single edit costs time in proportion to its dependants, not to the model (fix for #912).
- **Finding an object by id uses an index**, not a list walk (#913). This is needed before a model with many remembered objects is fast.
- **Remaking runs on one core at first.** Multicore remaking follows once the graph is in place, as `m1-history.md` says.

## 13. How it is checked

- Tests for each example above: a child follows its source; a chain of three remakes in one pass; a loop is refused; a failing step leaves the rest as they were; editing an input from a loft's result follows, as one undo; an edit to the result breaks the link and undo restores it; a moved result stays moved after its inputs change; a deleted input keeps its copy and its result stays editable; undo of a chain is one step.
- A file-format test: a file written with records opens in the same Curva with the same geometry, and opening remakes nothing.
- An older-reader test once records are written (§11).
- No Rhino tests (decision 0011). The owner checks by hand that it behaves like Rhino where it should.

## 14. Choices still open for the owner

1. **Keep a copy of a deleted input, so its result stays editable (recommended), or drop the link when the input is deleted, as now.**
2. **Which commands get memory after the first group (Mirror, Offset, Mesh and Loft).** Recommended next: Extrude and Boolean, each once its re-run rule is clear.
3. **How a moved result is shown (§7).** Recommended: the placement is recorded and shown in the Properties panel, so a moved result never looks unlinked.

Settled by the owner, 22 December: a copy takes the object and its memory and is independent of the original, and only a block stays linked (§6). Memory is on by default for free modelling (§8).

## 15. Not in this spec

- The interface for showing memory beyond §4 and §5 (the interface thread decides how it looks).
- Multicore remaking, and parameter editing for OPO objects beyond what OPO defines.
- New commands. Each command that gains memory gets its own short spec or issue.
