# Columns: what Curva has against the VisualARQ notes

Row by row against the column rows of `10-columns-and-beams.md`, on `check/columns-notes` (from `check/roofs`).
Status words as in `14-roofs-status.md`: **have**, **built**, **missing** (buildable now), **waiting** (needs
OPO or the newer engine, or another feature first), **not checked** (no claim either way).

| Row in the notes | Status | Where, or what it needs |
|---|---|---|
| Command `Column`; carry on; Enter or Esc finishes | have | `member.rs`, `column` recipe |
| Click where it stands | have | `prompt.column.start` |
| Turn it with the cursor and click again | not checked | the recipe has one point and an optional cover step; no turning step seen |
| Stands at the height of the construction plane | have | base at the current level's height, tested with the level test |
| Name, description, tag, style | have | shared with other objects; `STYLE` |
| Load bearing, starts on | have | `LOAD_BEARING`, default on |
| Profile size from the style, one object can have its own | have | `WIDTH`, `DEPTH`, `SIZE` |
| Height from the style, starts at 2700 mm; one column can have its own | **built** | was 3000 mm; `COLUMN_HEIGHT` is 2700 mm now, and the test that checks the default is updated |
| Alignment: nine places, starts at the centre | have | `JUSTIFICATIONS` has nine entries; `Centre` default |
| Alignment offset: two distances in the plane of the profile | waiting | no offset option; needs OPO to take the offsets |
| Rotation around the insertion point, starts at 0 | have | `ROLL` |
| Mirrored, starts off | have | `MIRROR`, default off |
| Elevation | missing | columns have no `ELEVATION` option, while beams do; buildable by copying the beam's option, with the offset added to the base |
| Link to level | have | `put_on_level`, tested with the level test |
| Shown: volume | missing | the member schedule has length and count, not volume; buildable with the profile area times height, in `quantities.rs` |
| `ColumnStyles` window | waiting | the shared Styles panel, as for roofs |
| Style has a height | have | the style carries the height the column takes when it has none of its own |
| Kinds of profile (rectangle, I, circle, hollow sections) | not checked | `PROFILE` lists the kinds; whether all four are offered is not checked |
| Control point at the insertion point; arrow at the top changes the height | not checked | grips in the member editing code |
| Moving, rotating, copying, mirroring, undo, saving, units; layer Columns | not checked | shared; the layer name is not checked |
| Column stays upright | not checked | rotation out of the vertical |
| Column cut in plans: shown filled; wall lines inside left out | not checked | plan drawing |
| Column cuts a wall in 3D, through all its layers | waiting | the engine's boolean between solids, as for roofs |
| Column leaves slabs, beams, stairs, curtain walls whole | waiting | same |
| Coatings, extending to a slab or roof, our own profiles as curves, blocks as styles, marks at the insertion point, curved columns | waiting | later, as the notes say |

## Decisions taken
- **Starting height: 2700 mm**, from the notes, which say VisualARQ 3.2 starts a column at 2700 mm. The default
  changes in `member.rs`; the one test that checked 3000 mm is updated to 2700 mm and nothing else changes.
