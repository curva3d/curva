# Objects that follow a guide (proposal, not built)

Status: a proposal written on `check/guide-parity`. Nothing here is built. It is for a later branch,
once the follower hook is on main.

## What VisualARQ does

Objects are tied to guides: a wall, column or beam that lies on a guide moves when the guide moves,
and a guide can be let go from its objects in their Properties (`docs/commands/visualarq-tests/behaviour/19-guides.md`).
Objects that have only an end or an edge on the guide are stretched, not moved.

## What Curva has now

A guide is a curve on the Guides layer with its label, bottom and top elevation kept as user text
(`curva_document::guides`). Nothing is tied to it: when a guide moves, nothing else does.

## Proposal

1. **A tie.** Each followed object keeps the guides it lies on as user text: a list of guide ids under
   a key such as `.curva.va.follows`. The tie is written when the object is made or when it is
   placed on a guide, and it is read, not guessed, afterwards.
2. **The follower hook.** When a guide is moved, edited or deleted, the document asks each object
   that lists it. A wall, column or beam is moved by the same offset of its path or base point; a
   curve that has only an end on the guide is stretched to the new end. The hook is called inside the
   same undo step as the guide's own move, so one undo puts everything back.
3. **Let go.** Removing a guide from an object's list, from its Properties. An object with no guides
   left stays where it is.
4. **Order.** A guide that moves onto several objects moves them together; a move that would make an
   object invalid (a wall with no path) is refused with the message, not half-applied.

## Open questions

- Which hook: the coordinator's note says "Stop crashes and data loss" brings a follower hook to main.
  The commit with that title (`68895f669`, #1466) covers save, restore and damaged curves and does
  not add a follower hook as far as its title and stat show. The hook must be named and checked
  before this is built.
- Whether a stretched object keeps its width when only one end moves (VisualARQ does not say; mark it
  to confirm).
