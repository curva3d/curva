# Library request: a window in a curtain wall cell

Status: draft, not filed. Written 27 Dec 2026 for the OPO library.

## What Curva needs

A window (or door) placed in one cell of a stick curtain wall, in place of that cell's panel, so that
the frame, mullions and transoms stay and the cell shows the window's frame and glass.

## What the library has now

- `curtain-wall-stick` describes an edit: "put another object in a cell or on a segment" (its
  description in `object.ifcx`). It is not marked as a host (`opo::host` `is_host: false`).
- `curtain-wall-panel` has a `slots` entry and no opening or host definition.
- Nothing shows a window or door placed in a cell, so we have not checked this edit works with a
  window. That check needs the library and the engine running, which the Curva build does not yet do.

## What we ask for

1. A cell edit that takes a window or door object by its id and places it in one cell, keeping
   the cell's frame and the wall's other cells unchanged.
2. Its size follows the cell, and the window keeps its own frame inside the cell.
3. A test in the library that places a window in one cell of a stick wall and checks the result.

## Until it exists

Curva keeps the curtain wall as it is: panels only. The gap list row "windows in curtain walls" stays open.
