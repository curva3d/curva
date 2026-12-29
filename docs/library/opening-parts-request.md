# Request for opo-format/library: door and window parts Curva cannot offer yet

Status: written from `check/opening-parts` (28 December 2026) for a cloud thread to file. Nothing
here has been built or run. Each item says what VisualARQ does (from `docs/commands/visualarq-tests`)
and what the bundled library object declares today, checked in
`crates/curva-architecture/assets/door-single-swing-0.11.1/object.ifcx` and
`window-casement-0.11.1/object.ifcx`.

## What Curva now offers from the library (this branch)

- Door: `Leaf edge` (rebated or flush, input `leaf_type`), `Handle height` (`handle_height`),
  `Backset` (`backset`), `Plan angle` (`opening_angle`).
- Window: `Bar rows`, `Bar columns` (`bar_rows`, `bar_columns`), `Inside sill`, `Outside sill`
  (`interior_sill`, `exterior_sill`), `Inner projection`, `Outer projection`
  (`inner_sill_projection`, `outer_sill_projection`), `Plan angle` (`opening_angle`).
- Already offered before: door `Top` (`top_shape`: flat, arch, pointed, slanted), `Frame`,
  `Glazing`; window `Shape` (`outline_mode`), `Panels`.

## Asks for the library

1. **Alignment in the wall.** VisualARQ places a door or window by its face in the wall: centre,
   front or back. The door's `wall_centre` is a derived expression
   (`(host.face_front - host.face_back) / 2`), not an input, so Curva cannot choose the face.
   Ask: an input `wall_alignment` (choice: `centre`, `front`, `back`) used where `wall_centre` is
   used today (door and window).

2. **Offset from the wall face.** VisualARQ takes a distance of the object's line from the wall's
   line. No input declares it. Ask: a length input `wall_offset` (metres, range about -0.5 to 0.5),
   added to the alignment.

3. **Cut depth.** The depth the opening is cut through the wall, which VisualARQ sets. No input
   declares it; the cut follows the wall thickness. Ask: a length input `cut_depth`, or a flag
   `cut_full_depth` that defaults to on.

4. **Round and other head shapes.** VisualARQ offers flat, round, circle, quarter and pointed round
   arch for doors, and rectangle, round, arch and custom for windows. `top_shape` declares flat,
   arch, pointed and slanted only. Ask: `round`, `quarter` and `circle` values for `top_shape`, and
   `round` and `quarter` for `outline_mode` where it does not already have them (`round` is there).

5. **Sliding leaves.** `door-sliding-0.3.0` and `window-sliding-0.2.1` are bundled as separate
   objects, but Curva's Door and Window commands only make the single-swing door and the casement
   window. Ask: a way to choose the sliding object from the command (a `Type` option, or a
   `leaf_type` value such as `sliding` on the single-swing object), and the sliding leaves' count
   and width as inputs the command can set.

6. **Maximum aperture.** VisualARQ's aperture is the largest opening a door or window may take.
   `opening_angle` is offered as the plan angle, which is the same thing for a single leaf but not
   for a pair. Ask: confirm whether `opening_angle` is the aperture for pairs, or declare a separate
   `max_aperture` input.

7. **Key rose and key distance.** The library declares `key_rose` (flag, default on) and
   `key_distance` (length, default 0.072 m). Curva does not offer them yet. Ask: nothing from the
   library; Curva can offer them in a later branch.

## Not asked for

- Handle position along the leaf (`handle_x`) is derived from `backset` and the leaf width, so it
  follows automatically once `backset` is set.
