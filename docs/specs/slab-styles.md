# Slab styles, own thickness and load bearing

Status: **approved by the coordinator with changes, 22 December 2026** (stable layer ids, no link of old
slabs to "Default", missing-style and delete rules, below). Builds on `docs/specs/slabs.md` (approved 15 December 2026,
steps 1 to 4 there). That spec puts "slab types of your own" out of its step, so this one is new.
Source: VisualARQ test notes, `docs/commands/visualarq-tests/behaviour/09-slabs.md` and
`28-slab-shapes.md` (PR #1381). Shared styles: `docs/specs/shared-styles.md`.

## Where Curva is now

- `FloorSlab` (`Slab`): drawn corners or closed flat curves; outlines inside another are holes.
- Settings: alignment (Reference: Top, CoreTop, Bottom) and offset (elevation).
- Layers: the IfcSlab template default (60 mm screed, 30 mm, 200 mm), edited in Properties.
- Missing: styles, a `SlabStyles` window, own thickness per layer, load bearing as a setting that
  starts on, sloped slabs, edge cuts, curved boundaries, `SlabAdd` and `SlabSubtract`.

## Step 1: slab styles

- A slab style is a style of kind `Slab` in the shared styles (`style.rs`, PR #1392). It holds
  layers as `WallLayer`, the same type walls and roofs use, so layers are defined once.
- The first style is "Default": the IfcSlab template's layers (60 mm screed, 30 mm, 200 mm), so
  today's slabs keep their layers.
- A slab stores its style name and overrides, as walls do. Effective value = override, else style,
  else the template default.
- Commands: `SlabStyles` opens the style window (the one `WallStyles` opens); a style can be
  created, duplicated, renamed, and deleted when no slab uses it.
- Thickness is shown, not typed: the sum of the layers.
- Load bearing: a slab setting, on for a new slab (as tried in VisualARQ 3.2). Written to IFC as
  `Pset_SlabCommon.LoadBearing`.

## Step 2: own thickness per layer

- The Properties panel lists a slab's layers from top to bottom, each with a thickness box.
- A typed thickness applies to that slab only; the style does not change. An empty box gives the
  style's thickness again.
- The total is the sum. The boundary stays where the alignment puts it.
- Several slabs of one style change together. With different styles the list is hidden
  (to confirm in VisualARQ, as the notes say).

## Our decisions (to confirm)

- What a slab style holds: its layers (`WallLayer`, from the shared styles) and nothing else. Load
  bearing is a slab setting, not part of the style.
- Defaults: the style "Default" holds the IfcSlab template layers; a new slab uses it and is load
  bearing (on).
- What is saved with a slab: the style name, the overrides and the load-bearing flag. Layers are not
  copied into the slab, so a style change reaches every slab that uses it.
- Own thickness is keyed by a stable layer id, not by position. Each layer of a style gets an id
  when it is made (a short string, unique within the style, never reused). Inserting, moving or
  reordering layers in the style cannot move a slab's own thickness onto another layer. The id is
  part of the saved style from the start.
  **Proposed, to agree with "Finish columns, beams and roofs"**, which builds the storage: the
  `WallLayer` of #1392 gains `id`, minted by the style. Until it is agreed, nothing is saved with ids.
- An own thickness is removed when its layer is removed from the style. An own thickness for a layer
  that still exists is kept when the style changes its other layers.
- Old slabs: a slab from a file saved before this step is not linked to "Default". It has no style
  name, so it keeps its own layers (the template's, as saved) until someone gives it a style. Editing
  "Default" never changes an old slab. Its volume, boundary and IFC stay the same, and the file is not
  rewritten. A slab with no load-bearing value stays without one, so IFC does not gain a property on
  open; only new slabs are load bearing.
- A style that is missing where a slab arrives, for example after pasting into another file: the
  style comes with the slab. If the same name already exists there with different layers, both are
  kept and the pasted style is renamed. If the layers are the same, the existing style is used.
- Deleting a style that a slab uses is refused, and the message says how many slabs use it. Only an
  unused style can be deleted (as #1392 already does).

## Not in this spec

Sloped slabs, edge cuts, curved boundaries, `SlabAdd` and `SlabSubtract`, and cuts between slabs
and walls. Each gets its own spec once steps 1 and 2 are merged.

## Tests

- A slab with no style set opens with the template's layers and the same volume as today.
- A file saved by today's build opens unchanged, and is not rewritten.
- A style change updates every slab using it, and leaves alone a slab with its own thickness.
- An own thickness keeps the boundary where the alignment puts it.
- Load bearing is on for a new slab, and is written to IFC.

## Open

- Several core layers in one slab: not in the notes. Step 1 keeps one core flag per layer, as walls do.
