# Dimension text offset and .3dm

- Curva keeps a moved dimension text as `text_offset` (in the dimension's plane, X and Y), missing when the text sits where it is measured.
- .3dm: openNURBS dimensions hold a user-placed text point with a flag saying whether to use it (ON_Dimension, UseDefaultTextPoint). The .3dm export should write that point and flag; Curva's own record on the object is the fallback. Not done in this branch: the cloud thread takes the .3dm change, with a round-trip test.

# Wrapping texts (cloud thread)

- Plan: add `width: Option<f64>` to `Text` with `#[serde(default, skip_serializing_if = "Option::is_none")]`; missing means no wrap. Words are never cut unless one word is longer than the width.
- The width is dragged by a side grip, or typed. Wrapping needs measured text widths, which live in the app's text layout (`curva-app/src/ui_kit/text.rs`), so the line breaking belongs there or receives the measure.
- Every `Text` literal across the crates needs the field (about 40 sites, including the .3dm models, which have their own text type). Do this in one commit and compile it.
