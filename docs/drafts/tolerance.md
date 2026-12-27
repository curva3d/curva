# Tolerance: which kernel values ignore the unit

Status: draft, not built or tested. Nothing here changes code. Changing the kernel values
needs builds and goes to a cloud thread later.

## What changed

Each file now has its own absolute tolerance, in its unit, as Rhino keeps one per file:

- `State.tolerance` holds it. A file without one uses the unit's value (mm 0.01, m and in
  0.001, ft 0.0001).
- Settings shows it in a Tolerance row. A value of 0 takes the unit's value again.
- The .3dm file writes and reads it. A file whose unit is not mm, m, in or ft keeps the unit's
  value.
- Units with Scale scales a set tolerance with the model.
- Six mesh operations and the Tolerance option of the recipe framework read it.

The kernel's own constants are not tied to it. That is the problem below.

## The kernel constants that ignore the unit

The kernel works on plain numbers in the model's unit. Its fixed values are the same whatever
the file's unit or tolerance is. Each row below is one value, and what it means in a metre
model, where 1e-3 is 1 mm, 1e-5 is 0.01 mm and 1e-6 is 0.001 mm.

| Constant | File and line | Value | Its comment says | In a metre model |
|---|---|---|---|---|
| `SEW_TOLERANCE` | `curva-kernel/src/assemble.rs:10` | 1e-3 | "in millimetres" | 1 mm |
| `JOIN_TOLERANCE` | `curva-kernel/src/join.rs:7` | 1e-3 | "in millimetres" | 1 mm |
| `JOINT` | `curva-kernel/src/chain.rs:7` | 1e-5 | "in millimetres" | 0.01 mm |
| `CROSSING_TOLERANCE` | `curva-kernel/src/cut.rs:14` | 1e-6 | "in millimetres" | 0.001 mm |
| `MODEL_TOLERANCE` | `curva-kernel/src/surface_edit.rs:16` | 0.001 | "in model units" | 1 mm |

Most comments say "in millimetres", but the kernel never converts. In a metre model the
number is metres, so the comments are wrong for any file that is not in mm. `MODEL_TOLERANCE`
is the only one whose comment says model units, and it matches Rhino's metre default.

## What goes wrong, one example each

All examples use a metre model. Distances are in metres, and mm are converted by hand.

1. **`SEW_TOLERANCE` (1e-3 m).** The file sets 0.0001 m (0.1 mm). Two faces stand 0.0005 m
   (0.5 mm) apart. The kernel sews them, because 0.0005 is at most 0.001. Rhino at 0.0001 would
   leave them open. Result: a gap the file says is open is closed without a message.

2. **`JOIN_TOLERANCE` (1e-3 m).** The file sets 0.0001 m. Two curve ends stand 0.0008 m (0.8 mm)
   apart. The kernel joins them, because 0.0008 is at most 0.001. The file says they are open.
   Result: two curves are merged that the file keeps apart.

3. **`JOINT` (1e-5 m).** The file sets 0.001 m (1 mm). Two edge ends stand 0.00002 m (0.02 mm)
   apart. The file says they are one joint, because 0.00002 is at most 0.001. The kernel does
   not, because 0.00002 is more than 0.00001. Result: a chain that should close does not, and
   the loop is reported open.

4. **`CROSSING_TOLERANCE` (1e-6 m).** The file keeps the default 0.001 m (1 mm). Two curves come
   closest at 0.0005 m (0.5 mm). The file says they meet, because 0.0005 is at most 0.001. The
   kernel refines to 0.0005 and finds no crossing, because 0.0005 is more than 0.000001.
   Result: an intersection the file counts is missed.

5. **`MODEL_TOLERANCE` (0.001).** The file sets 0.0001 m (0.1 mm). A two-rail sweep is certified
   to 0.001 m (1 mm). The file's tolerance is ten times tighter than the certificate. Result: a
   sweep is accepted within 1 mm when the file asks for 0.1 mm.

## Why this matters now

Before this change, every file had the unit's value, so these fixed values were roughly right
by accident. A file with its own tolerance can now differ from the unit's, and then the fixed
values disagree with the file. Examples 1 to 5 are the cases where that happens.

## Options for later (not decided)

- Pass the file's tolerance to each of the five operations that use these values. This needs a
  parameter in each call, so it is a change in the kernel with builds.
- Keep the fixed values, and check in the document that the file's tolerance is not finer than
  they can handle. That is a warning, not a fix.

Each option changes kernel calls, so neither is started here.

## To confirm in Rhino

- What Rhino does for a 0.5 mm gap in a metre file whose absolute tolerance is 0.0001 m.
- Whether Rhino's metre default is 0.001 m, as the table assumes.
