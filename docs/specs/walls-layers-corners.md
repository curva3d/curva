# Spec: walls, layers and corners

**Status:** draft, awaiting the coordinator's review and the owner's approval.
**Scope:** the `Wall` family of commands in `crates/curva-commands/src/commands/architecture/`, and the wall
model in `crates/curva-architecture`. Source of behaviour: Curva Lite's VisualARQ capability list (see
`docs/commands/visualarq-reference.md`). Defaults are **pending** the detailed test notes from VisualARQ 3.2.

## Goal

Make `Wall` do what VisualARQ's `vaWall` does, with one spec for the whole wall family, so walls need one
review rather than several.

## Main choices

1. **Layers come from the wall's style.** A wall's build-up is the layers of its style, as the wall types
   already are (`wall_types.rs`, OPO's examples). Each layer has a thickness and a top and bottom offset.
   Layers have a top and bottom offset each. Layers are marked **core** (structural) or **normal**. The data
   model allows several core layers; whether VisualARQ allows several is pending the test notes. The style
   rules come from the shared styles mechanism in `docs/specs/columns-and-beams.md` (see the columns thread),
   not a second one.
2. **Corners.** Each wall has a corner rule: `None`, `Miter` or `Butt`, with a sort order that decides which
   wall is cut by which when two meet. Today's joins are mitre only; `Miter` keeps that behaviour as the
   default. `Butt` is a new geometry rule in `corner_geometry.rs`.
3. **Wrapping is a setting.** Whether normal layers wrap around the core at a wall's ends and at openings is
   a setting of the wall, not a fixed rule. The default follows the test notes.
4. **Extend.** `WallExtend` extends a wall up or down to picked geometry. It records how far it moved so
   that `Undo` puts it back.
5. **From solid.** `WallFromSolid` makes a wall from a picked solid, kept as the wall's own solid.
   `WallSetCustomSolid` replaces a wall's solid with a picked one, and the wall keeps its settings.
6. **Path.** `WallSetPath` sets a wall's path from a picked line or polyline. Curved paths wait for OPO.
7. **Name, description, tag, load bearing.** Each wall has these four settings. Load bearing defaults to
   yes. Tag is free text shown by `Tag`, which is later work.

## What this spec does not decide

- All default values: height, width, sill and so on. They wait for the test notes, and are marked pending in
  code until then.
- Curved walls and corners on curved paths (OPO). Filed as opo-format/library#255.
- Styles' command set. That belongs to the shared styles PR.

## Order

1. Layers and the core layer, on the existing wall types. No default changes.
2. Corner rules: `None`, `Miter` (today's behaviour), `Butt`, with the sort order.
3. `WallExtend`, then `WallFromSolid` and `WallSetCustomSolid`, then `WallSetPath` with straight paths.
4. Name, description, tag and load-bearing settings.
5. Defaults, once the test notes are in.
