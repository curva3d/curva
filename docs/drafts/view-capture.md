# Pictures of a view: what exists, and what a run has to check

## What exists on main

- No user command for a capture to file or clipboard (no `ViewCaptureToFile`, no
  `ViewCaptureToClipboard`).
- `curva_viewport::save_picture` (`gpu/picture.rs`) draws a picture of given size and writes a PNG,
  and `save_styled_picture` (`styles.rs`) does the same in a Diagram or Architectural look. These are
  the renderer's capture path; neither is wired to a command.
- `curva --ui-pictures` (`curva-app/src/ui_pictures.rs`) saves the app's own window in states. It is
  a development tool, not a user capture.
- Nothing puts a picture on the clipboard.

## Added on this branch (pure functions, tested)

`crates/curva-viewport/src/capture.rs`: `capture_size` (view times 1, 2 or 4), `frame_extent` (the
view's scale kept; a wider or taller target extends the frame), `tiles` (a picture cut into pieces of
at most `MAX_SIDE` = 8192 pixels, with no gap or overlap), `needs_tiles`, and `view_file_name` (a view's
name made safe for Windows, "View" when empty).

## Not done

- The command for a capture to file, with PNG or JPEG, transparency for PNG, the grid, axes, grips and
  selection options (off by default), in the view's display style.
- The clipboard command.
- Saving several saved views at once, with the view name as the file name, and an overwrite question.
- Drawing tiles: each tile needs the camera offset to its place so that the tiles join with no seam,
  and line widths must scale with the multiple so a 4 times picture looks the same, only sharper.
- JPEG output needs an encoder. None is in the workspace; see the decision in `pictures.md`.

## What a run has to check

1. A 4 times capture of a view matches the view, with lines at the same place and the same weight
   relative to the frame, only sharper.
2. A transparent PNG has an alpha of 0 outside the model and in the background.
3. Grid, axes, grips and selection are absent by default, and present when asked.
4. A picture larger than 8192 pixels on a side is drawn in tiles, and the joins show no seam.
5. A wider target than the view extends the frame and does not stretch the model.
