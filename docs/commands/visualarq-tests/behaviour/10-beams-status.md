# Beams: what Curva has against the VisualARQ notes

Row by row against the beam rows of `10-columns-and-beams.md`, on `check/beams-notes` (on top of
`check/columns-notes`). Status words as in `14-roofs-status.md`.

| Row in the notes | Status | Where, or what it needs |
|---|---|---|
| Command `Beam`: start, end; points at different heights, so a beam can slope | have | `member.rs`, `beam` recipe; the two points are read as they are |
| Carry on; each starts at a new point; Enter or Esc finishes | not checked | command behaviour |
| `FromCurves`: one beam per line, one per polyline piece; curves stay; arcs skipped with one message | missing | the beam recipe has no curves step; buildable, with the wall's arc-skipping message |
| Name, description, tag, style | have | shared |
| Load bearing, starts on | have | `LOAD_BEARING`, default on |
| Profile size | have | `WIDTH`, `DEPTH`, `SIZE` |
| Alignment: nine places, starts at the centre | **built** | was top; `JUSTIFICATION` default is `Centre`, and the section default too. The tests check paths, not the justification, so none changed |
| Alignment offset | waiting | as for columns: needs OPO to take the offsets |
| Elevation: that of its lower end | have | `ELEVATION`; the beam's path sits at the level plus the elevation |
| Link to level | have | `put_on_level`, tested with the level test |
| Roll around its line, starts at 0 | have | `ROLL` |
| Mirrored, on | missing | no `MIRROR` option on beams, while columns have one; buildable by adding the same toggle |
| Shown: volume | missing | the member schedule has length and count, not volume |
| Shown: length | have | `MEMBER_FIELDS` has length |
| `BeamStyles` window | waiting | the shared Styles panel, as for roofs |
| Beam: control point at each end; arrow at each end that makes the beam longer or shorter | not checked | grips in the member editing code |
| Moving, rotating, copying, mirroring, undo, saving, units; layer Beams | not checked | shared; the layer name is not checked |
| Plans: a beam above the cut is a dash-dot line; a cut beam is filled | not checked | plan drawing |
| The line between two joined beams of one style is left out | not checked | plan drawing |
| Where beams meet: ends cut to fit each other | waiting | OPO has no cut ends for beams yet; the first version ends every beam square, as the notes say |
| Cut planes `Auto`, maximum extension 1000 mm | waiting | the same OPO work |
| Coatings, curved beams, cut ends and joints, marks at the insertion point | waiting | later, as the notes say |

## Decisions taken
- **Starting alignment: centre**, from the notes, which say VisualARQ 3.2 starts a beam centred. Changed in
  `member.rs` in one commit. No assertion changed, because the tests check paths and not the section.
