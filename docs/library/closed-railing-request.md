# Draft request to OPO: a closed railing path (not posted)

Not posted. Written for Lourenço to review before it goes to the library.

**What Curva needs.** A railing that goes round a closed loop, such as a balcony edge around a room
or a landing that returns to its start. Curva's railing object takes an open polyline only: its
`path` input is `polyline3` with no closed flag (`crates/curva-architecture/assets/railing-guard`,
input `path`).

**What happens today.** A path whose last point is its first is accepted by the object, which then
places a post at the start and another at the same place at the end. The top rail and the infill
stop at that doubled post, so the loop looks open at the joint. Curva refuses that click on the
first point as a stop-gap, so no doubled post is made.

**Asked of the library.**
- A `closed` input on `railing-guard`, when true: the rails and infill run on across the last
  segment back to the first point, and posts are placed at the corners without a doubled post at
  the joint.
- Say how the posts and balusters are spaced across the closing segment.

**Parity.** VisualARQ's railing takes a closed path (see `docs/commands/visualarq-tests/parity/12-railings.md`,
row "A closed railing, back to its start"). Until this input exists the row stays **waits on OPO**.
